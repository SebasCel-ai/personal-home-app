//! Hábitos y los días en que se cumplieron.

mod datos;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, Weekday};

use crate::{Id, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion {
        nombre: "habitos/0001_inicial",
        sql: include_str!("0001_inicial.sql"),
    },
    Migracion {
        nombre: "habitos/0030_orden_archivo_y_dias",
        sql: include_str!("0030_orden_archivo_y_dias.sql"),
    },
];

/// Conjunto de días de la semana: un bit por día, el lunes es el primero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiasSemana(u8);

impl DiasSemana {
    pub const TODOS: Self = Self(0b111_1111);

    pub fn de(dias: &[Weekday]) -> Self {
        Self(
            dias.iter()
                .fold(0, |bits, dia| bits | 1 << dia.num_days_from_monday()),
        )
    }

    pub fn incluye(self, dia: Weekday) -> bool {
        self.0 & (1 << dia.num_days_from_monday()) != 0
    }

    pub fn vacio(self) -> bool {
        self.0 == 0
    }
}

/// Cómo quedó un hábito en un día.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoDia {
    Cumplido,
    NoCumplido,
    /// No era uno de sus días, o el hábito todavía no existía. No es un fallo.
    NoTocaba,
    /// Toca hoy y aún hay tiempo.
    Pendiente,
    Futuro,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Habito {
    pub id: Id,
    pub nombre: String,
    /// Los días de ahora. Los de una fecha pasada están en `historial`.
    pub dias: DiasSemana,
    /// Los días que valen desde cada fecha.
    pub historial: BTreeMap<NaiveDate, DiasSemana>,
    pub archivado: bool,
    pub cumplidos: BTreeSet<NaiveDate>,
}

impl Habito {
    pub fn toca(&self, dia: NaiveDate) -> bool {
        self.historial
            .range(..=dia)
            .next_back()
            .is_some_and(|(_, dias)| dias.incluye(dia.weekday()))
    }

    pub fn cumplido(&self, dia: NaiveDate) -> bool {
        self.cumplidos.contains(&dia)
    }

    pub fn estado(&self, dia: NaiveDate, hoy: NaiveDate) -> EstadoDia {
        if dia > hoy {
            EstadoDia::Futuro
        } else if self.cumplido(dia) {
            EstadoDia::Cumplido
        } else if !self.toca(dia) {
            EstadoDia::NoTocaba
        } else if dia == hoy {
            EstadoDia::Pendiente
        } else {
            EstadoDia::NoCumplido
        }
    }
}
