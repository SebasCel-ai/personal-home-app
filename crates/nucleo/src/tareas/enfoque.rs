//! El pomodoro: un enfoque ligado a la tarea en curso, o un descanso.
//!
//! El tiempo sale siempre del reloj. Nadie cuenta segundos, así que suspender
//! el equipo o cerrar la app no lo daña.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Columna, tareas_vivas};
use crate::{Almacen, Error, Id, Momento, Resultado, ajustes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Guarda la tarea que recibe los minutos.
    Enfoque(Id),
    Descanso,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pomodoro {
    pub id: Id,
    pub fase: Fase,
    pub minutos: u32,
    /// Lo corrido antes de la última pausa.
    pub segundos_previos: u32,
    /// Desde cuándo corre; `None` en pausa.
    pub corre_desde: Option<DateTime<Utc>>,
}

impl Pomodoro {
    pub fn en_pausa(&self) -> bool {
        self.corre_desde.is_none()
    }

    /// Segundos corridos, sin pasar de la duración ni retroceder si el reloj
    /// del equipo se atrasa.
    pub fn segundos(&self, ahora: DateTime<Utc>) -> u32 {
        let tramo = self
            .corre_desde
            .map_or(0, |desde| (ahora - desde).num_seconds().max(0));
        let total = i64::from(self.segundos_previos) + tramo;
        total.min(self.duracion()) as u32
    }

    pub fn cumplido(&self, ahora: DateTime<Utc>) -> bool {
        i64::from(self.segundos(ahora)) >= self.duracion()
    }

    /// Minutos que quedan, contando el que está en marcha.
    pub fn minutos_restantes(&self, ahora: DateTime<Utc>) -> u32 {
        self.minutos - self.segundos(ahora) / 60
    }

    fn duracion(&self) -> i64 {
        i64::from(self.minutos) * 60
    }
}

fn leer(fila: &Row<'_>) -> rusqlite::Result<Pomodoro> {
    let tarea: Option<Id> = fila.get("tarea_id")?;
    Ok(Pomodoro {
        id: fila.get("id")?,
        fase: tarea.map_or(Fase::Descanso, Fase::Enfoque),
        minutos: fila.get("minutos")?,
        segundos_previos: fila.get("segundos_previos")?,
        corre_desde: fila.get("corre_desde")?,
    })
}

fn activo(conexion: &Connection) -> Resultado<Option<Pomodoro>> {
    let pomodoro = conexion
        .prepare_cached(
            "SELECT * FROM pomodoros WHERE terminado_en IS NULL AND borrado = 0
             ORDER BY actualizado_en DESC LIMIT 1",
        )?
        .query_row([], leer)
        .optional()?;
    Ok(pomodoro)
}

/// Termina el pomodoro activo, si hay, y suma sus minutos a la tarea.
fn terminar(conexion: &Connection, ahora: &Momento) -> Resultado<()> {
    let Some(pomodoro) = activo(conexion)? else {
        return Ok(());
    };
    let segundos = pomodoro.segundos(ahora.utc);
    conexion.execute(
        "UPDATE pomodoros SET segundos_previos = ?1, corre_desde = NULL, terminado_en = ?2,
            actualizado_en = ?2
         WHERE terminado_en IS NULL AND borrado = 0",
        params![segundos, ahora.utc],
    )?;
    if let Fase::Enfoque(tarea) = pomodoro.fase {
        // También si se borró: al deshacer, la tarea vuelve con sus minutos.
        conexion.execute(
            "UPDATE tareas SET minutos_enfoque = minutos_enfoque + ?2, actualizado_en = ?3
             WHERE id = ?1",
            params![tarea, segundos / 60, ahora.utc],
        )?;
    }
    Ok(())
}

fn empezar(conexion: &Connection, fase: Fase, minutos: u32, ahora: &Momento) -> Resultado<()> {
    terminar(conexion, ahora)?;
    let (clave, tarea) = match fase {
        Fase::Enfoque(tarea) => ("enfoque", Some(tarea)),
        Fase::Descanso => ("descanso", None),
    };
    conexion.execute(
        "INSERT INTO pomodoros (id, fase, tarea_id, minutos, corre_desde, actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![Id::nuevo(), clave, tarea, minutos, ahora.utc],
    )?;
    Ok(())
}

/// Un enfoque no sigue si su tarea dejó de estar en curso.
pub(super) fn soltar_si_cambio(conexion: &Connection, ahora: &Momento) -> Resultado<()> {
    if let Some(Pomodoro {
        fase: Fase::Enfoque(id),
        ..
    }) = activo(conexion)?
    {
        let sigue = tareas_vivas(conexion)?
            .iter()
            .any(|t| t.id == id && t.columna == Columna::Curso);
        if !sigue {
            terminar(conexion, ahora)?;
        }
    }
    Ok(())
}

impl Almacen {
    pub fn pomodoro(&self) -> Resultado<Option<Pomodoro>> {
        activo(&self.conexion)
    }

    /// Empieza un enfoque en la tarea en curso.
    pub fn empezar_enfoque(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let tarea = tareas_vivas(&tx)?
            .into_iter()
            .find(|t| t.columna == Columna::Curso)
            .ok_or(Error::NoExiste)?;
        let minutos = ajustes::leer(&tx)?.minutos_enfoque;
        empezar(&tx, Fase::Enfoque(tarea.id), minutos, ahora)?;
        tx.commit()?;
        Ok(())
    }

    pub fn empezar_descanso(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let minutos = ajustes::leer(&tx)?.minutos_descanso;
        empezar(&tx, Fase::Descanso, minutos, ahora)?;
        tx.commit()?;
        Ok(())
    }

    /// Pausa el pomodoro si corre, o lo sigue si está en pausa.
    pub fn pausar_o_seguir(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let pomodoro = activo(&tx)?.ok_or(Error::NoExiste)?;
        let corre_desde = pomodoro.en_pausa().then_some(ahora.utc);
        tx.execute(
            "UPDATE pomodoros SET segundos_previos = ?2, corre_desde = ?3, actualizado_en = ?4
             WHERE id = ?1",
            params![
                pomodoro.id,
                pomodoro.segundos(ahora.utc),
                corre_desde,
                ahora.utc
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Termina la fase, cumplida o no. No arranca otra.
    pub fn terminar_pomodoro(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        terminar(&tx, ahora)?;
        tx.commit()?;
        Ok(())
    }
}
