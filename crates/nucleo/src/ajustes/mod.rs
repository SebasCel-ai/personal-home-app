//! Preferencias. Mientras no se guarde nada valen las de [`Ajustes::default`].

mod una_vez;

pub use una_vez::UnaVez;

use std::ops::RangeInclusive;

use rusqlite::{Connection, OptionalExtension, params};

use crate::{Almacen, Error, Id, Momento, Resultado, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion::sql(
        "ajustes/0040_preferencias",
        include_str!("0040_preferencias.sql"),
    ),
    Migracion::sql("ajustes/0050_una_vez", include_str!("0050_una_vez.sql")),
];

pub const EN_PROCESO: RangeInclusive<u32> = 1..=5;
pub const TRABAJO: RangeInclusive<u32> = 10..=90;
pub const DESCANSO: RangeInclusive<u32> = 5..=30;
/// Los minutos cambian de 5 en 5.
pub const PASO: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ajustes {
    /// Cuántas tareas y rutinas pueden estar en proceso a la vez.
    pub en_proceso: u32,
    /// Minutos de un pomodoro.
    pub trabajo: u32,
    /// Minutos de su descanso.
    pub descanso: u32,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            en_proceso: 3,
            trabajo: 25,
            descanso: 5,
        }
    }
}

pub(crate) fn leer(conexion: &Connection) -> Resultado<Ajustes> {
    let ajustes = conexion
        .prepare_cached("SELECT en_proceso, trabajo, descanso FROM preferencias WHERE borrado = 0")?
        .query_row([], |fila| {
            Ok(Ajustes {
                en_proceso: fila.get(0)?,
                trabajo: fila.get(1)?,
                descanso: fila.get(2)?,
            })
        })
        .optional()?;
    Ok(ajustes.unwrap_or_default())
}

impl Almacen {
    pub fn ajustes(&self) -> Resultado<Ajustes> {
        leer(&self.conexion)
    }

    /// Bajar el límite no devuelve lo que ya está en proceso.
    pub fn guardar_ajustes(&mut self, ajustes: Ajustes, ahora: &Momento) -> Resultado<()> {
        let en_pasos = [ajustes.trabajo, ajustes.descanso]
            .iter()
            .all(|minutos| minutos % PASO == 0);
        if !en_pasos
            || !EN_PROCESO.contains(&ajustes.en_proceso)
            || !TRABAJO.contains(&ajustes.trabajo)
            || !DESCANSO.contains(&ajustes.descanso)
        {
            return Err(Error::invalido("Ese valor no se puede usar"));
        }
        self.conexion.execute(
            "INSERT OR REPLACE INTO preferencias (id, en_proceso, trabajo, descanso, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                Id::de_clave("ajustes"),
                ajustes.en_proceso,
                ajustes.trabajo,
                ajustes.descanso,
                ahora.utc
            ],
        )?;
        Ok(())
    }
}
