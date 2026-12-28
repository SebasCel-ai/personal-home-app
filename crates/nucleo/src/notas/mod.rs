//! Notas en Markdown, agrupadas por carpeta, y sus tareas enlazadas.
//!
//! - [`casillas`][]: qué líneas son `[ ]` y cuál es cada una tras editar.
//! - [`fechas`][]: la fecha escrita al final de una línea.
//! - [`enlaces`][]: `[[Título]]`.
//! - [`bloques`][]: el texto partido para leerlo.
//! - [`importar`][]: copiar una carpeta de Obsidian.

pub mod bloques;
pub mod casillas;
mod datos;
pub mod enlaces;
mod enlazadas;
pub mod fechas;
pub mod importar;
mod texto;

use chrono::{DateTime, Utc};

use crate::{Id, almacen::Migracion};

pub use enlazadas::Sincronizacion;
pub use texto::plegar;

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion {
        nombre: "notas/0001_inicial",
        sql: include_str!("0001_inicial.sql"),
    },
    Migracion {
        nombre: "notas/0020_editor",
        sql: include_str!("0020_editor.sql"),
    },
];

#[derive(Debug, Clone, PartialEq)]
pub struct Nota {
    pub id: Id,
    pub titulo: String,
    /// Vacía si la nota no está en ninguna carpeta. Las internas se separan
    /// con `/`.
    pub carpeta: String,
    pub cuerpo: String,
    pub actualizado_en: DateTime<Utc>,
}

/// Una nota sin su texto, para las listas.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenNota {
    pub id: Id,
    pub titulo: String,
    pub carpeta: String,
    pub actualizado_en: DateTime<Utc>,
    /// Al buscar, la línea donde aparece. Vacío si solo coincide el título.
    pub fragmento: String,
}
