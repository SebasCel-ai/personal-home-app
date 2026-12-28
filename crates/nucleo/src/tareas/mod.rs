//! Tareas y las reglas del tablero.

mod datos;
pub mod enfoque;
pub mod reglas;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

use crate::{Id, almacen::Migracion};

pub(crate) use datos::tareas_vivas;

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion {
        nombre: "tareas/0001_inicial",
        sql: include_str!("0001_inicial.sql"),
    },
    Migracion {
        nombre: "tareas/0010_enfoque",
        sql: include_str!("0010_enfoque.sql"),
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Columna {
    Bandeja,
    Hoy,
    Curso,
    Hecho,
}

impl Columna {
    /// Hoy y En curso son el plan del día.
    pub fn es_del_dia(self) -> bool {
        matches!(self, Self::Hoy | Self::Curso)
    }

    pub fn clave(self) -> &'static str {
        match self {
            Self::Bandeja => "bandeja",
            Self::Hoy => "hoy",
            Self::Curso => "curso",
            Self::Hecho => "hecho",
        }
    }

    pub fn de_clave(clave: &str) -> Option<Self> {
        [Self::Bandeja, Self::Hoy, Self::Curso, Self::Hecho]
            .into_iter()
            .find(|columna| columna.clave() == clave)
    }
}

impl ToSql for Columna {
    fn to_sql(&self, destino: Assign) -> rusqlite::Result<()> {
        self.clave().to_sql(destino)
    }
}

impl FromSql for Columna {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::de_clave(valor.as_str()?).ok_or(FromSqlError::InvalidType)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tarea {
    pub id: Id,
    pub titulo: String,
    pub columna: Columna,
    /// Posición dentro de su columna, desde 0.
    pub orden: i64,
    pub fecha: Option<NaiveDate>,
    pub hora: Option<NaiveTime>,
    pub nota_id: Option<Id>,
    pub minutos_enfoque: u32,
    pub veces_pospuesta: u32,
    pub pospuesta_en: Option<DateTime<Utc>>,
    pub creada_en: DateTime<Utc>,
    pub terminada_en: Option<DateTime<Utc>>,
    /// Un comienzo más corto, para lo que se ha pospuesto varias veces.
    pub primer_paso: Option<String>,
}

/// Lo que se puede escribir de una tarea sin moverla de columna.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DetallesTarea {
    pub titulo: String,
    pub fecha: Option<NaiveDate>,
    pub hora: Option<NaiveTime>,
    pub nota_id: Option<Id>,
}

impl DetallesTarea {
    pub fn con_titulo(titulo: impl Into<String>) -> Self {
        Self {
            titulo: titulo.into(),
            ..Self::default()
        }
    }
}
