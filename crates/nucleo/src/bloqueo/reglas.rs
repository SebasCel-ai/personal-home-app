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

/// El dominio de una dirección pegada o de la barra del navegador. Quita el
/// protocolo, `www.`, el puerto y la ruta, y lo deja como lo muestra el
/// navegador: en minúsculas y con sus ñ y tildes, también si llega como `xn--`.
/// Una IP no es un dominio.
///
/// Ajustes y el guardián la usan los dos: lo que se puede agregar es justo lo
/// que se bloquea.
pub fn dominio_de(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let sin_protocolo = match texto.split_once("://") {
        Some((protocolo, resto)) if protocolo.bytes().all(|b| b.is_ascii_alphanumeric()) => resto,
        _ => texto,
    };
    let servidor = sin_protocolo.split(['/', '?', '#', '\\']).next()?;
    // Lo que va antes de la arroba es un usuario, no el sitio.
    let servidor = servidor.rsplit('@').next()?;
    let nombre = match servidor.split_once(':') {
        Some((nombre, puerto)) if puerto.bytes().all(|b| b.is_ascii_digit()) => nombre,
        Some(_) => return None,
        None => servidor,
    };
    let (nombre, valido) = idna::domain_to_unicode(nombre.trim_end_matches('.'));
    valido.ok()?;
    let sin_www = nombre.strip_prefix("www.").unwrap_or(&nombre);
    // En algo como www.com, "www" es parte del nombre.
    let dominio = if es_dominio(sin_www) {
        sin_www
    } else {
        &nombre
    };
    es_dominio(dominio).then(|| dominio.to_owned())
}

/// Dominio ya en minúsculas, sin protocolo, ruta ni puerto.
fn es_dominio(texto: &str) -> bool {
    let parte_valida = |parte: &str| {
        !parte.is_empty()
            && parte
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    };
    let es_ip = texto
        .rsplit('.')
        .next()
        .is_some_and(|fin| fin.bytes().all(|b| b.is_ascii_digit()));
    texto.contains('.') && !es_ip && texto.split('.').all(parte_valida)
}
