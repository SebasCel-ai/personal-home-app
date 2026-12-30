//! El pomodoro: un rato de trabajo y su descanso.
//!
//! El tiempo sale siempre del reloj. Nadie cuenta segundos, así que suspender
//! el equipo o cerrar la app no lo daña.

mod datos;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};

use crate::{Id, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion::sql(
    "pomodoro/0001_del_dia",
    include_str!("0001_del_dia.sql"),
)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    Trabajo,
    Descanso,
}

/// El que está en marcha.
#[derive(Debug, Clone, PartialEq)]
pub struct Pomodoro {
    pub id: Id,
    pub fase: Fase,
    pub minutos: u32,
    /// Lo corrido antes de la última pausa.
    pub segundos_previos: u32,
    /// Desde cuándo corre; `None` en pausa.
    pub corre_desde: Option<DateTime<Utc>>,
    /// Las tareas y rutinas que lleva. En un descanso, las del trabajo anterior.
    pub tareas: Vec<Id>,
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
        total.min(i64::from(self.duracion())) as u32
    }

    pub fn segundos_restantes(&self, ahora: DateTime<Utc>) -> u32 {
        self.duracion() - self.segundos(ahora)
    }

    fn duracion(&self) -> u32 {
        self.minutos * 60
    }
}

/// Un rato de trabajo seguido.
#[derive(Debug, Clone, PartialEq)]
pub struct Tramo {
    pub dia: NaiveDate,
    /// Hora local en que empezó. Puede terminar después de medianoche.
    pub desde: NaiveTime,
    pub segundos: u32,
    /// Los nombres de las tareas y rutinas que llevaba.
    pub nombres: Vec<String>,
}

/// Lo que pasó al llegar al final de una fase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Avance {
    pub termino_trabajo: bool,
    pub termino_descanso: bool,
}
