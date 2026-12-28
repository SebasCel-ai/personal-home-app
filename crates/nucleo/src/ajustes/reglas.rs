//! Reglas puras: endurecer un bloqueo vale al instante; aflojarlo, desde el
//! día siguiente.

use chrono::{Days, NaiveDate, NaiveTime};

use super::Ajustes;

/// Un cambio que afloja un bloqueo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cambio {
    MinutosInstagram(u32),
    CerrarDesde(NaiveTime),
    QuitarBloqueado(String),
    QuitarTrasCierre(String),
}

impl Cambio {
    pub fn aplicar(&self, ajustes: &mut Ajustes) {
        match self {
            Self::MinutosInstagram(minutos) => ajustes.minutos_instagram = *minutos,
            Self::CerrarDesde(hora) => ajustes.cerrar_desde = *hora,
            Self::QuitarBloqueado(sitio) => ajustes.sitios_bloqueados.retain(|s| s != sitio),
            Self::QuitarTrasCierre(sitio) => ajustes.sitios_tras_cierre.retain(|s| s != sitio),
        }
    }
}

/// Separa lo que se pide en lo que vale ya y lo que tiene que esperar.
pub fn repartir(vigentes: &Ajustes, pedidos: &Ajustes) -> (Ajustes, Vec<Cambio>) {
    let mut ya = pedidos.clone();
    let mut despues = Vec::new();
    if pedidos.minutos_instagram > vigentes.minutos_instagram {
        ya.minutos_instagram = vigentes.minutos_instagram;
        despues.push(Cambio::MinutosInstagram(pedidos.minutos_instagram));
    }
    if pedidos.cerrar_desde < vigentes.cerrar_desde {
        ya.cerrar_desde = vigentes.cerrar_desde;
        despues.push(Cambio::CerrarDesde(pedidos.cerrar_desde));
    }
    // Quitar un sitio que otro de la lista ya cubre no afloja nada.
    ya.sitios_bloqueados = conservar(
        &vigentes.sitios_bloqueados,
        &pedidos.sitios_bloqueados,
        &[],
        |sitio| despues.push(Cambio::QuitarBloqueado(sitio)),
    );
    ya.sitios_tras_cierre = conservar(
        &vigentes.sitios_tras_cierre,
        &pedidos.sitios_tras_cierre,
        &pedidos.sitios_bloqueados,
        |sitio| despues.push(Cambio::QuitarTrasCierre(sitio)),
    );
    (ya, despues)
}

/// La lista pedida, más los sitios vigentes que no se pueden quitar todavía.
fn conservar(
    vigentes: &[String],
    pedidos: &[String],
    tambien: &[String],
    mut quitar_despues: impl FnMut(String),
) -> Vec<String> {
    let falta = |sitio: &&String| {
        !pedidos.contains(sitio) && !cubre(pedidos, sitio) && !cubre(tambien, sitio)
    };
    // Los vigentes conservan su lugar; los nuevos van al final.
    let mut lista = Vec::new();
    for sitio in vigentes {
        if falta(&sitio) {
            quitar_despues(sitio.clone());
            lista.push(sitio.clone());
        } else if pedidos.contains(sitio) {
            lista.push(sitio.clone());
        }
    }
    for sitio in pedidos {
        if !lista.contains(sitio) {
            lista.push(sitio.clone());
        }
    }
    lista
}

/// Si bloquear `sitios` bloquea también `dominio`, por ser el mismo o un
/// subdominio.
pub fn cubre(sitios: &[String], dominio: &str) -> bool {
    sitios.iter().any(|sitio| {
        dominio
            .strip_suffix(sitio.as_str())
            .is_some_and(|resto| resto.is_empty() || resto.ends_with('.'))
    })
}

/// El primer día en que vale algo aflojado hoy. Si el reloj se atrasó, cuenta
/// desde el día más avanzado que ya se vio.
pub fn primer_dia(hoy: NaiveDate, ultimo_visto: Option<NaiveDate>) -> NaiveDate {
    ultimo_visto.map_or(hoy, |visto| visto.max(hoy)) + Days::new(1)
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
pub(super) fn es_dominio(texto: &str) -> bool {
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
