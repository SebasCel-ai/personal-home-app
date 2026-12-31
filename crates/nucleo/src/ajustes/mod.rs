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
    Migracion::sql("ajustes/0060_lateral", include_str!("0060_lateral.sql")),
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
            "INSERT INTO preferencias (id, en_proceso, trabajo, descanso, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (id) DO UPDATE SET en_proceso = ?2, trabajo = ?3, descanso = ?4,
                 actualizado_en = ?5, borrado = 0",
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

    /// Si se dejó cerrado el lateral de la ventana ancha.
    pub fn lateral_cerrado(&self) -> Resultado<bool> {
        let cerrado = self
            .conexion
            .prepare_cached("SELECT lateral_cerrado FROM preferencias WHERE borrado = 0")?
            .query_row([], |fila| fila.get(0))
            .optional()?;
        Ok(cerrado.unwrap_or_default())
    }

    pub fn guardar_lateral(&mut self, cerrado: bool, ahora: &Momento) -> Resultado<()> {
        // Sin una fila todavía, lo demás queda como viene.
        let ajustes = self.ajustes()?;
        self.conexion.execute(
            "INSERT INTO preferencias
                 (id, en_proceso, trabajo, descanso, lateral_cerrado, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET lateral_cerrado = ?5, actualizado_en = ?6",
            params![
                Id::de_clave("ajustes"),
                ajustes.en_proceso,
                ajustes.trabajo,
                ajustes.descanso,
                cerrado,
                ahora.utc
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_lateral_y_los_demas_ajustes_no_se_pisan() {
        let mut almacen = Almacen::en_memoria().unwrap();
        let ahora = Momento::ahora();
        assert!(!almacen.lateral_cerrado().unwrap());
        almacen.guardar_lateral(true, &ahora).unwrap();
        assert_eq!(almacen.ajustes().unwrap(), Ajustes::default());
        assert!(almacen.lateral_cerrado().unwrap());

        let otros = Ajustes {
            trabajo: 50,
            ..Ajustes::default()
        };
        almacen.guardar_ajustes(otros, &ahora).unwrap();
        assert!(almacen.lateral_cerrado().unwrap());
        almacen.guardar_lateral(false, &ahora).unwrap();
        assert_eq!(almacen.ajustes().unwrap(), otros);
        assert!(!almacen.lateral_cerrado().unwrap());
    }
}
