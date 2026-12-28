//! Enlaces `[[Título]]`, `[[Carpeta/Título]]`, `[[Título#sección]]` y
//! `[[Título|texto visible]]`.

use std::ops::Range;

use super::texto::plegar;

#[derive(Debug, Clone, PartialEq)]
pub struct Enlace<'a> {
    /// Bytes que ocupa, con los corchetes.
    pub rango: Range<usize>,
    /// Lo que hay antes de `|`, sin espacios alrededor.
    pub destino: &'a str,
    pub visible: &'a str,
}

pub fn enlaces(texto: &str) -> Vec<Enlace<'_>> {
    let mut encontrados = Vec::new();
    let mut desde = 0;
    while let Some(abre) = texto[desde..].find("[[").map(|p| p + desde) {
        let dentro = abre + 2;
        let Some(cierra) = texto[dentro..].find("]]").map(|p| p + dentro) else {
            break;
        };
        let contenido = &texto[dentro..cierra];
        // "[[ algo [[Nota]]": manda el que abre más cerca del cierre.
        if let Some(otro) = contenido.find("[[") {
            desde = dentro + otro;
            continue;
        }
        desde = cierra + 2;
        let (destino, visible) = contenido.split_once('|').unwrap_or((contenido, contenido));
        let (destino, visible) = (destino.trim(), visible.trim());
        if partes(destino).1.is_empty() || contenido.contains('\n') {
            continue;
        }
        encontrados.push(Enlace {
            rango: abre..desde,
            destino,
            visible: if visible.is_empty() { destino } else { visible },
        });
    }
    encontrados
}

/// Carpeta (vacía si no se dice) y título de un destino, sin la sección.
pub fn partes(destino: &str) -> (&str, &str) {
    let nota = destino.split('#').next().unwrap_or_default().trim();
    let (carpeta, titulo) = nota.rsplit_once('/').unwrap_or(("", nota));
    (carpeta.trim(), titulo.trim())
}

/// Cambia el título en los enlaces que cumplen `apunta`. Devuelve `None` si no
/// había ninguno.
pub(super) fn renombrar(
    cuerpo: &str,
    nuevo: &str,
    apunta: impl Fn(&str) -> bool,
) -> Option<String> {
    let mut cambiado = String::new();
    let mut desde = 0;
    for enlace in enlaces(cuerpo) {
        if !apunta(enlace.destino) {
            continue;
        }
        let titulo = partes(enlace.destino).1;
        // El destino está dentro del cuerpo: su posición sale de los punteros
        // de ambos textos, sin volver a buscar.
        let inicio = titulo.as_ptr() as usize - cuerpo.as_ptr() as usize;
        cambiado.push_str(&cuerpo[desde..inicio]);
        cambiado.push_str(nuevo);
        desde = inicio + titulo.len();
    }
    if desde == 0 {
        return None;
    }
    cambiado.push_str(&cuerpo[desde..]);
    Some(cambiado)
}

/// Si un título se puede escribir entre `[[` y `]]`.
pub(super) fn cabe_en_un_enlace(titulo: &str) -> bool {
    !titulo.contains(['[', ']', '|', '#', '/'])
}

/// La posición de la nota a la que lleva `destino`: exacta antes que sin
/// tildes, y de la misma carpeta antes que de otra.
pub(super) fn resolver<'a>(
    destino: &str,
    carpeta_actual: &str,
    notas: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<usize> {
    let (carpeta, titulo) = partes(destino);
    let (carpeta_plegada, plegado) = (plegar(carpeta), plegar(titulo));
    notas
        .enumerate()
        .filter(|(_, (de, suyo))| {
            plegar(suyo) == plegado
                && (carpeta.is_empty() || termina_en(&plegar(de), &carpeta_plegada))
        })
        .min_by_key(|(_, (de, suyo))| (*suyo != titulo, *de != carpeta_actual))
        .map(|(i, _)| i)
}

/// "Casa/Ideas" termina en "Ideas", pero "Misideas" no.
fn termina_en(carpeta: &str, final_: &str) -> bool {
    carpeta
        .strip_suffix(final_)
        .is_some_and(|antes| antes.is_empty() || antes.ends_with('/'))
}
