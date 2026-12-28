use std::{fmt, str::FromStr};

use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use uuid::Uuid;

const ESPACIO: Uuid = Uuid::from_u128(0x5b0f_6f0e_4c39_4f0b_9d53_71a6_22c8_e410);

/// UUID guardado como texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(Uuid);

impl Id {
    pub fn nuevo() -> Self {
        Self(Uuid::new_v4())
    }

    /// Mismo id en cualquier equipo para la misma clave natural (un día, un
    /// hábito en un día), para que al sincronizar no aparezcan duplicados.
    pub(crate) fn de_clave(clave: &str) -> Self {
        Self(Uuid::new_v5(&ESPACIO, clave.as_bytes()))
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Id {
    type Err = uuid::Error;

    fn from_str(texto: &str) -> Result<Self, Self::Err> {
        texto.parse().map(Self)
    }
}

impl ToSql for Id {
    fn to_sql(&self, destino: Assign) -> rusqlite::Result<()> {
        self.to_string().to_sql(destino)
    }
}

impl FromSql for Id {
    fn column_result(valor: ValueRef<'_>) -> FromSqlResult<Self> {
        valor.as_str()?.parse().map_err(FromSqlError::other)
    }
}
