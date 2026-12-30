//! Lo que se necesita de las ventanas de Windows. Las medidas son píxeles
//! reales del escritorio completo, así que valen con varios monitores y escalas.

use windows::{
    Win32::{
        Foundation::{COLORREF, CloseHandle, HWND, LPARAM, POINT, RECT},
        Graphics::Dwm::{
            DWMWA_CLOAKED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmGetWindowAttribute,
            DwmSetWindowAttribute,
        },
        Graphics::Gdi::{
            ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromWindow,
        },
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::Com::StructuredStorage::PropVariantToString,
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PWSTR},
};

/// Una ventana de Windows, por su número.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ventana(pub isize);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    pub izquierda: i32,
    pub arriba: i32,
    pub derecha: i32,
    pub abajo: i32,
}

impl Area {
    pub fn ancho(self) -> i32 {
        self.derecha - self.izquierda
    }

    pub fn alto(self) -> i32 {
        self.abajo - self.arriba
    }

    pub(crate) fn vacia(self) -> bool {
        self.ancho() <= 0 || self.alto() <= 0
    }

    pub(crate) fn corrida(self, x: i32, y: i32) -> Self {
        Self {
            izquierda: self.izquierda + x,
            arriba: self.arriba + y,
            derecha: self.derecha + x,
            abajo: self.abajo + y,
        }
    }

    pub(crate) fn agrandada(self, cuanto: i32) -> Self {
        Self {
            izquierda: self.izquierda - cuanto,
            arriba: self.arriba - cuanto,
            derecha: self.derecha + cuanto,
            abajo: self.abajo + cuanto,
        }
    }

    pub(crate) fn contiene(self, (x, y): (i32, i32)) -> bool {
        (self.izquierda..self.derecha).contains(&x) && (self.arriba..self.abajo).contains(&y)
    }

    pub(crate) fn interseccion(self, otra: Self) -> Self {
        Self {
            izquierda: self.izquierda.max(otra.izquierda),
            arriba: self.arriba.max(otra.arriba),
            derecha: self.derecha.min(otra.derecha),
            abajo: self.abajo.min(otra.abajo),
        }
    }
}

impl From<RECT> for Area {
    fn from(r: RECT) -> Self {
        Self {
            izquierda: r.left,
            arriba: r.top,
            derecha: r.right,
            abajo: r.bottom,
        }
    }
}

/// Lo que queda libre a cada lado de la página, con la escala del monitor en
/// que se midió. Al mover la ventana permite seguirla sin volver a leerla.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Margenes {
    izquierda: i32,
    arriba: i32,
    derecha: i32,
    abajo: i32,
    dpi: u32,
}

impl Margenes {
    pub fn entre(cliente: Area, pagina: Area, dpi: u32) -> Self {
        Self {
            izquierda: pagina.izquierda - cliente.izquierda,
            arriba: pagina.arriba - cliente.arriba,
            derecha: cliente.derecha - pagina.derecha,
            abajo: cliente.abajo - pagina.abajo,
            dpi,
        }
    }

    /// Dónde queda la página. Si no cabe nada, toda la ventana.
    pub fn pagina(self, cliente: Area, dpi: u32) -> Area {
        let escalar = |margen: i32| match self.dpi {
            0 => margen,
            suyo => (margen as f64 * dpi as f64 / suyo as f64).round() as i32,
        };
        let pagina = Area {
            izquierda: cliente.izquierda + escalar(self.izquierda),
            arriba: cliente.arriba + escalar(self.arriba),
            derecha: cliente.derecha - escalar(self.derecha),
            abajo: cliente.abajo - escalar(self.abajo),
        };
        if pagina.vacia() { cliente } else { pagina }
    }
}

/// Lo que hay que tapar: la página si se conoce, y si no todo lo que queda
/// debajo de la barra. Sin barra, la ventana completa.
pub(crate) fn area_a_tapar(cliente: Area, barra: Option<Area>, pagina: Option<Area>) -> Area {
    let bajo_la_barra = barra
        .filter(|b| !b.vacia())
        .map_or(cliente, |b| Area {
            // El margen de la barra crece con la escala, igual que su alto.
            arriba: b.abajo + b.alto() / 4,
            ..cliente
        })
        .interseccion(cliente);
    pagina
        .map(|p| p.interseccion(cliente))
        // Una medida a medias, como al abrir la ventana, no destapa la página.
        .filter(|p| !p.vacia() && p.alto() * 2 >= bajo_la_barra.alto())
        .unwrap_or(bajo_la_barra)
}

impl Ventana {
    pub(crate) fn hwnd(self) -> HWND {
        HWND(self.0 as *mut _)
    }

    fn de(hwnd: HWND) -> Option<Self> {
        (!hwnd.is_invalid()).then_some(Self(hwnd.0 as isize))
    }

    pub(crate) fn al_frente() -> Option<Self> {
        Self::de(unsafe { GetForegroundWindow() })
    }

    /// La ventana principal, si esta es un menú o un diálogo suyo.
    pub(crate) fn principal(self) -> Self {
        Self::de(unsafe { GetAncestor(self.hwnd(), GA_ROOTOWNER) }).unwrap_or(self)
    }

    pub(crate) fn proceso(self) -> u32 {
        let mut proceso = 0;
        unsafe { GetWindowThreadProcessId(self.hwnd(), Some(&mut proceso)) };
        proceso
    }

    /// Nombre del ejecutable en minúsculas, sin carpeta.
    pub(crate) fn programa(self) -> Option<String> {
        let mut ruta = [0u16; 1024];
        let mut largo = ruta.len() as u32;
        unsafe {
            let proceso =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, self.proceso()).ok()?;
            let leido = QueryFullProcessImageNameW(
                proceso,
                PROCESS_NAME_WIN32,
                PWSTR(ruta.as_mut_ptr()),
                &mut largo,
            );
            let _ = CloseHandle(proceso);
            leido.ok()?;
        }
        let ruta = String::from_utf16_lossy(&ruta[..largo as usize]);
        ruta.rsplit('\\').next().map(str::to_lowercase)
    }

    /// Con el que Windows agrupa las ventanas de una app, si lo puso.
    pub(crate) fn identificador(self) -> Option<String> {
        let mut texto = [0u16; 256];
        unsafe {
            let datos: IPropertyStore = SHGetPropertyStoreForWindow(self.hwnd()).ok()?;
            let valor = datos.GetValue(&PKEY_AppUserModel_ID).ok()?;
            PropVariantToString(&valor, &mut texto).ok()?;
        }
        let largo = texto.iter().position(|letra| *letra == 0)?;
        (largo > 0).then(|| String::from_utf16_lossy(&texto[..largo]))
    }

    pub(crate) fn clase(self) -> String {
        let mut texto = [0u16; 256];
        let largo = unsafe { GetClassNameW(self.hwnd(), &mut texto) };
        String::from_utf16_lossy(&texto[..largo.max(0) as usize])
    }

    pub(crate) fn titulo(self) -> String {
        let mut texto = [0u16; 512];
        let largo = unsafe { GetWindowTextW(self.hwnd(), &mut texto) };
        String::from_utf16_lossy(&texto[..largo.max(0) as usize])
    }

    pub(crate) fn existe(self) -> bool {
        unsafe { IsWindow(Some(self.hwnd())) }.as_bool()
    }

    /// No está oculta ni minimizada, ni en otro escritorio virtual.
    pub fn a_la_vista(self) -> bool {
        let mut escondida = 0u32;
        unsafe {
            if !IsWindowVisible(self.hwnd()).as_bool() || IsIconic(self.hwnd()).as_bool() {
                return false;
            }
            let _ = DwmGetWindowAttribute(
                self.hwnd(),
                DWMWA_CLOAKED,
                (&raw mut escondida).cast(),
                size_of::<u32>() as u32,
            );
        }
        escondida == 0
    }

    pub fn dpi(self) -> u32 {
        unsafe { GetDpiForWindow(self.hwnd()) }
    }

    /// Las ventanas principales que hay, de cualquier app.
    pub(crate) fn todas() -> Vec<Self> {
        unsafe extern "system" fn anotar(hwnd: HWND, lista: LPARAM) -> BOOL {
            let lista = unsafe { &mut *(lista.0 as *mut Vec<Ventana>) };
            lista.push(Ventana(hwnd.0 as isize));
            true.into()
        }
        let mut lista = Vec::new();
        let _ = unsafe { EnumWindows(Some(anotar), LPARAM(&raw mut lista as isize)) };
        lista
    }

    /// El interior de la ventana, sin bordes.
    pub fn cliente(self) -> Area {
        let mut r = RECT::default();
        let mut origen = POINT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd(), &mut r);
            let _ = ClientToScreen(self.hwnd(), &mut origen);
        }
        Area {
            izquierda: origen.x,
            arriba: origen.y,
            derecha: origen.x + r.right,
            abajo: origen.y + r.bottom,
        }
    }

    fn marco(self) -> Area {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(self.hwnd(), &mut r) };
        r.into()
    }

    pub(crate) fn pantalla_completa(self) -> bool {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let leido = unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
        };
        leido.as_bool()
            && self.cliente().interseccion(info.rcMonitor.into()) == info.rcMonitor.into()
    }

    /// Está visible y justo encima de `navegador`. Entre las dos solo puede haber
    /// ventanas que no se ven, que no se cruzan con él o que son suyas, como un
    /// menú abierto.
    pub(crate) fn pegada_a(self, navegador: Self) -> bool {
        let (proceso, marco) = (navegador.proceso(), navegador.marco());
        let mut actual = navegador;
        let sigue = std::iter::from_fn(|| {
            actual = Self::de(unsafe { GetWindow(actual.hwnd(), GW_HWNDPREV) }.ok()?)?;
            Some(actual)
        })
        .find(|v| {
            *v == self
                || v.a_la_vista()
                    && v.proceso() != proceso
                    && !v.marco().interseccion(marco).vacia()
        });
        sigue == Some(self) && self.a_la_vista()
    }

    /// Un clic en ella no la activa: el teclado sigue en el navegador. Con
    /// Alt+Tab sí se puede llegar.
    pub fn no_activar(self) {
        unsafe {
            let estilo = GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE);
            let nuevo = estilo | WS_EX_NOACTIVATE.0 as isize;
            SetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE, nuevo);
        }
    }

    /// Para un aviso pequeño: los clics pasan a lo que tiene debajo y lleva las
    /// esquinas de Windows.
    pub fn ser_aviso(self) {
        self.no_activar();
        let redondas = DWMWCP_ROUND;
        unsafe {
            let estilo = GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE);
            let nuevo = estilo | (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW).0 as isize;
            SetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE, nuevo);
            // Una ventana con capas no se ve hasta decir cuánto.
            let _ = SetLayeredWindowAttributes(self.hwnd(), COLORREF(0), 255, LWA_ALPHA);
            // Antes de Windows 11 quedan rectas.
            let _ = DwmSetWindowAttribute(
                self.hwnd(),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const redondas).cast(),
                size_of_val(&redondas) as u32,
            );
        }
    }

    /// Muestra la ventana en `area`, justo encima de `navegador` y sin quitarle
    /// el foco. Los menús del navegador siguen quedando por encima.
    pub fn cubrir(self, navegador: Self, area: Area) {
        let colocar = |detras_de: HWND, opciones| unsafe {
            let _ = SetWindowPos(
                self.hwnd(),
                Some(detras_de),
                area.izquierda,
                area.arriba,
                area.ancho(),
                area.alto(),
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | opciones,
            );
        };
        if self.pegada_a(navegador) {
            colocar(HWND_TOP, SWP_NOZORDER);
        } else {
            // Detrás de la ventana que precede al navegador es encima de él.
            let previa = unsafe { GetWindow(navegador.hwnd(), GW_HWNDPREV) }.unwrap_or(HWND_TOP);
            if previa == self.hwnd() {
                colocar(HWND_TOP, SWP_NOZORDER | SWP_SHOWWINDOW);
            } else {
                colocar(previa, SWP_SHOWWINDOW);
            }
            // Subirla del todo taparía otras apps, así que solo con él al frente.
            let al_frente = Self::al_frente().map(Self::principal) == Some(navegador);
            if al_frente && !self.pegada_a(navegador) {
                colocar(HWND_TOPMOST, SWP_SHOWWINDOW);
                colocar(HWND_NOTOPMOST, SWP_SHOWWINDOW);
            }
        }
        // Al pasar a un monitor con otra escala, Windows cambia el tamaño.
        if self.marco() != area {
            colocar(HWND_TOP, SWP_NOZORDER);
        }
    }

    pub fn ocultar(self) {
        let _ = unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
    }

    /// Trae al frente una ventana de esta app.
    pub fn traer_al_frente(self) {
        unsafe {
            if IsIconic(self.hwnd()).as_bool() {
                let _ = ShowWindow(self.hwnd(), SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd());
        }
    }
}

/// Windows tiene encendidos los efectos de animación.
pub fn animaciones_activas() -> bool {
    let mut activas = BOOL(1);
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut activas).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    activas.as_bool()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn area(izquierda: i32, arriba: i32, derecha: i32, abajo: i32) -> Area {
        Area {
            izquierda,
            arriba,
            derecha,
            abajo,
        }
    }

    #[test]
    fn tapa_la_pagina_y_deja_libres_las_pestanas() {
        // Un monitor a la izquierda del principal tiene coordenadas negativas.
        let cliente = area(-1900, 10, -100, 1000);
        let barra = Some(area(-1700, 60, -400, 100));
        let pagina = area(-1700, 120, -100, 1000);
        assert_eq!(area_a_tapar(cliente, barra, Some(pagina)), pagina);
        assert_eq!(
            area_a_tapar(cliente, barra, None),
            area(-1900, 110, -100, 1000)
        );
        // Lo que sobresale de la ventana no se tapa.
        let ancha = area(-1700, 120, 50, 1200);
        assert_eq!(area_a_tapar(cliente, barra, Some(ancha)), pagina);
    }

    #[test]
    fn una_medida_incompleta_no_destapa_la_pagina() {
        let cliente = area(0, 0, 1000, 800);
        let barra = Some(area(100, 40, 900, 80));
        let toda = area(0, 90, 1000, 800);
        assert_eq!(
            area_a_tapar(cliente, barra, Some(area(0, 90, 1000, 120))),
            toda
        );
        assert_eq!(area_a_tapar(cliente, barra, Some(Area::default())), toda);
        assert_eq!(area_a_tapar(cliente, None, None), cliente);
        assert_eq!(area_a_tapar(cliente, Some(Area::default()), None), cliente);
    }
}
