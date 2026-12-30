//! Ayudas para comparar y limpiar textos.

use crate::{Error, Resultado};

/// Minúsculas y sin tildes, para comparar. También acepta las tildes sueltas
/// de los archivos creados en macOS.
pub fn plegar(texto: &str) -> String {
    let mut plegado = String::with_capacity(texto.len());
    for letra in texto.chars() {
        plegar_letra(letra, &mut plegado);
    }
    plegado
}

/// Agrega a `plegado` lo que queda de esa letra: una, varias o ninguna.
pub(crate) fn plegar_letra(letra: char, plegado: &mut String) {
    // Casi todas: así buscar entre miles de notas no se nota.
    if letra.is_ascii() {
        plegado.push(letra.to_ascii_lowercase());
        return;
    }
    let letras = letra
        .to_lowercase()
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
        });
    plegado.extend(letras);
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn plegar_quita_tildes_y_mayusculas_y_deja_lo_demas() {
        assert_eq!(plegar("ÁÉÍÓÚÜ ÑANDÚ Çà"), "aeiouu nandu ca");
        // La tilde suelta de macOS y la İ, que en minúscula son dos letras.
        assert_eq!(plegar("Funcio\u{301}n İ"), "funcion i");
        assert_eq!(plegar("🌙 LUNA 👩‍💻 ß Σ 日本"), "🌙 luna 👩‍💻 ß σ 日本");
        assert_eq!(plegar(""), "");
    }
}
