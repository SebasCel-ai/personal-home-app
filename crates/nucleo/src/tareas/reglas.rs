//! Reglas puras del tablero: reciben las tareas y no tocan la base de datos.

use chrono::{DateTime, Utc};

use super::{Columna, Tarea};
use crate::{Error, Id, Momento, Resultado};

pub const MAXIMO_DEL_DIA: usize = 3;

/// Desde cuántas veces pospuesta se sugiere un primer paso más corto.
pub const POSPUESTA_MUCHO: u32 = 3;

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

/// Lo que ofrece la pantalla: [`siguiente`] o, si no se planeó nada, la primera
/// de la Bandeja.
pub fn propuesta(tareas: &[Tarea]) -> Option<&Tarea> {
    siguiente(tareas).or_else(|| {
        tareas
            .iter()
            .filter(|t| t.columna == Columna::Bandeja)
            .min_by_key(|t| t.orden)
    })
}

/// Si se terminó hoy, en el día local de `ahora`.
pub fn terminada_hoy(tarea: &Tarea, ahora: &Momento) -> bool {
    let desfase = ahora.dia.and_time(ahora.hora) - ahora.utc.naive_utc();
    tarea.columna == Columna::Hecho
        && tarea
            .terminada_en
            .is_some_and(|fin| (fin.naive_utc() + desfase).date() == ahora.dia)
}

/// Dónde vuelve una tarea borrada que estaba en `antes`.
pub fn donde_restaurar(vivas: &[Tarea], antes: Columna) -> Columna {
    if !antes.es_del_dia() {
        antes
    } else if comprobar_cupo(vivas).is_err() {
        Columna::Bandeja
    } else if vivas.iter().any(|t| t.columna == Columna::Curso) {
        Columna::Hoy
    } else {
        antes
    }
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
