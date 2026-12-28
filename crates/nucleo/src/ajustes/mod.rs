//! Preferencias. Mientras no se guarde nada valen las de [`Ajustes::default`].
//!
//! Aflojar un bloqueo vale desde el día siguiente; endurecerlo, al instante.
//! TikTok no se puede quitar.
//! Lo que vale hoy lo da [`Almacen::ajustes`](crate::Almacen::ajustes).

mod datos;
pub mod reglas;

use chrono::{NaiveDate, NaiveTime};
use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};

use crate::{Error, Id, Resultado, almacen::Migracion};

pub(crate) use datos::leer;
pub use reglas::Cambio;
use reglas::es_dominio;

pub(crate) const MIGRACIONES: &[Migracion] = &[
    Migracion {
        nombre: "ajustes/0001_inicial",
        sql: include_str!("0001_inicial.sql"),
    },
    Migracion {
        nombre: "ajustes/0030_pendientes",
        sql: include_str!("0030_pendientes.sql"),
    },
];

pub const MAXIMO_INSTAGRAM: u32 = 30;
/// Queda siempre bloqueado: no se puede quitar.
pub const SITIO_FIJO: &str = "tiktok.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letra {
    Figtree,
    Geist,
    Outfit,
}

impl Letra {
    pub const TODAS: [Self; 3] = [Self::Figtree, Self::Geist, Self::Outfit];

    /// Nombre de la familia tipográfica, igual al de los archivos incluidos.
    pub fn familia(self) -> &'static str {
        match self {
            Self::Figtree => "Figtree",
            Self::Geist => "Geist",
            Self::Outfit => "Outfit",
        }
    }

    pub fn de_familia(familia: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|l| l.familia() == familia)
    }
}

impl ToSql for Letra {
    fn to_sql(&self, destino: Assign) -> rusqlite::Result<()> {
        self.familia().to_sql(destino)
    }
}

impl FromSql for Letra {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        Self::de_familia(valor.as_str()?).ok_or(FromSqlError::InvalidType)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ajustes {
    pub letra: Letra,
    pub minutos_enfoque: u32,
    pub minutos_descanso: u32,
    /// Hora local desde la que siempre se puede cerrar el día.
    pub cerrar_desde: NaiveTime,
    pub minutos_instagram: u32,
    pub sitios_bloqueados: Vec<String>,
    /// Sitios que se abren al cerrar el día, con el cupo de Instagram.
    pub sitios_tras_cierre: Vec<String>,
}

/// Un cambio guardado que todavía no vale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pendiente {
    pub id: Id,
    pub cambio: Cambio,
    /// Primer día en que vale.
    pub desde: NaiveDate,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            letra: Letra::Figtree,
            minutos_enfoque: 25,
            minutos_descanso: 5,
            cerrar_desde: NaiveTime::from_hms_opt(21, 0, 0).expect("hora válida"),
            minutos_instagram: 20,
            sitios_bloqueados: vec![SITIO_FIJO.into(), "youtube.com".into()],
            sitios_tras_cierre: vec!["instagram.com".into()],
        }
    }
}

impl Ajustes {
    pub fn validar(&self) -> Resultado<()> {
        let error = |texto: String| Err(Error::AjusteInvalido(texto));
        if self.minutos_enfoque == 0 || self.minutos_descanso == 0 {
            return error("El enfoque y el descanso duran al menos 1 minuto.".into());
        }
        if self.minutos_instagram > MAXIMO_INSTAGRAM {
            return error(format!(
                "Instagram admite {MAXIMO_INSTAGRAM} minutos como máximo."
            ));
        }
        if !reglas::cubre(&self.sitios_bloqueados, SITIO_FIJO) {
            return error("TikTok queda siempre bloqueado.".into());
        }
        let sitios = self
            .sitios_bloqueados
            .iter()
            .chain(&self.sitios_tras_cierre);
        for sitio in sitios {
            if !es_dominio(sitio) {
                return error(format!("«{sitio}» no es un dominio, como ejemplo.com."));
            }
        }
        Ok(())
    }
}
