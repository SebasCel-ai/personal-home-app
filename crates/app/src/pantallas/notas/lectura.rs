//! Prepara el Markdown de una nota para `StyledText` de Slint.

use nucleo::notas::{
    bloques::{Bloque, bloques},
    enlaces,
};
use slint::StyledText;

use crate::{BloqueVista, ClaseBloque};

/// Con esto empieza la dirección de un enlace `[[ ]]`.
const NOTA: &str = "nota:";

/// Más texto que este no cabe en un resumen.
const MAXIMO_RESUMEN: usize = 800;

/// A dónde lleva un enlace de la vista de lectura.
#[derive(Debug, PartialEq)]
pub enum Destino {
    Nota(String),
    Web(String),
}

/// Solo notas y páginas http o https: cualquier otra cosa no se abre.
pub fn destino(enlace: &str) -> Option<Destino> {
    if let Some(nota) = enlace.strip_prefix(NOTA) {
        return Some(Destino::Nota(descodificar(nota)));
    }
    let (esquema, resto) = enlace.split_once("://")?;
    let web = ["http", "https"]
        .iter()
        .any(|e| esquema.eq_ignore_ascii_case(e));
    let limpio = !resto.is_empty() && !enlace.contains(|c: char| c.is_control() || c == ' ');
    (web && limpio).then(|| Destino::Web(enlace.to_owned()))
}

pub fn vistas(cuerpo: &str) -> Vec<BloqueVista> {
    bloques(cuerpo).into_iter().map(vista).collect()
}

fn vista(bloque: Bloque) -> BloqueVista {
    let con = |clase, texto: &str| BloqueVista {
        clase,
        texto: formato(texto),
        simple: es_simple(texto),
        plano: texto.into(),
        ..BloqueVista::default()
    };
    match bloque {
        Bloque::Titulo { nivel, texto } => BloqueVista {
            texto: titulo(&texto),
            nivel: nivel.into(),
            ..con(ClaseBloque::Titulo, &texto)
        },
        Bloque::Parrafo(texto) => con(ClaseBloque::Parrafo, &texto),
        Bloque::Punto {
            sangria,
            marca,
            texto,
        } => BloqueVista {
            nivel: sangria.into(),
            marca: marca.into(),
            ..con(ClaseBloque::Punto, &texto)
        },
        Bloque::Casilla {
            sangria,
            linea,
            hecha,
            texto,
        } => BloqueVista {
            nivel: sangria.into(),
            linea: linea as i32,
            hecha,
            ..con(ClaseBloque::Casilla, &texto)
        },
        Bloque::Cita(texto) => con(ClaseBloque::Cita, &texto),
        Bloque::Codigo(texto) => BloqueVista {
            clase: ClaseBloque::Codigo,
            plano: texto.into(),
            ..BloqueVista::default()
        },
        Bloque::Separador => BloqueVista {
            clase: ClaseBloque::Separador,
            ..BloqueVista::default()
        },
    }
}

fn formato(texto: &str) -> StyledText {
    StyledText::from_markdown(&preparar(texto))
        .unwrap_or_else(|_| StyledText::from_plain_text(texto))
}

/// Si se vería igual sin leer su formato.
fn es_simple(texto: &str) -> bool {
    !texto.contains(['*', '_', '~', '`', '[', '\\', '&', '<']) && !texto.contains("://")
}

/// El comienzo de una nota en texto corrido, para mostrarla en otra pantalla.
pub fn resumen(cuerpo: &str) -> String {
    let mut lineas: Vec<String> = Vec::new();
    let mut letras = 0;
    for bloque in bloques(cuerpo) {
        let (marca, texto) = match bloque {
            Bloque::Titulo { texto, .. }
            | Bloque::Parrafo(texto)
            | Bloque::Cita(texto)
            | Bloque::Codigo(texto) => (String::new(), texto),
            Bloque::Punto { marca, texto, .. } => (marca + " ", texto),
            Bloque::Casilla { hecha, texto, .. } => {
                (if hecha { "[x] " } else { "[ ] " }.to_owned(), texto)
            }
            Bloque::Separador => continue,
        };
        let mut limpio = texto.clone();
        for enlace in enlaces::enlaces(&texto).iter().rev() {
            limpio.replace_range(enlace.rango.clone(), enlace.visible);
        }
        lineas.push(marca + &limpio.replace("**", "").replace('`', ""));
        letras += texto.len();
        if letras > MAXIMO_RESUMEN {
            break;
        }
    }
    lineas.join("\n")
}

fn titulo(texto: &str) -> StyledText {
    let preparado = preparar(texto);
    // Si ya lleva asteriscos, `**` por fuera podría descuadrarlos.
    if !texto.contains('*')
        && let Ok(negrita) = StyledText::from_markdown(&format!("**{preparado}**"))
    {
        return negrita;
    }
    formato(texto)
}

/// Deja solo lo que Slint entiende: los bloques ya se separaron, así que un `#`
/// o un `-` al comienzo es texto, igual que el HTML y las imágenes. Lo que está
/// entre comillas invertidas no se toca.
fn preparar(texto: &str) -> String {
    let lineas: Vec<String> = texto.split('\n').map(preparar_linea).collect();
    lineas.join("\n")
}

fn preparar_linea(linea: &str) -> String {
    let linea = linea.trim();
    let notas = enlaces::enlaces(linea);
    let mut notas = notas.iter().peekable();
    let mut salida = String::with_capacity(linea.len() + 16);
    let mut i = 0;
    while let Some(letra) = linea[i..].chars().next() {
        while notas.next_if(|n| n.rango.start < i).is_some() {}
        if let Some(nota) = notas.next_if(|n| n.rango.start == i) {
            let visible: String = nota.visible.chars().map(escapar).collect();
            let destino = codificar(nota.destino);
            salida.push_str(&format!("[{visible}]({NOTA}{destino})"));
            i = nota.rango.end;
            continue;
        }
        let resto = &linea[i..];
        if letra == '`' {
            let largo = resto.len() - resto.trim_start_matches('`').len();
            let cerca = &resto[..largo];
            // El cierre tiene que tener las mismas comillas.
            let cierre = resto[largo..].find(cerca).map(|p| p + 2 * largo);
            let hasta = cierre.unwrap_or(largo);
            if cierre.is_some() {
                salida.push_str(&resto[..hasta]);
            } else {
                salida.push_str(&"\\`".repeat(largo));
            }
            i += hasta;
            continue;
        }
        if resto.starts_with("http://") || resto.starts_with("https://") {
            let anterior = linea[..i].chars().next_back();
            let suelto = anterior.is_none_or(|c| c.is_whitespace() || "(¿¡\"'«:,".contains(c));
            // En "[texto](https://…)" ya es la dirección de un enlace.
            if suelto && !linea[..i].ends_with("](") {
                let largo = resto
                    .find(|c: char| c.is_whitespace() || "<>\"»".contains(c))
                    .unwrap_or(resto.len());
                let mut url = resto[..largo].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'']);
                if !url.contains('(') {
                    url = url.trim_end_matches(')');
                }
                if destino(url).is_some() {
                    let visible: String = url.chars().map(escapar).collect();
                    salida.push_str(&format!("[{visible}](<{url}>)"));
                    i += url.len();
                    continue;
                }
            }
        }
        let al_comienzo = i == 0 && matches!(letra, '#' | '>' | '-' | '+' | '=' | '~' | '|');
        let numero =
            matches!(letra, '.' | ')') && i > 0 && linea[..i].bytes().all(|b| b.is_ascii_digit());
        let suelto = i == 0 && letra == '*' && resto[1..].starts_with([' ', '*']) && {
            // "* * *" y "***" sueltos no son negritas.
            resto.chars().all(|c| c == '*' || c == ' ')
        };
        let imagen = letra == '!' && resto[1..].starts_with('[');
        if al_comienzo || numero || suelto || imagen || matches!(letra, '<' | '&' | '\u{e541}') {
            salida.push_str(&escapar(letra));
        } else if letra == '\\' && resto.len() == 1 {
            // Al final de la línea uniría esta con la siguiente.
            salida.push_str("\\\\");
        } else {
            salida.push(letra);
            // Lo que ya venía escapado sigue igual.
            if letra == '\\'
                && let Some(otra) = resto[1..].chars().next().filter(char::is_ascii_punctuation)
            {
                salida.push(otra);
                i += 1;
            }
        }
        i += letra.len_utf8();
    }
    salida
}

fn escapar(letra: char) -> String {
    match letra {
        // Slint la usa por dentro para insertar texto.
        '\u{e541}' => String::new(),
        _ if letra.is_ascii_punctuation() => format!("\\{letra}"),
        _ => letra.into(),
    }
}

/// Todo lo que no es letra ni número ASCII va como `%XX`.
fn codificar(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn descodificar(texto: &str) -> String {
    let mut bytes = Vec::with_capacity(texto.len());
    let mut resto = texto.as_bytes();
    while let [primero, cola @ ..] = resto {
        let valor = (*primero == b'%')
            .then(|| cola.get(..2))
            .flatten()
            .and_then(|par| std::str::from_utf8(par).ok())
            .and_then(|par| u8::from_str_radix(par, 16).ok());
        bytes.push(valor.unwrap_or(*primero));
        resto = if valor.is_some() { &cola[2..] } else { cola };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_abren_notas_y_paginas_web() {
        assert_eq!(
            destino("HTTPS://ejemplo.com/a?b=1#c"),
            Some(Destino::Web("HTTPS://ejemplo.com/a?b=1#c".into()))
        );
        assert_eq!(
            destino("nota:Caf%C3%A9%20100%25"),
            Some(Destino::Nota("Café 100%".into()))
        );
        for no in [
            "file:///C:/Windows/system32/calc.exe",
            "javascript:alert(1)",
            "ms-settings:",
            "C:\\Windows",
            "https://",
            "http:/x",
            "https://a\n.com",
            "https://a.com/ --x",
            "",
        ] {
            assert_eq!(destino(no), None, "{no}");
        }
    }

    #[test]
    fn el_formato_se_entiende_y_lo_demas_queda_como_texto() {
        for (texto, esperado) in [
            ("**a** *b* `c<d>` ~~e~~", "**a** *b* `c<d>` ~~e~~"),
            ("# no", "\\# no"),
            ("- no", "\\- no"),
            ("12. no", "12\\. no"),
            ("a <b> & ![x](y)", "a \\<b> \\& \\![x](y)"),
            ("[[Sala|la sala]]", "[la sala](nota:Sala)"),
            ("`[[Sala]]`", "`[[Sala]]`"),
            ("[a](https://x.co)", "[a](https://x.co)"),
            (
                "ver https://x.co/a_b.",
                "ver [https\\:\\/\\/x\\.co\\/a\\_b](<https://x.co/a_b>).",
            ),
            ("sin cierre `x", "sin cierre \\`x"),
            ("fin \\", "fin \\\\"),
            ("\\*no\\*", "\\*no\\*"),
        ] {
            assert_eq!(preparar(texto), esperado, "{texto}");
            assert!(StyledText::from_markdown(esperado).is_ok(), "{esperado}");
        }
    }

    #[test]
    fn el_resumen_quita_las_marcas() {
        let cuerpo = "# Uno\n\nVer [[Sala|la sala]] y **ya**.\n---\n- [ ] pan\n1. `x`";
        assert_eq!(resumen(cuerpo), "Uno\nVer la sala y ya.\n[ ] pan\n1. x");
        assert!(resumen(&"palabra\n\n".repeat(5000)).len() < 2000);
        assert!(es_simple("Texto, con (todo) lo normal."));
        assert!(!es_simple("con **negrita**"));
    }

    #[test]
    fn el_codigo_no_se_convierte_en_enlace() {
        let codigo = preparar("`https://x.co` y ``a`b``");
        assert_eq!(codigo, "`https://x.co` y ``a`b``");
    }

    #[test]
    fn casi_nada_acaba_sin_formato() {
        for texto in [
            "",
            "***",
            "* * *",
            "a | b\n--- | ---",
            "===",
            "<div>\n</div>",
            "[^1]: nota",
            "[a]: https://x.co",
            "1) x\n+ y",
            "ñ`",
            "**sin cerrar",
            "[[Año #1|*raro* [x]]]",
        ] {
            let preparado = preparar(texto);
            assert!(
                StyledText::from_markdown(&preparado).is_ok(),
                "{texto:?} -> {preparado:?}"
            );
        }
    }
}
