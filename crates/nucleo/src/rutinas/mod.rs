//! Rutinas: lo que se repite ciertos días de la semana. Sin rachas.
//!
//! Se guardan en las tablas `habitos*`, que es como se llamaban antes.

mod datos;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};

use crate::{Id, almacen::Migracion};

pub(crate) use datos::{en_proceso, soltar, tomar};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion::sql(
    "rutinas/0001_hora_y_texto",
    include_str!("0001_hora_y_texto.sql"),
)];

/// Conjunto de días de la semana: un bit por día, el lunes es el primero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiasSemana(u8);

impl DiasSemana {
    pub const TODOS: Self = Self(0b111_1111);
    pub const LUNES_A_VIERNES: Self = Self(0b001_1111);
    pub const FIN_DE_SEMANA: Self = Self(0b110_0000);

    pub fn de(dias: &[Weekday]) -> Self {
        Self(
            dias.iter()
                .fold(0, |bits, dia| bits | 1 << dia.num_days_from_monday()),
        )
    }

    pub fn incluye(self, dia: Weekday) -> bool {
        self.0 & (1 << dia.num_days_from_monday()) != 0
    }

    /// Con ese día si no estaba, o sin él.
    pub fn alternar(self, dia: Weekday) -> Self {
        Self(self.0 ^ (1 << dia.num_days_from_monday()))
    }

    pub fn vacio(self) -> bool {
        self.0 == 0
    }
}

/// Cómo quedó una rutina en un día.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoDia {
    Hecha,
    SinHacer,
    /// No era uno de sus días, o la rutina todavía no existía. No es un fallo.
    NoToca,
    /// Toca hoy y aún hay tiempo.
    Pendiente,
    Futuro,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rutina {
    pub id: Id,
    pub nombre: String,
    /// Los días de ahora. Los de una fecha pasada están en `historial`.
    pub dias: DiasSemana,
    pub hora: Option<NaiveTime>,
    /// Markdown.
    pub texto: String,
    /// Los días que valen desde cada fecha.
    pub historial: BTreeMap<NaiveDate, DiasSemana>,
    pub hechas: BTreeSet<NaiveDate>,
    /// El día en que se puso en proceso.
    pub proceso_dia: Option<NaiveDate>,
}

impl Rutina {
    pub fn toca(&self, dia: NaiveDate) -> bool {
        self.historial
            .range(..=dia)
            .next_back()
            .is_some_and(|(_, dias)| dias.incluye(dia.weekday()))
    }

    pub fn hecha(&self, dia: NaiveDate) -> bool {
        self.hechas.contains(&dia)
    }

    pub fn en_proceso(&self, hoy: NaiveDate) -> bool {
        self.proceso_dia == Some(hoy) && !self.hecha(hoy)
    }

    pub fn estado(&self, dia: NaiveDate, hoy: NaiveDate) -> EstadoDia {
        if dia > hoy {
            EstadoDia::Futuro
        } else if self.hecha(dia) {
            EstadoDia::Hecha
        } else if !self.toca(dia) {
            EstadoDia::NoToca
        } else if dia == hoy {
            EstadoDia::Pendiente
        } else {
            EstadoDia::SinHacer
        }
    }

    /// Cuántas veces se hizo y cuántas tocaba, del primero del mes a ese día.
    pub fn del_mes(&self, hasta: NaiveDate) -> (usize, usize) {
        let primero = hasta.with_day(1).unwrap_or(hasta);
        let dias = primero.iter_days().take_while(|dia| *dia <= hasta);
        let tocaban: Vec<NaiveDate> = dias.filter(|dia| self.toca(*dia)).collect();
        let hechas = tocaban.iter().filter(|dia| self.hecha(**dia)).count();
        (hechas, tocaban.len())
    }
}
