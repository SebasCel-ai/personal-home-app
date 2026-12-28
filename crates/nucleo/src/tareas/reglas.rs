//! Reglas puras del tablero: reciben las tareas y no tocan la base de datos.

use chrono::{DateTime, Utc};

use super::{Columna, Tarea};
use crate::{Error, Id, Resultado};

pub const MAXIMO_DEL_DIA: usize = 3;

/// Falla si no cabe una tarea más entre Hoy y En curso.
pub fn comprobar_cupo(tareas: &[Tarea]) -> Resultado<()> {
    let del_dia = tareas.iter().filter(|t| t.columna.es_del_dia()).count();
    if del_dia >= MAXIMO_DEL_DIA {
        return Err(Error::HoyLleno);
    }
    Ok(())
}

/// Mueve una tarea a `destino`, en `posicion` o al final. Si falla, no cambia
/// nada.
pub fn mover(
    tareas: &mut [Tarea],
    id: Id,
    destino: Columna,
    posicion: Option<usize>,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
    let indice = tareas
        .iter()
        .position(|t| t.id == id)
        .ok_or(Error::NoExiste)?;
    let origen = tareas[indice].columna;

    if destino.es_del_dia() && !origen.es_del_dia() {
        comprobar_cupo(tareas)?;
    }

    if destino == Columna::Curso {
        let anterior = tareas
            .iter()
            .find(|t| t.columna == Columna::Curso && t.id != id)
            .map(|t| t.id);
        if let Some(anterior) = anterior {
            colocar(tareas, anterior, Columna::Hoy, Some(0));
        }
    }

    let tarea = &mut tareas[indice];
    if origen.es_del_dia() && destino == Columna::Bandeja {
        tarea.veces_pospuesta += 1;
        tarea.pospuesta_en = Some(ahora);
    }
    if destino != Columna::Hecho {
        tarea.terminada_en = None;
    } else if origen != Columna::Hecho {
        tarea.terminada_en = Some(ahora);
    }
    colocar(tareas, id, destino, posicion);
    Ok(())
}

/// Lo que toca ahora: la que está en curso; si no, la primera de Hoy; si no,
/// la última que se pospuso.
pub fn siguiente(tareas: &[Tarea]) -> Option<&Tarea> {
    let primera = |columna| {
        tareas
            .iter()
            .filter(move |t| t.columna == columna)
            .min_by_key(|t| t.orden)
    };
    primera(Columna::Curso)
        .or_else(|| primera(Columna::Hoy))
        .or_else(|| {
            tareas
                .iter()
                .filter(|t| t.columna == Columna::Bandeja && t.pospuesta_en.is_some())
                .max_by_key(|t| t.pospuesta_en)
        })
}

/// Pone la tarea en su sitio y renumera la columna de destino.
fn colocar(tareas: &mut [Tarea], id: Id, destino: Columna, posicion: Option<usize>) {
    let mut fila: Vec<(i64, Id)> = tareas
        .iter()
        .filter(|t| t.columna == destino && t.id != id)
        .map(|t| (t.orden, t.id))
        .collect();
    fila.sort_unstable();
    let lugar = posicion.unwrap_or(fila.len()).min(fila.len());
    fila.insert(lugar, (0, id));

    for tarea in tareas {
        if let Some(orden) = fila.iter().position(|(_, otra)| *otra == tarea.id) {
            tarea.columna = destino;
            tarea.orden = orden as i64;
        }
    }
}
