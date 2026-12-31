//! Lo que está en proceso: tareas, subtareas y rutinas de hoy, con un límite
//! entre todas.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::Connection;

use super::{Elemento, Estado, datos, sincronia};
use crate::{
    Almacen, Deshacer, Error, Id, Momento, Resultado, ajustes, deshacer::Libreta, rutinas,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnProceso {
    pub id: Id,
    pub es_rutina: bool,
    pub tomada_en: DateTime<Utc>,
}

/// En el orden en que se tomaron.
fn en_proceso(conexion: &Connection, hoy: NaiveDate) -> Resultado<Vec<EnProceso>> {
    let mut lista = conexion
        .prepare_cached(
            "SELECT e.id, 0, coalesce(e.tomada_en, e.actualizado_en) FROM elementos e
             LEFT JOIN elementos madre ON madre.id = e.padre
             LEFT JOIN elementos abuela ON abuela.id = madre.padre
             WHERE e.borrado = 0 AND e.estado = 'proceso' AND e.es_nota = 0
                AND coalesce(madre.es_nota, 0) = 0 AND coalesce(abuela.es_nota, 0) = 0",
        )?
        .query_map([], |fila| {
            Ok(EnProceso {
                id: fila.get(0)?,
                es_rutina: fila.get(1)?,
                tomada_en: fila.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    lista.extend(rutinas::en_proceso(conexion, hoy)?);
    lista.sort_by_key(|uno| uno.tomada_en);
    Ok(lista)
}

/// Falla si ya no cabe otra.
fn cabe(l: &Libreta) -> Resultado<()> {
    let tope = ajustes::leer(l.conexion)?.en_proceso;
    if en_proceso(l.conexion, l.ahora.dia)?.len() >= tope as usize {
        return Err(Error::Tope(tope));
    }
    Ok(())
}

pub(super) fn tomar(l: &mut Libreta, tarea: &Elemento) -> Resultado<()> {
    if tarea.es_nota {
        return Err(Error::NoExiste);
    }
    if tarea.estado == Estado::Proceso {
        return Ok(());
    }
    cabe(l)?;
    let sin_dia: Option<NaiveDate> = None;
    let tomada_en = l.ahora.utc;
    datos::cambiar(
        l,
        tarea.id,
        &[
            ("estado", &Estado::Proceso),
            ("hecha_dia", &sin_dia),
            ("tomada_en", &tomada_en),
        ],
    )?;
    sincronia::reflejar(l, tarea.hoja.unwrap_or(tarea.id))
}

pub(super) fn soltar(l: &mut Libreta, id: Id) -> Resultado<()> {
    let sin_tomar: Option<DateTime<Utc>> = None;
    datos::cambiar(
        l,
        id,
        &[("estado", &Estado::Pendiente), ("tomada_en", &sin_tomar)],
    )
}

/// Tras deshacer, lo que volvió a estar en proceso y ya no cabe queda pendiente.
pub(crate) fn respetar_tope(
    conexion: &Connection,
    vueltas: &[Id],
    ahora: &Momento,
) -> Resultado<()> {
    let tope = ajustes::leer(conexion)?.en_proceso as usize;
    let lista = en_proceso(conexion, ahora.dia)?;
    let sobran = lista.len().saturating_sub(tope);
    let mut l = Libreta::nueva(conexion, ahora);
    let vueltas = lista.iter().rev().filter(|uno| vueltas.contains(&uno.id));
    for uno in vueltas.take(sobran) {
        if uno.es_rutina {
            rutinas::soltar(&mut l, uno.id)?;
        } else {
            soltar(&mut l, uno.id)?;
        }
    }
    Ok(())
}

impl Almacen {
    /// Lo que está en proceso, en el orden en que se tomó.
    pub fn en_proceso(&self, ahora: &Momento) -> Resultado<Vec<EnProceso>> {
        en_proceso(&self.conexion, ahora.dia)
    }

    /// Pone en proceso una tarea o una rutina. Si ya lo está, no cambia nada.
    pub fn tomar(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            if datos::existe(l.conexion, id)? {
                return datos::poner_estado(l, id, Estado::Proceso).map(drop);
            }
            let lista = en_proceso(l.conexion, ahora.dia)?;
            if lista.iter().any(|uno| uno.id == id) {
                return Ok(());
            }
            cabe(l)?;
            rutinas::tomar(l, id)
        })
    }

    /// La saca de lo que está en proceso, sin terminarla.
    pub fn devolver(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            if datos::existe(l.conexion, id)? {
                soltar(l, id)
            } else {
                rutinas::soltar(l, id)
            }
        })
    }
}
