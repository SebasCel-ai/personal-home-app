//! El ícono junto al reloj, su menú y los avisos de Windows que salen de él.
//!
//! El de Slint no sirve aquí: no puede mostrar avisos ni dice cuándo se apaga
//! el equipo. Los mensajes llegan por el mismo hilo que atiende las ventanas.

use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi},
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, Result, w},
};

const MENSAJE: u32 = WM_APP + 1;
/// Con el que `winresource` guarda el ícono del ejecutable.
const ICONO: PCWSTR = PCWSTR(1 as _);
/// Entrar o espacio sobre el ícono. Windows lo define como este otro más uno.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
const ABRIR: usize = 1;
const SALIR: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suceso {
    /// Un clic en el ícono o en un aviso, o la opción del menú.
    Abrir,
    Salir,
    /// Se apaga el equipo o se cierra la sesión: es la última ocasión para
    /// guardar, y hay que hacerlo antes de volver.
    Apagado,
}

/// Al soltarla se quita el ícono.
pub struct Bandeja(Box<Interior>);

struct Interior {
    ventana: HWND,
    chico: Cell<HICON>,
    grande: HICON,
    menu: HMENU,
    al_ocurrir: Box<dyn Fn(Suceso)>,
    /// La barra de tareas avisa con este mensaje que volvió a empezar.
    barra_nueva: u32,
    /// Falso en las pruebas, para no poner nada en la pantalla.
    a_la_vista: bool,
}

impl Bandeja {
    pub fn nueva(al_ocurrir: impl Fn(Suceso) + 'static) -> Result<Self> {
        Self::con(true, Box::new(al_ocurrir))
    }

    fn con(a_la_vista: bool, al_ocurrir: Box<dyn Fn(Suceso)>) -> Result<Self> {
        let clase = w!("MoonBandeja");
        unsafe {
            let modulo: HINSTANCE = GetModuleHandleW(None)?.into();
            // Si ya estaba registrada, sirve la misma.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(atender),
                hInstance: modulo,
                lpszClassName: clase,
                ..Default::default()
            });
            let menu = CreatePopupMenu()?;
            AppendMenuW(menu, MF_STRING, ABRIR, w!("Abrir Moon"))?;
            AppendMenuW(menu, MF_STRING, SALIR, w!("Salir"))?;
            // En negrita: es lo mismo que hace un clic.
            SetMenuDefaultItem(menu, ABRIR as u32, 0)?;
            // Nunca se muestra. Es una ventana normal y no una de solo mensajes,
            // porque esas no se enteran del apagado ni de la barra de tareas.
            let ventana = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                clase,
                w!("Moon junto al reloj"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(modulo),
                None,
            )?;
            let interior = Box::new(Interior {
                ventana,
                chico: Cell::new(icono(SM_CXSMICON)),
                grande: icono(SM_CXICON),
                menu,
                al_ocurrir,
                barra_nueva: RegisterWindowMessageW(w!("TaskbarCreated")),
                a_la_vista,
            });
            SetWindowLongPtrW(ventana, GWLP_USERDATA, &raw const *interior as isize);
            interior.poner();
            Ok(Self(interior))
        }
    }

    /// Un aviso de Windows. Al tocarlo se abre Moon.
    pub fn avisar(&self, titulo: &str, texto: &str) {
        let mut datos = self.0.datos();
        datos.uFlags = NIF_INFO;
        datos.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
        datos.hBalloonIcon = self.0.grande;
        copiar(&mut datos.szInfoTitle, titulo);
        copiar(&mut datos.szInfo, texto);
        self.0.pedir(NIM_MODIFY, &datos);
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        self.0.pedir(NIM_DELETE, &self.0.datos());
        unsafe {
            SetWindowLongPtrW(self.0.ventana, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.0.ventana);
            let _ = DestroyMenu(self.0.menu);
            let _ = DestroyIcon(self.0.chico.get());
            let _ = DestroyIcon(self.0.grande);
        }
    }
}

impl Interior {
    fn datos(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.ventana,
            uID: 1,
            ..Default::default()
        }
    }

    fn pedir(&self, que: NOTIFY_ICON_MESSAGE, datos: &NOTIFYICONDATAW) -> bool {
        self.a_la_vista && unsafe { Shell_NotifyIconW(que, datos) }.as_bool()
    }

    /// Al entrar a Windows la barra de tareas puede no existir todavía; cuando
    /// aparece se vuelve a llamar.
    fn poner(&self) {
        let mut datos = self.datos();
        datos.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        datos.uCallbackMessage = MENSAJE;
        datos.hIcon = self.chico.get();
        copiar(&mut datos.szTip, "Moon");
        // Puede seguir ahí, como al cambiar la escala de la pantalla.
        if !self.pedir(NIM_ADD, &datos) {
            self.pedir(NIM_MODIFY, &datos);
        }
        datos.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        self.pedir(NIM_SETVERSION, &datos);
    }

    fn mostrar_menu(&self, x: i32, y: i32) {
        let elegida = unsafe {
            // Sin esto, el menú no se cierra al tocar fuera.
            let _ = SetForegroundWindow(self.ventana);
            let opciones = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let elegida = TrackPopupMenu(self.menu, opciones, x, y, None, self.ventana, None);
            let _ = PostMessageW(Some(self.ventana), WM_NULL, WPARAM(0), LPARAM(0));
            elegida.0 as usize
        };
        match elegida {
            ABRIR => (self.al_ocurrir)(Suceso::Abrir),
            SALIR => (self.al_ocurrir)(Suceso::Salir),
            _ => {}
        }
    }
}

unsafe extern "system" fn atender(h: HWND, mensaje: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let suyo = unsafe { (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Interior).as_ref() };
    let Some(bandeja) = suyo else {
        return unsafe { DefWindowProcW(h, mensaje, w, l) };
    };
    match mensaje {
        MENSAJE => match l.0 as u32 & 0xFFFF {
            NIN_SELECT | NIN_KEYSELECT | NIN_BALLOONUSERCLICK => {
                (bandeja.al_ocurrir)(Suceso::Abrir);
            }
            WM_CONTEXTMENU => {
                // Con signo: hay monitores a la izquierda del principal.
                let [x, y] = [w.0, w.0 >> 16].map(|punto| i32::from(punto as u16 as i16));
                bandeja.mostrar_menu(x, y);
            }
            _ => {}
        },
        WM_QUERYENDSESSION => {
            (bandeja.al_ocurrir)(Suceso::Apagado);
            return LRESULT(1);
        }
        // Lo escrito entre la pregunta y el apagado.
        WM_ENDSESSION if w.0 != 0 => (bandeja.al_ocurrir)(Suceso::Apagado),
        _ if mensaje == bandeja.barra_nueva && mensaje != 0 => {
            let viejo = bandeja.chico.replace(icono(SM_CXSMICON));
            bandeja.poner();
            let _ = unsafe { DestroyIcon(viejo) };
        }
        _ => return unsafe { DefWindowProcW(h, mensaje, w, l) },
    }
    LRESULT(0)
}

/// El ícono de Moon, del tamaño que toca con esta escala.
fn icono(medida: SYSTEM_METRICS_INDEX) -> HICON {
    unsafe {
        let lado = GetSystemMetricsForDpi(medida, GetDpiForSystem());
        let modulo = GetModuleHandleW(None).ok().map(Into::into);
        LoadImageW(modulo, ICONO, IMAGE_ICON, lado, lado, LR_DEFAULTCOLOR)
            .map(|imagen| HICON(imagen.0))
            .unwrap_or_default()
    }
}

/// Lo que quepa, terminado en cero.
fn copiar<const N: usize>(destino: &mut [u16; N], texto: &str) {
    let mut largo = 0;
    for letra in texto.chars() {
        // Una letra a medias se vería como un cuadro.
        if largo + letra.len_utf16() >= N {
            break;
        }
        largo += letra.encode_utf16(&mut destino[largo..]).len();
    }
    destino[largo..].fill(0);
}

#[cfg(test)]
mod pruebas {
    use std::{cell::RefCell, rc::Rc};

    use super::*;

    #[test]
    fn cada_mensaje_de_windows_llega_como_su_suceso() {
        let vistos = Rc::new(RefCell::new(Vec::new()));
        let v = vistos.clone();
        let bandeja =
            Bandeja::con(false, Box::new(move |suceso| v.borrow_mut().push(suceso))).unwrap();
        let ventana = bandeja.0.ventana;
        let mandar = |mensaje, w, l: u32| unsafe {
            SendMessageW(ventana, mensaje, Some(WPARAM(w)), Some(LPARAM(l as isize))).0
        };
        // El segundo número es el del ícono, que Windows pone en la mitad alta.
        for evento in [NIN_SELECT, NIN_KEYSELECT, NIN_BALLOONUSERCLICK] {
            mandar(MENSAJE, 0, evento | 1 << 16);
        }
        assert_eq!(vistos.take(), [Suceso::Abrir; 3]);
        mandar(MENSAJE, 0, WM_MOUSEMOVE | 1 << 16);
        mandar(bandeja.0.barra_nueva, 0, 0);
        assert_eq!(vistos.take(), []);

        // No se opone al apagado, y si se cancela no guarda otra vez.
        assert_eq!(mandar(WM_QUERYENDSESSION, 0, 0), 1);
        mandar(WM_ENDSESSION, 0, 0);
        assert_eq!(vistos.take(), [Suceso::Apagado]);
        mandar(WM_ENDSESSION, 1, 0);
        assert_eq!(vistos.take(), [Suceso::Apagado]);

        assert!(!unsafe { IsWindowVisible(ventana) }.as_bool());
        drop(bandeja);
        assert!(!unsafe { IsWindow(Some(ventana)) }.as_bool());
    }

    #[test]
    fn el_menu_tiene_abrir_y_salir() {
        let bandeja = Bandeja::con(false, Box::new(|_| {})).unwrap();
        let menu = bandeja.0.menu;
        let texto = |cual| {
            let mut letras = [0u16; 64];
            let largo =
                unsafe { GetMenuStringW(menu, cual, Some(&mut letras), MF_BYPOSITION) } as usize;
            String::from_utf16_lossy(&letras[..largo])
        };
        assert_eq!(unsafe { GetMenuItemCount(Some(menu)) }, 2);
        assert_eq!([texto(0), texto(1)], ["Abrir Moon", "Salir"]);
    }

    #[test]
    fn un_texto_largo_se_corta_en_una_letra_entera() {
        let mut destino = [7u16; 5];
        copiar(&mut destino, "año🌙🌙");
        assert_eq!(String::from_utf16(&destino[..3]).unwrap(), "año");
        assert_eq!(destino[3..], [0, 0]);
        copiar(&mut destino, "si");
        assert_eq!(destino, [115, 105, 0, 0, 0]);
    }
}
