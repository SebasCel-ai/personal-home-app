use rusqlite::{Connection, OptionalExtension, params};

use super::{RegistroDia, reglas};
use crate::{Almacen, Error, Id, Momento, Resultado, ajustes, tareas};

/// Crea el registro de hoy si falta y anota como compromiso lo que ya estaba
/// en Hoy y En curso, por ejemplo lo que quedó de ayer.
pub(crate) fn asegurar(conexion: &Connection, ahora: &Momento) -> Resultado<()> {
    let nuevo = conexion.execute(
        "INSERT OR IGNORE INTO registros_dia (id, dia, actualizado_en) VALUES (?1, ?2, ?3)",
        params![
            Id::de_clave(&format!("dia:{}", ahora.dia)),
            ahora.dia,
            ahora.utc
        ],
    )?;
    if nuevo > 0 {
        for tarea in tareas::tareas_vivas(conexion)? {
            if tarea.columna.es_del_dia() {
                comprometer(conexion, tarea.id, ahora)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn comprometer(conexion: &Connection, tarea: Id, ahora: &Momento) -> Resultado<()> {
    conexion.execute(
        "INSERT OR IGNORE INTO compromisos (id, dia, tarea_id, actualizado_en)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            Id::de_clave(&format!("compromiso:{}:{tarea}", ahora.dia)),
            ahora.dia,
            tarea,
            ahora.utc
        ],
    )?;
    Ok(())
}

fn leer(conexion: &Connection, ahora: &Momento) -> Resultado<Option<RegistroDia>> {
    let compromiso = conexion
        .prepare_cached(
            "SELECT tarea_id FROM compromisos WHERE dia = ?1 AND borrado = 0
             ORDER BY actualizado_en, rowid",
        )?
        .query_map([ahora.dia], |fila| fila.get(0))?
        .collect::<Result<_, _>>()?;
    let registro = conexion
        .query_row(
            "SELECT id, dia, cerrado_en, segundos_instagram FROM registros_dia WHERE dia = ?1",
            [ahora.dia],
            |fila| {
                Ok(RegistroDia {
                    id: fila.get(0)?,
                    dia: fila.get(1)?,
                    compromiso,
                    cerrado_en: fila.get(2)?,
                    segundos_instagram: fila.get(3)?,
                })
            },
        )
        .optional()?;
    Ok(registro)
}

fn puede_cerrar(conexion: &Connection, registro: &RegistroDia, ahora: &Momento) -> Resultado<bool> {
    // Incluye las borradas: una tarea borrada sin terminar no cuenta como cumplida.
    let cumplidas: Vec<bool> = conexion
        .prepare_cached(
            "SELECT coalesce(t.columna = 'hecho', 0) FROM compromisos c
             LEFT JOIN tareas t ON t.id = c.tarea_id
             WHERE c.dia = ?1 AND c.borrado = 0",
        )?
        .query_map([ahora.dia], |fila| fila.get(0))?
        .collect::<Result<_, _>>()?;
    let ajustes = ajustes::leer(conexion)?;
    Ok(reglas::puede_cerrar(
        registro.cerrado(),
        &cumplidas,
        ahora.hora,
        ajustes.cerrar_desde,
    ))
}

impl Almacen {
    /// El registro de hoy; lo crea si es la primera vez que se pide en el día.
    pub fn registro_de_hoy(&mut self, ahora: &Momento) -> Resultado<RegistroDia> {
        // Leer es lo habitual: así no se ocupa la base en cada refresco.
        if let Some(registro) = leer(&self.conexion, ahora)? {
            return Ok(registro);
        }
        let tx = self.conexion.transaction()?;
        asegurar(&tx, ahora)?;
        let registro = leer(&tx, ahora)?.ok_or(Error::NoExiste)?;
        tx.commit()?;
        Ok(registro)
    }

    pub fn puede_cerrar(&mut self, ahora: &Momento) -> Resultado<bool> {
        let registro = self.registro_de_hoy(ahora)?;
        puede_cerrar(&self.conexion, &registro, ahora)
    }

    /// Cierra el día. Solo se puede una vez y no se deshace.
    pub fn cerrar_dia(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        asegurar(&tx, ahora)?;
        let registro = leer(&tx, ahora)?.ok_or(Error::NoExiste)?;
        if registro.cerrado() {
            return Err(Error::DiaYaCerrado);
        }
        if !puede_cerrar(&tx, &registro, ahora)? {
            return Err(Error::AunNoSePuedeCerrar);
        }
        tx.execute(
            "UPDATE registros_dia SET cerrado_en = ?2, actualizado_en = ?2 WHERE dia = ?1",
            params![ahora.dia, ahora.utc],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn sumar_instagram(&mut self, segundos: u32, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        asegurar(&tx, ahora)?;
        tx.execute(
            "UPDATE registros_dia SET segundos_instagram = segundos_instagram + ?2,
                actualizado_en = ?3 WHERE dia = ?1",
            params![ahora.dia, segundos, ahora.utc],
        )?;
        tx.commit()?;
        Ok(())
    }
}
