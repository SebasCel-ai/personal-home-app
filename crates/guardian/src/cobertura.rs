//! La ventana con que la app tapa una página, recortada donde hay una barra.
//!
//! Se recorta en vez de cambiar de tamaño para que no se vuelva a dibujar en
//! cada paso de una barra que se desliza.

use std::{cell::RefCell, sync::Once};

use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            BLACK_BRUSH, CombineRgn, CreateRectRgn, DeleteObject, GetStockObject, HBRUSH, HRGN,
            RGN_AND, RGN_DIFF, RGN_OR, SetWindowRgn,
        },
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

use crate::{
    barras::Huecos,
    ventana::{Area, Ventana},
    vigia::Cubierta,
};

pub struct Cobertura {
    tapa: Ventana,
    /// Negra como el borde de la tapa. Rellena donde el ratón debe llegarle al
    /// navegador para que siga sacando sus barras.
    orilla: Option<Ventana>,
    puesta: RefCell<Option<(Area, Huecos)>>,
}

impl Cobertura {
    /// `tapa` es una ventana de este hilo.
    pub fn nueva(tapa: Ventana) -> Self {
        tapa.no_activar();
        Self {
            tapa,
            orilla: crear_orilla(tapa),
            puesta: RefCell::default(),
        }
    }

    pub fn ventana(&self) -> Ventana {
        self.tapa
    }

    pub fn cubrir(&self, cubierta: &Cubierta) {
        let area = cubierta.area;
        let ahora = (area, cubierta.huecos.clone());
        let huecos = &ahora.1;
        self.tapa.cubrir(cubierta.navegador, area);
        let igual = self.puesta.borrow().as_ref() == Some(&ahora);
        if igual {
            return;
        }
        let mut quitar = huecos.libres.clone();
        if let Some(orilla) = self.orilla.filter(|_| !huecos.sensibles.is_empty()) {
            // Primero la orilla: así no asoma la página entre los dos recortes.
            colocar(orilla, area);
            recortar(orilla, area, &huecos.sensibles, &huecos.libres);
            quitar.extend(&huecos.sensibles);
        }
        if quitar.is_empty() {
            unsafe { SetWindowRgn(self.tapa.hwnd(), None, true) };
        } else {
            recortar(self.tapa, area, &[area], &quitar);
        }
        if let Some(orilla) = self.orilla.filter(|_| huecos.sensibles.is_empty()) {
            orilla.ocultar();
        }
        self.puesta.replace(Some(ahora));
    }

    pub fn ocultar(&self) {
        self.tapa.ocultar();
        if let Some(orilla) = self.orilla {
            orilla.ocultar();
        }
        self.puesta.take();
    }
}

impl Drop for Cobertura {
    fn drop(&mut self) {
        if let Some(orilla) = self.orilla {
            let _ = unsafe { DestroyWindow(orilla.hwnd()) };
        }
    }
}

unsafe extern "system" fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Es de la tapa, así que Windows la mantiene justo encima de ella.
fn crear_orilla(tapa: Ventana) -> Option<Ventana> {
    static CLASE: Once = Once::new();
    let nombre = w!("MoonOrilla");
    unsafe {
        CLASE.call_once(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(atender),
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                lpszClassName: nombre,
                ..Default::default()
            });
        });
        // Transparente al ratón, no a la vista.
        let extra = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let suya = Some(tapa.hwnd());
        let ventana = CreateWindowExW(
            extra, nombre, None, WS_POPUP, 0, 0, 0, 0, suya, None, None, None,
        )
        .ok()?;
        SetLayeredWindowAttributes(ventana, COLORREF(0), 255, LWA_ALPHA).ok()?;
        Some(Ventana(ventana.0 as isize))
    }
}

fn colocar(ventana: Ventana, area: Area) {
    let opciones = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_SHOWWINDOW;
    let (x, y) = (area.izquierda, area.arriba);
    let _ = unsafe {
        SetWindowPos(
            ventana.hwnd(),
            None,
            x,
            y,
            area.ancho(),
            area.alto(),
            opciones,
        )
    };
}

/// Deja a la vista `con` menos `sin`, dentro de `area`, que es donde está la
/// ventana.
fn recortar(ventana: Ventana, area: Area, con: &[Area], sin: &[Area]) {
    unsafe {
        let region = |a: Area| {
            let a = a.corrida(-area.izquierda, -area.arriba);
            CreateRectRgn(a.izquierda, a.arriba, a.derecha, a.abajo)
        };
        let total = CreateRectRgn(0, 0, 0, 0);
        let juntar = |otra: HRGN, como| {
            CombineRgn(Some(total), Some(total), Some(otra), como);
            let _ = DeleteObject(otra.into());
        };
        for a in con {
            juntar(region(*a), RGN_OR);
        }
        for a in sin {
            juntar(region(*a), RGN_DIFF);
        }
        juntar(region(area), RGN_AND);
        // La región pasa a ser de la ventana, salvo que falle.
        if SetWindowRgn(ventana.hwnd(), Some(total), true) == 0 {
            let _ = DeleteObject(total.into());
        }
    }
}
