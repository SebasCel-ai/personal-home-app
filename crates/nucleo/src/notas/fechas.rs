//! La fecha opcional al final de una línea: "hoy", "mañana", un día de la
//! semana o AAAA-MM-DD.

use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::texto::plegar;

/// Antes de estas palabras, "mañana" o "lunes" no dicen cuándo hacer la tarea:
/// "regar por la mañana", "preparar la reunión del lunes", "pasado mañana".
const NO_ES_FECHA: &[&str] = &[
    "la", "las", "los", "esta", "una", "un", "cada", "todos", "todas", "del", "pasado", "proximo",
];
/// Estas tampoco, ni aunque siga "el": "de vacaciones hasta el lunes".
const NUNCA_ES_FECHA: &[&str] = &[
    "de", "desde", "hasta", "y", "o", "u", "ni", "a", "al", "antes", "despues",
];

/// Separa el título y la fecha escrita. La fecha sale normalizada ("manana",
/// "viernes", "2026-03-10"); [`resolver`] la convierte en un día.
///
/// Si al quitar la fecha no queda título, todo es título.
pub fn separar(linea: &str) -> (&str, Option<String>) {
    let linea = linea.trim();
    let entera = (linea, None);
    let Some((antes, ultima)) = cortar_ultima(linea) else {
        return entera;
    };
    let palabra = plegar(ultima);
    if !es_fecha(&palabra) {
        return entera;
    }
    let mut titulo = antes;
    let mut con_conector = false;
    // "el viernes", "para el viernes", "este viernes", "para hoy".
    for conectores in [&["el", "este"][..], &["para"][..]] {
        if let Some((resto, previa)) = cortar_ultima(titulo) {
            if conectores.contains(&plegar(previa).as_str()) {
                titulo = resto;
                con_conector = true;
            }
        } else if ["el", "este", "para"].contains(&plegar(titulo).as_str()) {
            return entera;
        }
    }
    let previa = cortar_ultima(titulo).map_or(titulo, |(_, previa)| previa);
    let previa = plegar(previa);
    if NUNCA_ES_FECHA.contains(&previa.as_str())
        || (!con_conector && NO_ES_FECHA.contains(&previa.as_str()))
    {
        return entera;
    }
    let titulo = titulo.trim_end_matches([',', ' ', '\t']);
    if titulo.is_empty() {
        return entera;
    }
    (titulo, Some(palabra))
}

/// El día que nombra una fecha de [`separar`], visto desde `hoy`. Un día de la
/// semana es siempre el próximo: el viernes, "viernes" es dentro de 7 días,
/// porque para ese mismo día está "hoy".
pub fn resolver(palabra: &str, hoy: NaiveDate) -> Option<NaiveDate> {
    match palabra {
        "hoy" => Some(hoy),
        "manana" => hoy.checked_add_days(Days::new(1)),
        _ => match dia_semana(palabra) {
            Some(dia) => {
                let faltan =
                    (7 + dia.num_days_from_monday() - hoy.weekday().num_days_from_monday()) % 7;
                let faltan = if faltan == 0 { 7 } else { faltan };
                hoy.checked_add_days(Days::new(faltan.into()))
            }
            None => exacta(palabra),
        },
    }
}

fn es_fecha(palabra: &str) -> bool {
    matches!(palabra, "hoy" | "manana")
        || dia_semana(palabra).is_some()
        || exacta(palabra).is_some()
}

fn dia_semana(palabra: &str) -> Option<Weekday> {
    Some(match palabra {
        "lunes" => Weekday::Mon,
        "martes" => Weekday::Tue,
        "miercoles" => Weekday::Wed,
        "jueves" => Weekday::Thu,
        "viernes" => Weekday::Fri,
        "sabado" => Weekday::Sat,
        "domingo" => Weekday::Sun,
        _ => return None,
    })
}

fn exacta(palabra: &str) -> Option<NaiveDate> {
    let con_forma = palabra.len() == 10
        && palabra.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    if !con_forma {
        return None;
    }
    NaiveDate::parse_from_str(palabra, "%Y-%m-%d").ok()
}

fn cortar_ultima(texto: &str) -> Option<(&str, &str)> {
    let texto = texto.trim_end();
    let (antes, ultima) = texto.rsplit_once(char::is_whitespace)?;
    Some((antes.trim_end(), ultima))
}
