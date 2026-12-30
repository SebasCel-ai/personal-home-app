use std::{fs, io, path::PathBuf};

use directories::ProjectDirs;

/// La ruta de MOON_DB o, sin ella, la carpeta de datos del usuario.
///
/// La carpeta de Quiet Home, el nombre anterior, no se lee ni se toca.
pub fn base_de_datos() -> io::Result<PathBuf> {
    if let Some(ruta) = std::env::var_os("MOON_DB").filter(|ruta| !ruta.is_empty()) {
        return Ok(ruta.into());
    }
    let carpetas = ProjectDirs::from("", "", "Moon")
        .ok_or_else(|| io::Error::other("No se encontró la carpeta de datos del usuario."))?;
    let carpeta = carpetas.data_local_dir();
    fs::create_dir_all(carpeta)?;
    Ok(carpeta.join("moon.db"))
}
