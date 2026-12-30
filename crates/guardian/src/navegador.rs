//! Lee la barra de direcciones con UI Automation. Recorre solo los controles
//! del navegador y nunca entra en el contenido de la página.

use std::collections::{HashMap, VecDeque};

use windows::{
    Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Accessibility::*,
    },
    core::{Interface, Result},
};

use crate::{
    barras::Piezas,
    memoria::Barra,
    ventana::{Area, Ventana},
};

/// Tope por consulta: un navegador congelado no detiene la vigilancia.
const ESPERA_MS: u32 = 1000;
/// Tope de controles a recorrer; una ventana normal tiene menos de 100.
const MAXIMO_CONTROLES: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Familia {
    /// Helium, Chrome, Edge, Brave y otros hechos sobre Chromium.
    Chromium,
    Firefox,
}

impl Familia {
    /// Con `cualquier_programa` basta la clase de la ventana, para las pruebas.
    pub fn de(ventana: Ventana, cualquier_programa: bool) -> Option<Self> {
        let familia = match ventana.clase().as_str() {
            "Chrome_WidgetWin_1" => Self::Chromium,
            "MozillaWindowClass" => Self::Firefox,
            // Otras apps no llegan a la consulta del programa, que cuesta más.
            _ => return None,
        };
        if cualquier_programa {
            return Some(familia);
        }
        let programa = ventana.programa()?;
        let esperados: &[&str] = match familia {
            Self::Chromium => &["chrome.exe", "msedge.exe", "brave.exe"],
            Self::Firefox => &["firefox.exe"],
        };
        esperados.contains(&programa.as_str()).then_some(familia)
    }
}

pub struct Lectura {
    pub barra: Barra,
    pub privada: bool,
    pub area_barra: Option<Area>,
    pub area_pagina: Option<Area>,
}

/// Las barras de Chromium, por un trozo de su clase: arriba, `TopContainerView`;
/// a los lados o arriba, las de pestañas.
const BARRAS: [&str; 6] = [
    "TopContainer",
    "TabStrip",
    "Toolbar",
    "BookmarkBar",
    "InfoBar",
    "SidePanel",
];

/// Los controles que interesan de una ventana, para no buscarlos cada vez.
struct Controles {
    barra: IUIAutomationElement,
    pagina: Option<IUIAutomationElement>,
    /// Lo que contiene la página y las barras, una al lado de otra.
    vista: Option<IUIAutomationElement>,
    privada: bool,
}

pub struct Lector {
    uia: IUIAutomation,
    hijos: IUIAutomationCondition,
    datos: IUIAutomationCacheRequest,
    todos: IUIAutomationCondition,
    medidas: IUIAutomationCacheRequest,
    conocidas: HashMap<Ventana, Controles>,
}

impl Lector {
    /// El hilo debe tener COM iniciado.
    pub fn nuevo() -> Result<Self> {
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(uia) = uia.cast::<IUIAutomation2>() {
                uia.SetConnectionTimeout(ESPERA_MS)?;
                uia.SetTransactionTimeout(ESPERA_MS)?;
            }
            let datos = uia.CreateCacheRequest()?;
            for propiedad in [
                UIA_ControlTypePropertyId,
                UIA_ClassNamePropertyId,
                UIA_AutomationIdPropertyId,
            ] {
                datos.AddProperty(propiedad)?;
            }
            let medidas = uia.CreateCacheRequest()?;
            for propiedad in [UIA_ClassNamePropertyId, UIA_BoundingRectanglePropertyId] {
                medidas.AddProperty(propiedad)?;
            }
            Ok(Self {
                todos: uia.CreateTrueCondition()?,
                medidas,
                hijos: uia.ControlViewCondition()?,
                uia,
                datos,
                conocidas: HashMap::new(),
            })
        }
    }

    /// `None` si la ventana no tiene barra o no responde.
    pub fn leer(&mut self, ventana: Ventana, familia: Familia) -> Option<Lectura> {
        if let Some(lectura) = self.conocidas.get(&ventana).and_then(|c| leer(c).ok()) {
            return Some(lectura);
        }
        self.conocidas.retain(|v, _| v.existe() && *v != ventana);
        let controles = self.buscar(ventana, familia).ok()??;
        let lectura = leer(&controles).ok();
        self.conocidas.insert(ventana, controles);
        lectura
    }

    /// La página y las barras, en una sola consulta para que sean del mismo
    /// instante. Solo de una ventana que ya se leyó.
    pub fn piezas(&self, ventana: Ventana) -> Option<Piezas> {
        let vista = self.conocidas.get(&ventana)?.vista.as_ref()?;
        let leer = || -> Result<Piezas> {
            let mut piezas = Piezas::default();
            unsafe {
                let hijos =
                    vista.FindAllBuildCache(TreeScope_Children, &self.todos, &self.medidas)?;
                for i in 0..hijos.Length()? {
                    let control = hijos.GetElement(i)?;
                    let area = Area::from(control.CachedBoundingRectangle()?);
                    if area.vacia() {
                        continue;
                    }
                    let clase = control.CachedClassName()?.to_string();
                    if clase.ends_with("MultiContentsView") {
                        piezas.pagina = Some(area);
                    } else if BARRAS.iter().any(|b| clase.contains(b)) {
                        piezas.barras.push(area);
                    }
                }
            }
            Ok(piezas)
        };
        leer().ok()
    }

    fn buscar(&self, ventana: Ventana, familia: Familia) -> Result<Option<Controles>> {
        let mut barra = None;
        let mut pagina = None;
        let mut vista = None;
        // Ante la duda se trata como privada: se bloquea igual, pero no se mide.
        let mut privada = match familia {
            Familia::Firefox => !titulo_normal_de_firefox(&ventana.titulo()),
            Familia::Chromium => true,
        };
        let raiz = unsafe {
            self.uia
                .ElementFromHandleBuildCache(ventana.hwnd(), &self.datos)?
        };
        let mut pendientes = VecDeque::from([raiz]);
        let mut vistos = 0;
        while let Some(padre) = pendientes.pop_front() {
            let hijos =
                unsafe { padre.FindAllBuildCache(TreeScope_Children, &self.hijos, &self.datos) };
            // Un control puede desaparecer mientras se recorre.
            let Ok(hijos) = hijos else { continue };
            for i in 0..unsafe { hijos.Length()? } {
                let control = unsafe { hijos.GetElement(i)? };
                let tipo = unsafe { control.CachedControlType()? };
                let clase = unsafe { control.CachedClassName()? }.to_string();
                vistos += 1;

                if clase.ends_with("BrowserRootView") {
                    let nombre = unsafe { control.CurrentName()? }.to_string();
                    privada = nombre_privado(&nombre);
                }
                let es_barra = tipo == UIA_EditControlTypeId
                    && match familia {
                        Familia::Chromium => clase.ends_with("OmniboxViewViews"),
                        Familia::Firefox => {
                            let id = unsafe { control.CachedAutomationId()? };
                            id == "urlbar-input"
                        }
                    };
                if es_barra {
                    barra = Some(control);
                } else if clase.ends_with("MultiContentsView") {
                    pagina = Some(control);
                    vista = Some(padre.clone());
                } else if [
                    UIA_PaneControlTypeId,
                    UIA_GroupControlTypeId,
                    UIA_ToolBarControlTypeId,
                    UIA_ComboBoxControlTypeId,
                    UIA_CustomControlTypeId,
                ]
                .contains(&tipo)
                {
                    pendientes.push_back(control);
                }
            }
            let completo = pagina.is_some() || familia == Familia::Firefox;
            if (barra.is_some() && completo) || vistos > MAXIMO_CONTROLES {
                break;
            }
        }
        Ok(barra.map(|barra| Controles {
            barra,
            pagina,
            vista,
            privada,
        }))
    }
}

fn leer(controles: &Controles) -> Result<Lectura> {
    let barra = &controles.barra;
    let (texto, con_foco, oculta) = unsafe {
        let valor: IUIAutomationValuePattern = barra.GetCurrentPatternAs(UIA_ValuePatternId)?;
        (
            valor.CurrentValue()?.to_string(),
            barra.CurrentHasKeyboardFocus()?.as_bool(),
            barra.CurrentIsOffscreen()?.as_bool(),
        )
    };
    let area = |control: &IUIAutomationElement| {
        unsafe { control.CurrentBoundingRectangle() }
            .ok()
            .map(Area::from)
    };
    Ok(Lectura {
        barra: match (con_foco, oculta && texto.is_empty()) {
            (_, true) => Barra::Oculta,
            (true, _) => Barra::ConFoco(texto),
            (false, _) => Barra::Quieta(texto),
        },
        privada: controles.privada,
        area_barra: area(barra).filter(|_| !oculta),
        area_pagina: controles.pagina.as_ref().and_then(area),
    })
}

/// Chromium termina el nombre accesible de estas ventanas con «(Incógnito)»,
/// «(InPrivate)», «(Privado)» o su traducción. Se mira solo el paréntesis para
/// que valga en cualquier idioma; una ventana normal termina con el navegador.
fn nombre_privado(nombre: &str) -> bool {
    nombre.trim_end().ends_with([')', '）'])
}

/// Las privadas añaden algo junto al nombre del navegador, según el idioma.
fn titulo_normal_de_firefox(titulo: &str) -> bool {
    let navegador = titulo.rsplit('—').next().unwrap_or(titulo).trim();
    [
        "Mozilla Firefox",
        "Firefox Developer Edition",
        "Firefox Nightly",
    ]
    .contains(&navegador)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_ventanas_privadas_en_cualquier_idioma() {
        for nombre in [
            "Example Domain - Microsoft Edge (InPrivate)",
            "Example Domain - Brave (Privado)",
            "Example Domain - Helium (incógnito)",
            "Example Domain - Google Chrome (Incógnito)",
        ] {
            assert!(nombre_privado(nombre), "{nombre}");
        }
        assert!(!nombre_privado("Un título (con nota) - Brave"));
        assert!(titulo_normal_de_firefox("Example Domain — Mozilla Firefox"));
        assert!(!titulo_normal_de_firefox(
            "Example Domain — Navegación privada de Mozilla Firefox"
        ));
        assert!(!titulo_normal_de_firefox(
            "Example Domain — Mozilla Firefox Private Browsing"
        ));
    }
}
