//! Notas en Markdown, agrupadas por carpeta.

mod datos;

use chrono::{DateTime, Utc};

use crate::{Id, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion {
    nombre: "notas/0001_inicial",
    sql: include_str!("0001_inicial.sql"),
}];

#[derive(Debug, Clone, PartialEq)]
pub struct Nota {
    pub id: Id,
    pub titulo: String,
    /// Vacía si la nota no está en ninguna carpeta.
    pub carpeta: String,
    pub cuerpo: String,
    pub actualizado_en: DateTime<Utc>,
}
