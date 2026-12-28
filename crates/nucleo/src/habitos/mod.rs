//! Hábitos y los días en que se cumplieron.

mod datos;

use std::collections::BTreeSet;

use chrono::{Datelike, NaiveDate, Weekday};

use crate::{Id, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion {
    nombre: "habitos/0001_inicial",
    sql: include_str!("0001_inicial.sql"),
}];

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

#[derive(Debug, Clone, PartialEq)]
pub struct Habito {
    pub id: Id,
    pub nombre: String,
    pub dias: DiasSemana,
    pub cumplidos: BTreeSet<NaiveDate>,
}

impl Habito {
    pub fn toca(&self, dia: NaiveDate) -> bool {
        self.dias.incluye(dia.weekday())
    }

    pub fn cumplido(&self, dia: NaiveDate) -> bool {
        self.cumplidos.contains(&dia)
    }
}
