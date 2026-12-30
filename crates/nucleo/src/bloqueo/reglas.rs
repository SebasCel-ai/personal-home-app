//! Reglas puras sobre dominios y fechas.

use chrono::{Days, NaiveDate};

use super::CORTAS;

/// Si `dominio` es `sitio` o un subdominio suyo.
pub fn cubre(sitio: &str, dominio: &str) -> bool {
    dominio
        .strip_suffix(sitio)
        .is_some_and(|resto| resto.is_empty() || resto.ends_with('.'))
}

/// El sitio al que lleva una dirección corta, o el mismo dominio si no es una.
pub fn sin_acortar(dominio: &str) -> &str {
    CORTAS
        .iter()
        .find(|(corta, _)| cubre(corta, dominio))
        .map_or(dominio, |(_, sitio)| sitio)
}

/// El día desde el que se cuentan las esperas. Si el reloj se atrasó, el más
/// avanzado que ya se vio.
pub fn dia_firme(hoy: NaiveDate, ultimo_visto: Option<NaiveDate>) -> NaiveDate {
    ultimo_visto.map_or(hoy, |visto| visto.max(hoy))
}

pub(super) fn dentro_de(dia: NaiveDate, dias: u64) -> NaiveDate {
    dia + Days::new(dias)
}

/// El dominio de una dirección pegada, listo para guardar. Quita el protocolo,
/// `www.`, el puerto y la ruta.
pub fn dominio_de(texto: &str) -> Option<String> {
    let texto = texto.trim().to_lowercase();
    let sin_protocolo = match texto.split_once("://") {
        Some((protocolo, resto)) if protocolo.bytes().all(|b| b.is_ascii_alphanumeric()) => resto,
        _ => &texto,
    };
    let servidor = sin_protocolo.split(['/', '?', '#', '\\']).next()?;
    let servidor = servidor.rsplit('@').next()?;
    let nombre = servidor.split(':').next()?.trim_end_matches('.');
    let sin_www = nombre.strip_prefix("www.").unwrap_or(nombre);
    // En algo como www.com, "www" es parte del nombre.
    let dominio = if es_dominio(sin_www) { sin_www } else { nombre };
    es_dominio(dominio).then(|| dominio.to_owned())
}

/// Dominio en minúsculas, sin protocolo, ruta ni puerto.
fn es_dominio(texto: &str) -> bool {
    let parte_valida = |parte: &str| {
        !parte.is_empty()
            && !parte.starts_with('-')
            && !parte.ends_with('-')
            && parte
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    texto.contains('.') && texto.split('.').all(parte_valida)
}
