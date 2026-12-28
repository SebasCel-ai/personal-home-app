//! Tiempo por sitio: solo dominio, día y segundos.

mod datos;

use chrono::NaiveDate;

use crate::{Id, almacen::Migracion};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion {
    nombre: "sitios/0001_inicial",
    sql: include_str!("0001_inicial.sql"),
}];

#[derive(Debug, Clone, PartialEq)]
pub struct RegistroSitio {
    pub id: Id,
    pub dominio: String,
    pub dia: NaiveDate,
    pub segundos: u32,
}
