//! Rutinas: lo que se repite ciertos días. Sin rachas.
//!
//! Se guardan en las tablas `habitos*`, que es como se llamaban antes.

mod datos;
mod repeticion;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, Days, NaiveDate, NaiveTime, Weekday};

use crate::{Id, almacen::Migracion};

pub(crate) use datos::{en_proceso, soltar, tomar};
pub use repeticion::{Repeticion, lunes};

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion::sql(
        "rutinas/0001_hora_y_texto",
        include_str!("0001_hora_y_texto.sql"),
    ),
    Migracion::sql(
        "rutinas/0002_repeticion",
        include_str!("0002_repeticion.sql"),
    ),
];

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

    /// De lunes a domingo.
    pub fn lista(self) -> impl Iterator<Item = Weekday> {
        let dias = (0..7u8).filter_map(|i| Weekday::try_from(i).ok());
        dias.filter(move |dia| self.incluye(*dia))
    }
}

/// Cómo quedó una rutina en un día.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoDia {
    Hecha,
    SinHacer,
    /// No era uno de sus días, la rutina todavía no existía o, en las de tantas
    /// por semana, quedaban días para cumplir. No es un fallo.
    NoToca,
    /// Toca hoy y aún hay tiempo.
    Pendiente,
    Futuro,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rutina {
    pub id: Id,
    pub nombre: String,
    /// Como se repite ahora. Lo de una fecha pasada está en `historial`.
    pub repite: Repeticion,
    pub hora: Option<NaiveTime>,
    /// Markdown.
    pub texto: String,
    /// Cómo se repite desde cada fecha.
    pub historial: BTreeMap<NaiveDate, Repeticion>,
    pub hechas: BTreeSet<NaiveDate>,
    /// El día en que se puso en proceso.
    pub proceso_dia: Option<NaiveDate>,
}

impl Rutina {
    /// La que vale ese día, y desde cuándo.
    fn regla(&self, dia: NaiveDate) -> Option<(NaiveDate, Repeticion)> {
        let (desde, regla) = self.historial.range(..=dia).next_back()?;
        Some((*desde, *regla))
    }

    /// Si ese día se puede hacer. Las de tantas por semana dejan de tocar al
    /// cumplirlas.
    pub fn toca(&self, dia: NaiveDate) -> bool {
        match self.regla(dia) {
            Some((_, Repeticion::Veces(veces))) => {
                self.hecha(dia) || self.hechas_en_la_semana(dia) < veces
            }
            Some((_, regla)) => regla.incluye(dia),
            None => false,
        }
    }

    /// Si no hacerla ese día es un fallo. En las de tantas por semana solo lo es
    /// cuando ya no quedaban días para cumplir, y nunca en una semana empezada.
    fn falla(&self, dia: NaiveDate) -> bool {
        match self.regla(dia) {
            Some((desde, Repeticion::Veces(veces))) => {
                let lunes = lunes(dia);
                let antes = self.hechas.range(lunes..dia).count() as u32;
                let quedan = 6 - dia.weekday().num_days_from_monday();
                desde <= lunes && !self.hecha(dia) && antes + quedan < veces
            }
            _ => self.toca(dia) && !self.hecha(dia),
        }
    }

    fn hechas_en_la_semana(&self, dia: NaiveDate) -> u32 {
        let lunes = lunes(dia);
        self.hechas.range(lunes..lunes + Days::new(7)).count() as u32
    }

    /// Cuántas van en la semana de ese día y cuántas son. Nada si tiene días
    /// fijos.
    pub fn de_la_semana(&self, dia: NaiveDate) -> Option<(u32, u32)> {
        match self.regla(dia)? {
            (_, Repeticion::Veces(veces)) => Some((self.hechas_en_la_semana(dia), veces)),
            _ => None,
        }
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
        } else if dia == hoy && self.toca(dia) {
            EstadoDia::Pendiente
        } else if self.falla(dia) {
            EstadoDia::SinHacer
        } else {
            EstadoDia::NoToca
        }
    }

    /// Cuántas veces se hizo y cuántas tocaba, del primero del mes a ese día.
    pub fn del_mes(&self, hasta: NaiveDate) -> (usize, usize) {
        let primero = hasta.with_day(1).unwrap_or(hasta);
        let dias = || primero.iter_days().take_while(|dia| *dia <= hasta);
        let hechas = dias().filter(|dia| self.hecha(*dia)).count();
        let faltan = dias().filter(|dia| self.falla(*dia)).count();
        (hechas, hechas + faltan)
    }
}
