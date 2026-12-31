//! La tarjeta gráfica: si sirve para OpenGL y si sigue respondiendo.

use std::ffi::{CStr, c_void};

use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Gdi::{GetDC, HDC, ReleaseDC},
            OpenGL::{
                ChoosePixelFormat, DescribePixelFormat, GL_RENDERER, GL_VERSION, HGLRC,
                PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_GENERIC_FORMAT, PFD_SUPPORT_OPENGL,
                PIXELFORMATDESCRIPTOR, SetPixelFormat, glGetString, wglCreateContext,
                wglDeleteContext, wglGetProcAddress, wglMakeCurrent,
            },
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
    },
    core::{s, w},
};

/// El nombre de la tarjeta si puede con OpenGL 3, lo que pide Skia. La que
/// Windows imita con el procesador no cuenta. Se pregunta antes de abrir la
/// ventana: después, Slint ya no puede cambiar.
pub fn que_sirva() -> Option<String> {
    let _prueba = Prueba::nueva()?;
    let decir = |cual| {
        let texto = unsafe { glGetString(cual) };
        (!texto.is_null()).then(|| {
            let texto = unsafe { CStr::from_ptr(texto.cast()) };
            texto.to_string_lossy().into_owned()
        })
    };
    let version = decir(GL_VERSION)?;
    alcanza(&version).then(|| decir(GL_RENDERER).unwrap_or(version))
}

fn alcanza(version: &str) -> bool {
    let mayor = version
        .split('.')
        .next()
        .and_then(|v| v.trim().parse::<u32>().ok());
    mayor.is_some_and(|mayor| mayor >= 3)
}

/// Le da un trabajo pequeño al contexto en uso y mira el resultado. Un
/// controlador que se reinició puede no hacer nada y no decir nada.
pub fn responde() -> bool {
    const COPIA_DE: u32 = 0x8F36;
    const COPIA_A: u32 = 0x8F37;
    const LEER: u32 = 1;
    const FIJO: u32 = 0x88E4;
    const DATO: u32 = 0x4D6F_6F6E;

    type Crear = unsafe extern "system" fn(i32, *mut u32);
    type Poner = unsafe extern "system" fn(u32, u32);
    type Llenar = unsafe extern "system" fn(u32, isize, *const c_void, u32);
    type Copiar = unsafe extern "system" fn(u32, u32, isize, isize, isize);
    type Abrir = unsafe extern "system" fn(u32, isize, isize, u32) -> *const u32;
    type Cerrar = unsafe extern "system" fn(u32) -> u8;

    let busca = |nombre| unsafe { wglGetProcAddress(nombre) };
    let (
        Some(crear),
        Some(poner),
        Some(llenar),
        Some(copiar),
        Some(abrir),
        Some(cerrar),
        Some(borrar),
    ) = (
        busca(s!("glGenBuffers")),
        busca(s!("glBindBuffer")),
        busca(s!("glBufferData")),
        busca(s!("glCopyBufferSubData")),
        busca(s!("glMapBufferRange")),
        busca(s!("glUnmapBuffer")),
        busca(s!("glDeleteBuffers")),
    )
    else {
        return false;
    };
    unsafe {
        let crear: Crear = std::mem::transmute(crear);
        let poner: Poner = std::mem::transmute(poner);
        let llenar: Llenar = std::mem::transmute(llenar);
        let copiar: Copiar = std::mem::transmute(copiar);
        let abrir: Abrir = std::mem::transmute(abrir);
        let cerrar: Cerrar = std::mem::transmute(cerrar);
        let borrar: Crear = std::mem::transmute(borrar);

        let mut cajas = [0u32; 2];
        crear(2, cajas.as_mut_ptr());
        poner(COPIA_DE, cajas[0]);
        poner(COPIA_A, cajas[1]);
        llenar(COPIA_DE, 4, std::ptr::from_ref(&DATO).cast(), FIJO);
        llenar(COPIA_A, 4, std::ptr::null(), FIJO);
        copiar(COPIA_DE, COPIA_A, 0, 0, 4);
        let vuelta = abrir(COPIA_A, 0, 4, LEER);
        let bien = !vuelta.is_null() && *vuelta == DATO;
        if !vuelta.is_null() {
            cerrar(COPIA_A);
        }
        poner(COPIA_DE, 0);
        poner(COPIA_A, 0);
        borrar(2, cajas.as_mut_ptr());
        bien
    }
}

/// Deja sin contexto a lo que se está dibujando, como un controlador que se
/// reinicia.
#[cfg(debug_assertions)]
pub fn quitar() {
    use windows::Win32::Graphics::OpenGL::wglGetCurrentContext;

    unsafe {
        let contexto = wglGetCurrentContext();
        let _ = wglMakeCurrent(HDC::default(), HGLRC::default());
        let _ = wglDeleteContext(contexto);
    }
}

/// Una ventana que nunca se muestra, con OpenGL listo.
struct Prueba {
    ventana: HWND,
    lienzo: HDC,
    contexto: Option<HGLRC>,
}

impl Prueba {
    fn nueva() -> Option<Self> {
        let nada = WINDOW_EX_STYLE::default();
        let ventana = unsafe {
            CreateWindowExW(
                nada,
                w!("STATIC"),
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        };
        let ventana = ventana.ok()?;
        let mut prueba = Self {
            ventana,
            lienzo: unsafe { GetDC(Some(ventana)) },
            contexto: None,
        };
        let tamano = size_of::<PIXELFORMATDESCRIPTOR>() as u16;
        let mut formato = PIXELFORMATDESCRIPTOR {
            nSize: tamano,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            cColorBits: 32,
            ..Default::default()
        };
        unsafe {
            let cual = ChoosePixelFormat(prueba.lienzo, &formato);
            let hay = DescribePixelFormat(prueba.lienzo, cual, tamano.into(), Some(&mut formato));
            if cual == 0 || hay == 0 || formato.dwFlags.contains(PFD_GENERIC_FORMAT) {
                return None;
            }
            SetPixelFormat(prueba.lienzo, cual, &formato).ok()?;
            let contexto = wglCreateContext(prueba.lienzo).ok()?;
            prueba.contexto = Some(contexto);
            wglMakeCurrent(prueba.lienzo, contexto).ok()?;
        }
        Some(prueba)
    }
}

impl Drop for Prueba {
    fn drop(&mut self) {
        unsafe {
            if let Some(contexto) = self.contexto {
                let _ = wglMakeCurrent(HDC::default(), HGLRC::default());
                let _ = wglDeleteContext(contexto);
            }
            ReleaseDC(Some(self.ventana), self.lienzo);
            let _ = DestroyWindow(self.ventana);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use windows::Win32::Graphics::OpenGL::wglGetCurrentContext;

    use super::*;

    #[test]
    fn skia_pide_opengl_3() {
        for no in ["", "1.1.0", "2.1 Mesa"] {
            assert!(!alcanza(no), "{no}");
        }
        for si in ["3.0.0", "4.6.0 - Build 32.0.101"] {
            assert!(alcanza(si), "{si}");
        }
    }

    #[test]
    fn preguntar_no_deja_nada_abierto() {
        assert_eq!(que_sirva(), que_sirva());
        assert!(unsafe { wglGetCurrentContext() }.is_invalid());
    }

    #[test]
    fn una_tarjeta_sin_contexto_no_responde() {
        // En un equipo sin tarjeta no hay nada que probar.
        if que_sirva().is_none() {
            return;
        }
        let prueba = Prueba::nueva().unwrap();
        assert!(responde());
        unsafe { wglMakeCurrent(HDC::default(), HGLRC::default()) }.unwrap();
        assert!(!responde());
        drop(prueba);
    }
}
