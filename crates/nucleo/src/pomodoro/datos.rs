use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use super::{Avance, Fase, Pomodoro, Tramo};
use crate::{Almacen, Error, Id, Momento, Resultado, ajustes};

fn activo(conexion: &Connection) -> Resultado<Option<Pomodoro>> {
    let pomodoro = conexion
        .prepare_cached(
            "SELECT id, fase, minutos, segundos_previos, corre_desde FROM pomodoros
             WHERE terminado_en IS NULL AND borrado = 0 ORDER BY actualizado_en DESC LIMIT 1",
        )?
        .query_row([], |fila| {
            let fase: String = fila.get(1)?;
            Ok(Pomodoro {
                id: fila.get(0)?,
                fase: if fase == "descanso" {
                    Fase::Descanso
                } else {
                    Fase::Trabajo
                },
                minutos: fila.get(2)?,
                segundos_previos: fila.get(3)?,
                corre_desde: fila.get(4)?,
                tareas: Vec::new(),
            })
        })
        .optional()?;
    let Some(mut pomodoro) = pomodoro else {
        return Ok(None);
    };
    pomodoro.tareas = conexion
        .prepare_cached(
            "SELECT tarea_id FROM pomodoros_tareas WHERE pomodoro_id = ?1 AND borrado = 0
             ORDER BY orden",
        )?
        .query_map([pomodoro.id], |fila| fila.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(Some(pomodoro))
}

fn crear(
    conexion: &Connection,
    fase: Fase,
    minutos: u32,
    tareas: &[Id],
    desde: DateTime<Utc>,
) -> Resultado<()> {
    let id = Id::nuevo();
    let clave = match fase {
        Fase::Trabajo => "enfoque",
        Fase::Descanso => "descanso",
    };
    conexion.execute(
        "INSERT INTO pomodoros (id, fase, minutos, corre_desde, actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        params![id, clave, minutos, desde],
    )?;
    for (orden, tarea) in (0..).zip(tareas) {
        conexion.execute(
            "INSERT INTO pomodoros_tareas (id, pomodoro_id, tarea_id, orden, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![Id::nuevo(), id, tarea, orden, desde],
        )?;
    }
    Ok(())
}

/// El día y la hora locales de un instante, por su distancia a `ahora`.
fn local(instante: DateTime<Utc>, ahora: &Momento) -> (NaiveDate, NaiveTime) {
    let local = ahora.dia.and_time(ahora.hora) - (ahora.utc - instante);
    (local.date(), local.time())
}

/// El rato de trabajo que corre, si hay.
fn tramo_abierto(pomodoro: &Pomodoro, ahora: &Momento) -> Option<(NaiveDate, NaiveTime, u32)> {
    let desde = pomodoro
        .corre_desde
        .filter(|_| pomodoro.fase == Fase::Trabajo)?;
    let segundos = pomodoro.segundos(ahora.utc) - pomodoro.segundos_previos;
    let (dia, hora) = local(desde, ahora);
    (segundos > 0).then_some((dia, hora, segundos))
}

/// Deja de correr y guarda el rato que llevaba.
fn detener(conexion: &Connection, pomodoro: &Pomodoro, ahora: &Momento) -> Resultado<()> {
    if let Some((dia, desde, segundos)) = tramo_abierto(pomodoro, ahora) {
        conexion.execute(
            "INSERT INTO pomodoros_tramos (id, pomodoro_id, dia, desde, segundos, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![Id::nuevo(), pomodoro.id, dia, desde, segundos, ahora.utc],
        )?;
    }
    conexion.execute(
        "UPDATE pomodoros SET segundos_previos = ?2, corre_desde = NULL, actualizado_en = ?3
         WHERE id = ?1",
        params![pomodoro.id, pomodoro.segundos(ahora.utc), ahora.utc],
    )?;
    Ok(())
}

fn terminar(
    conexion: &Connection,
    pomodoro: &Pomodoro,
    fin: DateTime<Utc>,
    ahora: &Momento,
) -> Resultado<()> {
    detener(conexion, pomodoro, ahora)?;
    let completo = pomodoro.fase == Fase::Trabajo && pomodoro.segundos_restantes(ahora.utc) == 0;
    conexion.execute(
        "UPDATE pomodoros SET terminado_en = ?2, dia = ?3, completo = ?4, actualizado_en = ?5
         WHERE id = ?1",
        params![pomodoro.id, fin, local(fin, ahora).0, completo, ahora.utc],
    )?;
    Ok(())
}

/// Cuándo llegó al final, si ya llegó.
fn fin_cumplido(pomodoro: &Pomodoro, ahora: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let faltaban = pomodoro
        .duracion()
        .saturating_sub(pomodoro.segundos_previos);
    let fin = pomodoro.corre_desde? + TimeDelta::seconds(faltaban.into());
    (fin <= ahora).then_some(fin)
}

impl Almacen {
    pub fn pomodoro(&self) -> Resultado<Option<Pomodoro>> {
        activo(&self.conexion)
    }

    /// Empieza uno con esas tareas y rutinas, o con ninguna. Termina el que hubiera.
    pub fn empezar_pomodoro(
        &mut self,
        minutos: u32,
        tareas: &[Id],
        ahora: &Momento,
    ) -> Resultado<()> {
        if !ajustes::TRABAJO.contains(&minutos) {
            return Err(Error::invalido("Un pomodoro dura entre 10 y 90 minutos"));
        }
        let tx = self.conexion.transaction()?;
        while let Some(anterior) = activo(&tx)? {
            terminar(&tx, &anterior, ahora.utc, ahora)?;
        }
        crear(&tx, Fase::Trabajo, minutos, tareas, ahora.utc)?;
        tx.commit()?;
        Ok(())
    }

    pub fn pausar_pomodoro(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let pomodoro = activo(&tx)?.ok_or(Error::NoExiste)?;
        detener(&tx, &pomodoro, ahora)?;
        tx.commit()?;
        Ok(())
    }

    pub fn seguir_pomodoro(&mut self, ahora: &Momento) -> Resultado<()> {
        let pomodoro = self.pomodoro()?.ok_or(Error::NoExiste)?;
        if pomodoro.en_pausa() {
            self.conexion.execute(
                "UPDATE pomodoros SET corre_desde = ?2, actualizado_en = ?2 WHERE id = ?1",
                params![pomodoro.id, ahora.utc],
            )?;
        }
        Ok(())
    }

    /// Termina el trabajo antes de tiempo o salta el descanso. No arranca otro.
    pub fn terminar_pomodoro(&mut self, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        if let Some(pomodoro) = activo(&tx)? {
            terminar(&tx, &pomodoro, ahora.utc, ahora)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Hay que llamarla cada segundo mientras corra. Al terminar el trabajo
    /// empieza el descanso; al terminar el descanso queda quieto.
    pub fn avanzar_pomodoro(&mut self, ahora: &Momento) -> Resultado<Avance> {
        let mut avance = Avance::default();
        // Lo habitual es que falte tiempo: así no se ocupa la base cada segundo.
        let falta = |p: &Pomodoro| fin_cumplido(p, ahora.utc).is_none();
        if self.pomodoro()?.as_ref().is_none_or(falta) {
            return Ok(avance);
        }
        let tx = self.conexion.transaction()?;
        // Con el equipo suspendido pudieron terminar los dos.
        while let Some(pomodoro) = activo(&tx)? {
            let Some(fin) = fin_cumplido(&pomodoro, ahora.utc) else {
                break;
            };
            terminar(&tx, &pomodoro, fin, ahora)?;
            match pomodoro.fase {
                Fase::Trabajo => {
                    avance.termino_trabajo = true;
                    let minutos = ajustes::leer(&tx)?.descanso;
                    crear(&tx, Fase::Descanso, minutos, &pomodoro.tareas, fin)?;
                }
                Fase::Descanso => avance.termino_descanso = true,
            }
        }
        tx.commit()?;
        Ok(avance)
    }

    /// Los ratos de trabajo de un día, incluido el que corre.
    pub fn tramos_del_dia(&self, dia: NaiveDate, ahora: &Momento) -> Resultado<Vec<Tramo>> {
        let mut tramos: Vec<(Id, Tramo)> = self
            .conexion
            .prepare_cached(
                "SELECT pomodoro_id, dia, desde, segundos FROM pomodoros_tramos
                 WHERE dia = ?1 AND borrado = 0 ORDER BY desde",
            )?
            .query_map([dia], |fila| {
                let tramo = Tramo {
                    dia: fila.get(1)?,
                    desde: fila.get(2)?,
                    segundos: fila.get(3)?,
                    nombres: Vec::new(),
                };
                Ok((fila.get(0)?, tramo))
            })?
            .collect::<Result<_, _>>()?;
        if let Some(pomodoro) = self.pomodoro()?
            && let Some((suyo, desde, segundos)) = tramo_abierto(&pomodoro, ahora)
            && suyo == dia
        {
            let nombres = Vec::new();
            tramos.push((
                pomodoro.id,
                Tramo {
                    dia,
                    desde,
                    segundos,
                    nombres,
                },
            ));
        }
        // También los nombres de lo que ya se borró: ese rato existió.
        let mut consulta = self.conexion.prepare_cached(
            "SELECT coalesce(e.titulo, h.nombre) FROM pomodoros_tareas p
             LEFT JOIN elementos e ON e.id = p.tarea_id
             LEFT JOIN habitos h ON h.id = p.tarea_id
             WHERE p.pomodoro_id = ?1 AND p.borrado = 0
                AND coalesce(e.titulo, h.nombre) IS NOT NULL ORDER BY p.orden",
        )?;
        for (pomodoro, tramo) in &mut tramos {
            tramo.nombres = consulta
                .query_map([*pomodoro], |fila| fila.get(0))?
                .collect::<Result<_, _>>()?;
        }
        Ok(tramos.into_iter().map(|(_, tramo)| tramo).collect())
    }

    /// Cuántos pomodoros completos hubo cada día. Los días sin ninguno no salen.
    pub fn pomodoros_por_dia(
        &self,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> Resultado<BTreeMap<NaiveDate, usize>> {
        let dias = self
            .conexion
            .prepare_cached(
                "SELECT dia, count(*) FROM pomodoros
                 WHERE completo = 1 AND borrado = 0 AND dia BETWEEN ?1 AND ?2 GROUP BY dia",
            )?
            .query_map([desde, hasta], |fila| Ok((fila.get(0)?, fila.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(dias)
    }
}
