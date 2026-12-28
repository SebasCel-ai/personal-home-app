//! Parte una nota en bloques para la vista de lectura. Las negritas y los
//! enlaces de cada bloque quedan como Markdown.

use super::{
    casillas::{leer_linea, sin_vineta},
    texto::lineas_de_codigo,
};

#[derive(Debug, Clone, PartialEq)]
pub enum Bloque {
    Titulo {
        nivel: u8,
        texto: String,
    },
    Parrafo(String),
    /// `marca` es `•` o el número con su punto.
    Punto {
        sangria: u8,
        marca: String,
        texto: String,
    },
    Casilla {
        sangria: u8,
        linea: usize,
        hecha: bool,
        texto: String,
    },
    Cita(String),
    Codigo(String),
    Separador,
}

pub fn bloques(cuerpo: &str) -> Vec<Bloque> {
    let lineas: Vec<&str> = cuerpo.split('\n').collect();
    let codigo = lineas_de_codigo(&lineas);
    let mut salida: Vec<Bloque> = Vec::new();
    // Si la línea siguiente continúa el párrafo o la cita anterior.
    let mut abierto = false;
    let mut i = propiedades(&lineas);
    while i < lineas.len() {
        let linea = lineas[i];
        let texto = linea.trim();
        if codigo[i] {
            let marca = texto.chars().next();
            let fin = (i + 1..lineas.len())
                .find(|&j| {
                    let otra = lineas[j].trim();
                    otra.len() >= 3 && otra.chars().all(|c| Some(c) == marca)
                })
                .unwrap_or(lineas.len());
            salida.push(Bloque::Codigo(lineas[i + 1..fin].join("\n")));
            abierto = false;
            i = fin + 1;
            continue;
        }
        let continua = abierto;
        abierto = false;
        if texto.is_empty() {
        } else if let Some((nivel, texto)) = titulo(texto) {
            salida.push(Bloque::Titulo {
                nivel,
                texto: texto.to_owned(),
            });
        } else if es_separador(texto) {
            salida.push(Bloque::Separador);
        } else if let Some((_, hecha, texto)) = leer_linea(linea) {
            salida.push(Bloque::Casilla {
                sangria: sangria(linea),
                linea: i,
                hecha,
                texto: texto.to_owned(),
            });
        } else if let Some(resto) = sin_vineta(texto) {
            let vineta = &texto[..texto.len() - resto.len()];
            salida.push(Bloque::Punto {
                sangria: sangria(linea),
                marca: if vineta.len() == 1 { "•" } else { vineta }.to_owned(),
                texto: resto.trim().to_owned(),
            });
        } else if let Some(resto) = texto.strip_prefix('>') {
            match salida.last_mut() {
                Some(Bloque::Cita(cita)) if continua => {
                    cita.push('\n');
                    cita.push_str(resto.trim());
                }
                _ => salida.push(Bloque::Cita(resto.trim().to_owned())),
            }
            abierto = true;
        } else {
            match salida.last_mut() {
                Some(Bloque::Parrafo(parrafo)) if continua => {
                    parrafo.push('\n');
                    parrafo.push_str(texto);
                }
                _ => salida.push(Bloque::Parrafo(texto.to_owned())),
            }
            abierto = true;
        }
        i += 1;
    }
    salida
}

/// Cuántas líneas ocupan las propiedades de Obsidian (`---` al comienzo).
fn propiedades(lineas: &[&str]) -> usize {
    if lineas.first().is_none_or(|l| l.trim_end() != "---") {
        return 0;
    }
    let cierre = lineas[1..].iter().position(|l| l.trim_end() == "---");
    match cierre {
        // Con una línea en blanco dentro es un separador, no propiedades.
        Some(n) if n > 0 && lineas[1..=n].iter().all(|l| !l.trim().is_empty()) => n + 2,
        _ => 0,
    }
}

fn titulo(texto: &str) -> Option<(u8, &str)> {
    let nivel = texto.bytes().take_while(|b| *b == b'#').count();
    let resto = &texto[nivel..];
    ((1..=6).contains(&nivel) && resto.starts_with([' ', '\t']))
        .then(|| (nivel as u8, resto.trim().trim_end_matches('#').trim_end()))
}

fn es_separador(texto: &str) -> bool {
    let signo = texto.chars().next();
    matches!(signo, Some('-' | '*' | '_'))
        && texto.chars().all(|c| Some(c) == signo || c == ' ')
        && texto.chars().filter(|c| Some(*c) == signo).count() >= 3
}

fn sangria(linea: &str) -> u8 {
    let ancho: usize = linea
        .chars()
        .map_while(|c| match c {
            ' ' => Some(1),
            '\t' => Some(4),
            _ => None,
        })
        .sum();
    (ancho.div_ceil(4)).min(6) as u8
}
