//! Ayudas al escribir: seguir listas, marcar casillas y poner negrita. Dicen
//! qué cambiar; el editor lo teclea, así que Ctrl+Z lo deshace.

use nucleo::notas::{casillas::casillas, enlaces::enlaces};

use crate::CambioTexto;

/// Entrar dentro de una lista: sigue con otra viñeta, o termina la lista si la
/// línea estaba vacía.
pub fn al_entrar(texto: &str, cursor: usize, ancla: usize) -> CambioTexto {
    let nada = CambioTexto::default();
    if cursor != ancla || !texto.is_char_boundary(cursor) {
        return nada;
    }
    let inicio = texto[..cursor].rfind('\n').map_or(0, |p| p + 1);
    let fin = texto[cursor..]
        .find('\n')
        .map_or(texto.len(), |p| p + cursor);
    let linea = &texto[inicio..fin];
    let sangria = linea.len() - linea.trim_start().len();
    let (vineta, siguiente) = vineta(&linea[sangria..]);
    let mut largo = sangria + vineta;
    let mut prefijo = format!("{}{siguiente}", &linea[..sangria]);
    let resto = &linea[largo..];
    if ["[ ] ", "[x] ", "[X] "]
        .iter()
        .any(|m| resto.starts_with(m))
        || resto == "[ ]"
    {
        largo += resto.len().min(4);
        prefijo.push_str("[ ] ");
    }
    if largo == sangria || cursor < inicio + largo {
        return nada;
    }
    if linea[largo..].trim().is_empty() {
        // Borra la viñeta vacía; el salto de línea no hace falta.
        return reemplazo(inicio, fin, "", inicio);
    }
    let nuevo = format!("\n{prefijo}");
    let despues = cursor + nuevo.len();
    reemplazo(cursor, cursor, &nuevo, despues)
}

/// Bytes de la viñeta y cómo empieza la siguiente.
fn vineta(texto: &str) -> (usize, String) {
    if texto.starts_with("- ") || texto.starts_with("* ") || texto.starts_with("+ ") {
        return (2, texto[..2].to_owned());
    }
    let cifras = texto.bytes().take_while(u8::is_ascii_digit).count();
    let punto = texto[cifras..].chars().next().filter(|c| ".)".contains(*c));
    match (texto[..cifras].parse::<u32>(), punto) {
        (Ok(numero), Some(punto)) if texto[cifras + 1..].starts_with(' ') && cifras < 9 => {
            (cifras + 2, format!("{}{punto} ", numero + 1))
        }
        _ => (0, String::new()),
    }
}

/// El enlace que toca el cursor: `[[Título]]`, `[texto](https://…)` o una
/// dirección suelta. Las notas salen como `nota:`.
pub fn enlace_en(texto: &str, cursor: usize) -> Option<EnlaceEscrito> {
    if !texto.is_char_boundary(cursor) {
        return None;
    }
    let inicio = texto[..cursor].rfind('\n').map_or(0, |p| p + 1);
    let fin = texto[cursor..]
        .find('\n')
        .map_or(texto.len(), |p| p + cursor);
    let (linea, cursor) = (&texto[inicio..fin], cursor - inicio);
    let nota = enlaces(linea)
        .into_iter()
        .find(|e| (e.rango.start..=e.rango.end).contains(&cursor));
    if let Some(nota) = nota {
        return Some(EnlaceEscrito::Nota(nota.destino.to_owned()));
    }
    for (desde, _) in linea.match_indices("http") {
        let resto = &linea[desde..];
        let largo = resto
            .find(|c: char| c.is_whitespace() || "<>\")".contains(c))
            .unwrap_or(resto.len());
        let url = resto[..largo].trim_end_matches(['.', ',', ';']);
        // Desde el texto de "[texto](https://…)" también vale.
        let comienzo = match linea[..desde].strip_suffix("](") {
            Some(antes) => antes.rfind('[').unwrap_or(desde),
            None => desde,
        };
        if (comienzo..=desde + largo).contains(&cursor) {
            return Some(EnlaceEscrito::Web(url.to_owned()));
        }
    }
    None
}

#[derive(Debug, PartialEq)]
pub enum EnlaceEscrito {
    Nota(String),
    Web(String),
}

/// Marca o desmarca la casilla de la línea del cursor.
pub fn marcar_en(texto: &str, cursor: usize) -> CambioTexto {
    let linea = texto.as_bytes()[..cursor.min(texto.len())]
        .iter()
        .filter(|b| **b == b'\n')
        .count();
    casillas(texto)
        .into_iter()
        .find(|c| c.linea == linea)
        .map(|c| {
            let signo = if c.hecha { " " } else { "x" };
            reemplazo(c.marca, c.marca + 1, signo, cursor)
        })
        .unwrap_or_default()
}

/// Rodea la selección con `signo`, o lo quita si ya estaba. Sin selección deja
/// el cursor en medio.
pub fn envolver(texto: &str, cursor: usize, ancla: usize, signo: &str) -> CambioTexto {
    let (desde, hasta) = (cursor.min(ancla), cursor.max(ancla));
    let Some(dentro) = texto.get(desde..hasta) else {
        return CambioTexto::default();
    };
    let largo = signo.len();
    let ya = texto[..desde].ends_with(signo) && texto[hasta..].starts_with(signo);
    // "**a**" también termina en "*": quitar la cursiva rompería la negrita.
    let ajeno = largo == 1 && texto[..desde].ends_with("**") && !texto[..desde].ends_with("***");
    let (desde, hasta, nuevo, inicio) = if ya && !ajeno {
        (
            desde - largo,
            hasta + largo,
            dentro.to_owned(),
            desde - largo,
        )
    } else {
        (
            desde,
            hasta,
            format!("{signo}{dentro}{signo}"),
            desde + largo,
        )
    };
    CambioTexto {
        ancla: inicio as i32,
        ..reemplazo(desde, hasta, &nuevo, inicio + dentro.len())
    }
}

fn reemplazo(desde: usize, hasta: usize, texto: &str, cursor: usize) -> CambioTexto {
    CambioTexto {
        hay: true,
        desde: desde as i32,
        hasta: hasta as i32,
        texto: texto.into(),
        ancla: cursor as i32,
        cursor: cursor as i32,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El texto con `|` donde está el cursor, antes y después.
    fn tras(texto: &str, cambio: impl Fn(&str, usize) -> CambioTexto) -> String {
        let cursor = texto.find('|').unwrap();
        let mut texto = texto.replace('|', "");
        let cambio = cambio(&texto, cursor);
        if !cambio.hay {
            return "nada".into();
        }
        texto.replace_range(cambio.desde as usize..cambio.hasta as usize, &cambio.texto);
        texto.insert(cambio.cursor as usize, '|');
        texto
    }

    #[test]
    fn entrar_sigue_la_lista_y_la_termina() {
        let entrar = |texto| tras(texto, |t, c| al_entrar(t, c, c));
        assert_eq!(entrar("- uno|"), "- uno\n- |");
        assert_eq!(entrar("a\n  - [x] ñu|\nb"), "a\n  - [x] ñu\n  - [ ] |\nb");
        assert_eq!(entrar("[ ] uno| dos"), "[ ] uno\n[ ] | dos");
        assert_eq!(entrar("9. uno|"), "9. uno\n10. |");
        assert_eq!(entrar("- uno\n- |"), "- uno\n|");
        assert_eq!(entrar("- [ ] |"), "|");
        assert_eq!(entrar("- [ ]|"), "|");
        for nada in ["uno|", "|- uno", "  uno|", "-uno|", "|", "3.5|"] {
            assert_eq!(entrar(nada), "nada", "{nada}");
        }
    }

    #[test]
    fn marcar_y_dar_formato() {
        assert_eq!(tras("a\n- [ ] ñu|", marcar_en), "a\n- [x] ñu|");
        assert_eq!(tras("[x] a|\n[ ] b", marcar_en), "[ ] a|\n[ ] b");
        assert_eq!(tras("a|", marcar_en), "nada");

        let negrita = |t: &str, c: usize| envolver(t, c, 0, "**");
        assert_eq!(tras("ñu|", negrita), "**ñu|**");
        let quitar = envolver("**ñu**", 5, 2, "**");
        assert_eq!((quitar.desde, quitar.hasta), (0, 7));
        assert_eq!(quitar.texto, "ñu");
        assert_eq!(envolver("**a**", 3, 2, "*").texto, "*a*");
    }

    #[test]
    fn encuentra_el_enlace_del_cursor() {
        let texto = "ñ [[Sala|x]] y [web](https://x.co/a) o http://y.co.";
        let en = |parte: &str| enlace_en(texto, texto.find(parte).unwrap() + 1);
        assert_eq!(en("Sala"), Some(EnlaceEscrito::Nota("Sala".into())));
        assert_eq!(en("web"), Some(EnlaceEscrito::Web("https://x.co/a".into())));
        assert_eq!(en("y.co"), Some(EnlaceEscrito::Web("http://y.co".into())));
        assert_eq!(en(" o "), None);
        assert_eq!(enlace_en(texto, 1), None);
    }
}
