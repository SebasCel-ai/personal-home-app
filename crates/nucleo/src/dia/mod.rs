//! El día: qué se comprometió, si se cerró y cuánto Instagram se usó.

mod datos;
pub mod reglas;

use chrono::{DateTime, NaiveDate, Utc};

use crate::{Id, almacen::Migracion};

pub(crate) use datos::{asegurar, comprometer};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion {
    nombre: "dia/0001_inicial",
    sql: include_str!("0001_inicial.sql"),
}];

#[derive(Debug, Clone, PartialEq)]
pub struct RegistroDia {
    pub id: Id,
    pub dia: NaiveDate,
    /// Tareas que estuvieron en Hoy o En curso durante el día. Solo crece:
    /// moverlas o borrarlas no las saca de aquí.
    pub compromiso: Vec<Id>,
    pub cerrado_en: Option<DateTime<Utc>>,
    pub segundos_instagram: u32,
}

impl RegistroDia {
    pub fn cerrado(&self) -> bool {
        self.cerrado_en.is_some()
    }
}
