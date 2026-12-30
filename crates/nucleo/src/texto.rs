//! Ayudas para comparar y limpiar textos.

use crate::{Error, Resultado};

/// Minúsculas y sin tildes, para comparar. También acepta las tildes sueltas
/// de los archivos creados en macOS.
pub fn plegar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            otra => otra,
        })
        .collect()
}

/// Sin saltos de línea ni espacios de más: así cabe un nombre.
pub(crate) fn en_una_linea(texto: &str) -> String {
    texto.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Un nombre en una línea, que no puede quedar vacío.
pub(crate) fn nombre_limpio(nombre: &str) -> Resultado<String> {
    let nombre = en_una_linea(nombre);
    if nombre.is_empty() {
        return Err(Error::TextoVacio);
    }
    Ok(nombre)
}
