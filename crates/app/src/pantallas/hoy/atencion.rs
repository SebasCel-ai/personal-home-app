//! Aviso discreto fuera de la ventana: su botón parpadea en la barra de tareas.

#[cfg(windows)]
pub fn pedir() {
    use std::ffi::c_void;

    type Ventana = *mut c_void;

    #[repr(C)]
    struct Parpadeo {
        tamano: u32,
        ventana: Ventana,
        opciones: u32,
        veces: u32,
        cada_ms: u32,
    }
    /// FLASHW_TRAY: solo el botón de la barra, no el marco.
    const SOLO_BARRA: u32 = 2;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(
            hilo: u32,
            visita: extern "system" fn(Ventana, isize) -> i32,
            dato: isize,
        ) -> i32;
        fn IsWindowVisible(ventana: Ventana) -> i32;
        fn FlashWindowEx(parpadeo: *const Parpadeo) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    extern "system" fn parpadear(ventana: Ventana, _: isize) -> i32 {
        let parpadeo = Parpadeo {
            tamano: size_of::<Parpadeo>() as u32,
            ventana,
            opciones: SOLO_BARRA,
            veces: 3,
            cada_ms: 0,
        };
        // SAFETY: Windows acaba de entregar `ventana`, y `parpadeo` vive
        // durante la llamada con su tamaño real.
        unsafe {
            if IsWindowVisible(ventana) != 0 {
                FlashWindowEx(&parpadeo);
            }
        }
        1
    }

    // SAFETY: `parpadear` tiene la firma que espera Windows y no guarda nada.
    // Se llama desde el hilo de la interfaz, dueño de la ventana.
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), parpadear, 0);
    }
}

#[cfg(not(windows))]
pub fn pedir() {}
