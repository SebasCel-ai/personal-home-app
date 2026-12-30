//! Lo que comparten los ejemplos y las pruebas de ventana.

use slint::fontique_012::{fontique::Blob, shared_collection};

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
