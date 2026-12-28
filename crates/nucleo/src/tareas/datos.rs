use chrono::{DateTime, Utc};
use rusqlite::{Connection, Row, params};

use super::{Columna, DetallesTarea, Tarea, reglas};
use crate::{Almacen, Error, Id, Momento, Resultado, dia};

fn leer(fila: &Row<'_>) -> rusqlite::Result<Tarea> {
    Ok(Tarea {
        id: fila.get("id")?,
        titulo: fila.get("titulo")?,
        columna: fila.get("columna")?,
        orden: fila.get("orden")?,
        fecha: fila.get("fecha")?,
        hora: fila.get("hora")?,
        nota_id: fila.get("nota_id")?,
        minutos_enfoque: fila.get("minutos_enfoque")?,
        veces_pospuesta: fila.get("veces_pospuesta")?,
        pospuesta_en: fila.get("pospuesta_en")?,
        creada_en: fila.get("creada_en")?,
        terminada_en: fila.get("terminada_en")?,
    })
}

pub(crate) fn tareas_vivas(conexion: &Connection) -> Resultado<Vec<Tarea>> {
    let mut consulta =
        conexion.prepare_cached("SELECT * FROM tareas WHERE borrado = 0 ORDER BY orden, id")?;
    let tareas = consulta.query_map([], leer)?.collect::<Result<_, _>>()?;
    Ok(tareas)
}

fn guardar(conexion: &Connection, tarea: &Tarea, ahora: DateTime<Utc>) -> Resultado<()> {
    conexion.execute(
        "INSERT INTO tareas (id, titulo, columna, orden, fecha, hora, nota_id, minutos_enfoque,
            veces_pospuesta, pospuesta_en, creada_en, terminada_en, actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT (id) DO UPDATE SET
            titulo = excluded.titulo, columna = excluded.columna, orden = excluded.orden,
            fecha = excluded.fecha, hora = excluded.hora, nota_id = excluded.nota_id,
            minutos_enfoque = excluded.minutos_enfoque,
            veces_pospuesta = excluded.veces_pospuesta, pospuesta_en = excluded.pospuesta_en,
            terminada_en = excluded.terminada_en, actualizado_en = excluded.actualizado_en",
        params![
            tarea.id,
            tarea.titulo,
            tarea.columna,
            tarea.orden,
            tarea.fecha,
            tarea.hora,
            tarea.nota_id,
            tarea.minutos_enfoque,
            tarea.veces_pospuesta,
            tarea.pospuesta_en,
            tarea.creada_en,
            tarea.terminada_en,
            ahora,
        ],
    )?;
    Ok(())
}

fn titulo_limpio(titulo: &str) -> Resultado<String> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(Error::TextoVacio);
    }
    Ok(titulo.to_owned())
}

impl Almacen {
    /// Todas las tareas sin borrar, ordenadas dentro de su columna.
    pub fn tareas(&self) -> Resultado<Vec<Tarea>> {
        tareas_vivas(&self.conexion)
    }

    /// Crea la tarea al final de la Bandeja.
    pub fn crear_tarea(&mut self, detalles: DetallesTarea, ahora: &Momento) -> Resultado<Tarea> {
        let titulo = titulo_limpio(&detalles.titulo)?;
        let tx = self.conexion.transaction()?;
        let orden = tx.query_row(
            "SELECT coalesce(max(orden) + 1, 0) FROM tareas
             WHERE borrado = 0 AND columna = 'bandeja'",
            [],
            |fila| fila.get(0),
        )?;
        let tarea = Tarea {
            id: Id::nuevo(),
            titulo,
            columna: Columna::Bandeja,
            orden,
            fecha: detalles.fecha,
            hora: detalles.hora,
            nota_id: detalles.nota_id,
            minutos_enfoque: 0,
            veces_pospuesta: 0,
            pospuesta_en: None,
            creada_en: ahora.utc,
            terminada_en: None,
        };
        guardar(&tx, &tarea, ahora.utc)?;
        tx.commit()?;
        Ok(tarea)
    }

    pub fn editar_tarea(
        &mut self,
        id: Id,
        detalles: DetallesTarea,
        ahora: &Momento,
    ) -> Resultado<()> {
        let titulo = titulo_limpio(&detalles.titulo)?;
        let cambiadas = self.conexion.execute(
            "UPDATE tareas SET titulo = ?2, fecha = ?3, hora = ?4, nota_id = ?5,
                actualizado_en = ?6
             WHERE id = ?1 AND borrado = 0",
            params![
                id,
                titulo,
                detalles.fecha,
                detalles.hora,
                detalles.nota_id,
                ahora.utc
            ],
        )?;
        existe(cambiadas)
    }

    /// Mueve la tarea aplicando las reglas del tablero. `posicion` cuenta
    /// desde 0; sin ella va al final.
    pub fn mover_tarea(
        &mut self,
        id: Id,
        destino: Columna,
        posicion: Option<usize>,
        ahora: &Momento,
    ) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        // Antes de mover: lo que ya estaba en el plan queda en el compromiso.
        dia::asegurar(&tx, ahora)?;
        let antes = tareas_vivas(&tx)?;
        let mut despues = antes.clone();
        reglas::mover(&mut despues, id, destino, posicion, ahora.utc)?;
        for (vieja, nueva) in antes.iter().zip(&despues) {
            if vieja != nueva {
                guardar(&tx, nueva, ahora.utc)?;
            }
        }
        if destino.es_del_dia() {
            dia::comprometer(&tx, id, ahora)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn sumar_enfoque(&mut self, id: Id, minutos: u32, ahora: &Momento) -> Resultado<()> {
        let cambiadas = self.conexion.execute(
            "UPDATE tareas SET minutos_enfoque = minutos_enfoque + ?2, actualizado_en = ?3
             WHERE id = ?1 AND borrado = 0",
            params![id, minutos, ahora.utc],
        )?;
        existe(cambiadas)
    }

    /// Borrado lógico. Si era parte del compromiso de hoy, lo sigue siendo.
    pub fn borrar_tarea(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        dia::asegurar(&tx, ahora)?;
        let cambiadas = tx.execute(
            "UPDATE tareas SET borrado = 1, actualizado_en = ?2 WHERE id = ?1 AND borrado = 0",
            params![id, ahora.utc],
        )?;
        existe(cambiadas)?;
        tx.commit()?;
        Ok(())
    }
}

fn existe(cambiadas: usize) -> Resultado<()> {
    if cambiadas == 0 {
        return Err(Error::NoExiste);
    }
    Ok(())
}
