//! Tareas y notas, que son el mismo elemento.
//!
//! - [`reglas`][]: qué toca hoy, qué quedó de ayer, qué se ve.
//! - [`casillas`][]: las líneas `- [ ]` del texto y cuál es cada una tras editar.
//! - `sincronia`: en una tarea, cada casilla del texto es una subtarea.
//! - `curso`: lo que está en proceso, rutinas incluidas.

pub mod casillas;
mod curso;
mod datos;
mod migrar;
pub mod reglas;
mod sincronia;

use chrono::{DateTime, Days, NaiveDate, NaiveTime, Utc};
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

use crate::{Id, almacen::Migracion};

pub use curso::EnProceso;
pub(crate) use curso::respetar_tope;
pub(crate) use datos::cambiar_de_grupo;
pub use datos::{Arrastradas, Hallazgo};
pub(crate) use sincronia::{releer, reparar};

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion {
        nombre: "elementos/0001_inicial",
        sql: include_str!("0001_inicial.sql"),
        paso: Some(migrar::desde_tareas_y_notas),
    },
    Migracion::sql(
        "elementos/0002_tres_niveles",
        include_str!("0002_tres_niveles.sql"),
    ),
    Migracion::sql(
        "elementos/0003_unidas",
        include_str!("0003_unidas.sql"),
    ),
];

/// Tarea, subtarea y subtarea de esta.
pub const NIVELES: usize = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Estado {
    #[default]
    Pendiente,
    Proceso,
    Hecha,
}

impl Estado {
    pub const TODOS: [Self; 3] = [Self::Pendiente, Self::Proceso, Self::Hecha];

    pub fn clave(self) -> &'static str {
        match self {
            Self::Pendiente => "pendiente",
            Self::Proceso => "proceso",
            Self::Hecha => "hecha",
        }
    }
}

impl ToSql for Estado {
    fn to_sql(&self, destino: Assign) -> rusqlite::Result<()> {
        self.clave().to_sql(destino)
    }
}

impl FromSql for Estado {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        let clave = valor.as_str()?;
        Self::TODOS
            .into_iter()
            .find(|estado| estado.clave() == clave)
            .ok_or(FromSqlError::InvalidType)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Friccion {
    Facil = 1,
    Normal,
    Dificil,
}

impl Friccion {
    pub const TODAS: [Self; 3] = [Self::Facil, Self::Normal, Self::Dificil];

    /// De 1 a 3.
    pub fn de_nivel(nivel: u8) -> Option<Self> {
        Self::TODAS.into_iter().find(|f| *f as u8 == nivel)
    }

    pub fn nivel(self) -> u8 {
        self as u8
    }
}

impl ToSql for Friccion {
    fn to_sql(&self, destino: Assign) -> rusqlite::Result<()> {
        self.nivel().to_sql(destino)
    }
}

impl FromSql for Friccion {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::de_nivel(u8::column_result(valor)?).ok_or(FromSqlError::InvalidType)
    }
}

/// Una entrega o un rango de días, nunca los dos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Fecha {
    #[default]
    Sin,
    Entrega(NaiveDate),
    /// Se crea con [`Fecha::rango`], que deja el primer día antes del último.
    Rango {
        inicio: NaiveDate,
        fin: NaiveDate,
    },
}

impl Fecha {
    /// Los días pueden llegar en cualquier orden. Uno solo es una entrega.
    pub fn rango(uno: NaiveDate, otro: NaiveDate) -> Self {
        if uno == otro {
            Self::Entrega(uno)
        } else {
            Self::Rango {
                inicio: uno.min(otro),
                fin: uno.max(otro),
            }
        }
    }

    pub fn inicio(self) -> Option<NaiveDate> {
        match self {
            Self::Rango { inicio, .. } => Some(inicio),
            _ => None,
        }
    }

    pub fn fin(self) -> Option<NaiveDate> {
        match self {
            Self::Sin => None,
            Self::Entrega(fin) | Self::Rango { fin, .. } => Some(fin),
        }
    }

    pub fn primer_dia(self) -> Option<NaiveDate> {
        self.inicio().or(self.fin())
    }

    pub fn es_rango(self) -> bool {
        matches!(self, Self::Rango { .. })
    }

    /// Lleva la fecha a otro día. De un rango se mueve entero lo que haya entre
    /// `desde`, el día del que se tomó, y `hasta`.
    pub fn mover(self, desde: NaiveDate, hasta: NaiveDate) -> Self {
        let Self::Rango { inicio, fin } = self else {
            return Self::Entrega(hasta);
        };
        let pasos = (hasta - desde).num_days();
        let correr = |dia: NaiveDate| {
            let dias = Days::new(pasos.unsigned_abs());
            if pasos < 0 { dia - dias } else { dia + dias }
        };
        Self::Rango {
            inicio: correr(inicio),
            fin: correr(fin),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Elemento {
    pub id: Id,
    /// Vacío solo en una nota que aún no tiene nombre.
    pub titulo: String,
    /// Markdown.
    pub texto: String,
    /// Es solo una nota. Sus datos de tarea se guardan por si vuelve a serlo.
    pub es_nota: bool,
    /// Sale en Notas, aunque ahora sea una tarea.
    pub en_notas: bool,
    /// La tarea que la contiene, si es una subtarea.
    pub padre: Option<Id>,
    /// En una subtarea, la tarea en cuyo texto está su casilla: la que la
    /// contiene o una de más arriba.
    pub hoja: Option<Id>,
    pub proyecto: Option<Id>,
    pub carpeta: Option<Id>,
    pub estado: Estado,
    pub friccion: Option<Friccion>,
    pub fecha: Fecha,
    /// Solo con fecha.
    pub hora: Option<NaiveTime>,
    /// El día local en que se terminó.
    pub hecha_dia: Option<NaiveDate>,
    /// Desde cuándo está en proceso.
    pub tomada_en: Option<DateTime<Utc>>,
    /// Su lugar en «Mi orden».
    pub orden: i64,
    /// En una subtarea, qué casilla del texto de su `hoja` es, desde 0.
    pub casilla: Option<usize>,
    /// El subtítulo donde está su casilla. Vacío si va debajo de otra casilla.
    pub subtitulo: String,
    pub creada_en: DateTime<Utc>,
}

/// Lo que se puede indicar de una tarea además del título. Todo es opcional.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Detalles {
    pub estado: Estado,
    pub proyecto: Option<Id>,
    pub friccion: Option<Friccion>,
    pub fecha: Fecha,
    /// Sin fecha, la hora es de hoy.
    pub hora: Option<NaiveTime>,
}
