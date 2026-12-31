//! Lo que comparten los ejemplos y las pruebas de ventana.

use std::num::NonZeroIsize;

use slint::{
    fontique_012::{fontique::Blob, shared_collection},
    winit_030::winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle},
};

/// La app importa sus fuentes en el tema. Aquí se leen de su carpeta, con la
/// ventana ya creada.
pub fn registrar_fuentes() -> std::io::Result<()> {
    let carpeta = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/fuentes");
    for familia in ["geist", "jetbrains-mono"] {
        for archivo in std::fs::read_dir(format!("{carpeta}/{familia}"))? {
            let ruta = archivo?.path();
            if ruta.extension().is_some_and(|e| e == "ttf") {
                let letra = std::fs::read(ruta)?;
                shared_collection().register_fonts(Blob::new(std::sync::Arc::new(letra)), None);
            }
        }
    }
    Ok(())
}

/// La ventana nunca llega a la pantalla: cuelga de `HWND_MESSAGE`.
#[allow(dead_code, reason = "las pruebas dibujan en memoria")]
pub fn esconder() -> Result<(), slint::PlatformError> {
    let padre = NonZeroIsize::new(-3).expect("no es cero");
    let padre = RawWindowHandle::Win32(Win32WindowHandle::new(padre));
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(move |atributos| {
            // SAFETY: Windows acepta HWND_MESSAGE como padre y existe siempre.
            unsafe { atributos.with_active(false).with_parent_window(Some(padre)) }
        })
        .select()
}
