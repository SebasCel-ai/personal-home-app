//! Las filas de la lista: recientes, carpetas y resultados.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use nucleo::{ResumenNota, notas::plegar};

use crate::{ClaseFila, FilaNota};

const RECIENTES: usize = 5;

/// Las recientes y, debajo, todas las notas por carpeta. `notas` viene con la
/// más reciente primero.
pub fn filas(notas: &[ResumenNota], abiertas: &HashSet<String>) -> Vec<FilaNota> {
    let mut filas = Vec::new();
    // Con pocas notas, las recientes serían la misma lista dos veces.
    if notas.len() > RECIENTES {
        filas.push(rotulo("Recientes"));
        filas.extend(notas.iter().take(RECIENTES).map(|n| fila_nota(n, 0)));
        filas.push(rotulo("Todas"));
    }

    let mut por_carpeta: BTreeMap<&str, Vec<&ResumenNota>> = BTreeMap::new();
    for nota in notas {
        por_carpeta.entry(&nota.carpeta).or_default().push(nota);
    }
    for grupo in por_carpeta.values_mut() {
        grupo.sort_by_cached_key(|n| (plegar(&n.titulo), n.id));
    }

    // Partidas por "/", cada carpeta queda justo antes de las que contiene.
    let mut rutas: BTreeSet<Vec<(String, &str)>> = BTreeSet::new();
    for carpeta in por_carpeta.keys().filter(|c| !c.is_empty()) {
        let partes: Vec<_> = carpeta.split('/').map(|p| (plegar(p), p)).collect();
        for hasta in 1..=partes.len() {
            rutas.insert(partes[..hasta].to_vec());
        }
    }
    let rutas: Vec<Vec<&str>> = rutas
        .into_iter()
        .map(|partes| partes.into_iter().map(|(_, p)| p).collect())
        .collect();
    for partes in &rutas {
        let visible = (1..partes.len()).all(|n| abiertas.contains(&partes[..n].join("/")));
        if !visible {
            continue;
        }
        let ruta = partes.join("/");
        let dentro = format!("{ruta}/");
        let total: usize = por_carpeta
            .iter()
            .filter(|(c, _)| **c == ruta || c.starts_with(&dentro))
            .map(|(_, notas)| notas.len())
            .sum();
        let nivel = partes.len() as i32 - 1;
        let abierta = abiertas.contains(&ruta);
        filas.push(FilaNota {
            clase: ClaseFila::Carpeta,
            id: ruta.as_str().into(),
            texto: partes[partes.len() - 1].into(),
            detalle: total.to_string().into(),
            nivel,
            abierta,
        });
        if abierta {
            let suyas = por_carpeta.get(ruta.as_str()).into_iter().flatten();
            filas.extend(suyas.map(|n| fila_nota(n, nivel + 1)));
        }
    }
    let sueltas = por_carpeta.get("").into_iter().flatten();
    filas.extend(sueltas.map(|n| fila_nota(n, 0)));
    filas
}

/// Los resultados de una búsqueda, con la línea o la carpeta donde están.
pub fn resultados(notas: &[ResumenNota]) -> Vec<FilaNota> {
    let detalle = |nota: &ResumenNota| match (&nota.fragmento, &nota.carpeta) {
        (fragmento, _) if !fragmento.is_empty() => fragmento.as_str().into(),
        (_, carpeta) => carpeta.as_str().into(),
    };
    notas
        .iter()
        .map(|nota| FilaNota {
            detalle: detalle(nota),
            ..fila_nota(nota, 0)
        })
        .collect()
}

/// Las carpetas que contienen lo escrito, para elegir sin teclearlas. La vacía
/// es "Sin carpeta".
pub fn sugerencias(notas: &[ResumenNota], escrita: &str, actual: &str) -> Vec<String> {
    let escrita = plegar(escrita.trim());
    let mut rutas: Vec<&str> = notas.iter().map(|n| n.carpeta.as_str()).collect();
    rutas.push("");
    rutas.sort_unstable();
    rutas.dedup();
    rutas
        .into_iter()
        .filter(|ruta| *ruta != actual)
        .filter(|ruta| escrita.is_empty() || (!ruta.is_empty() && plegar(ruta).contains(&escrita)))
        .take(4)
        .map(str::to_owned)
        .collect()
}

fn rotulo(texto: &str) -> FilaNota {
    FilaNota {
        clase: ClaseFila::Seccion,
        texto: texto.into(),
        ..FilaNota::default()
    }
}

fn fila_nota(nota: &ResumenNota, nivel: i32) -> FilaNota {
    FilaNota {
        clase: ClaseFila::Nota,
        id: nota.id.to_string().into(),
        texto: nota.titulo.as_str().into(),
        nivel,
        ..FilaNota::default()
    }
}

#[cfg(test)]
mod pruebas {
    use nucleo::{Id, Momento};

    use super::*;

    fn nota(titulo: &str, carpeta: &str) -> ResumenNota {
        ResumenNota {
            id: Id::nuevo(),
            titulo: titulo.into(),
            carpeta: carpeta.into(),
            actualizado_en: Momento::ahora().utc,
            fragmento: String::new(),
        }
    }

    #[test]
    fn las_carpetas_cerradas_esconden_lo_de_dentro() {
        let notas = [
            nota("b", "Casa/Sala"),
            nota("á", "Casa"),
            nota("suelta", ""),
            nota("c", "Casa vieja"),
        ];
        let ver = |abiertas: &[&str]| -> Vec<String> {
            let abiertas = abiertas.iter().map(|a| a.to_string()).collect();
            filas(&notas, &abiertas)
                .iter()
                .map(|f| format!("{}{}{}", " ".repeat(f.nivel as usize), f.texto, f.detalle))
                .collect()
        };
        assert_eq!(ver(&[]), ["Casa2", "Casa vieja1", "suelta"]);
        assert_eq!(
            ver(&["Casa", "Casa/Sala"]),
            ["Casa2", " á", " Sala1", "  b", "Casa vieja1", "suelta"]
        );
    }
}
