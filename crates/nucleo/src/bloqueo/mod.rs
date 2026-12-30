//! Qué sitios están bloqueados y cuándo abre Instagram.
//!
//! Endurecer un bloqueo vale al instante. Quitar un sitio vale desde mañana, y
//! aflojar Instagram se puede una vez cada dos semanas.

mod datos;
mod migrar;
pub mod reglas;

use std::ops::RangeInclusive;

use chrono::{NaiveDate, NaiveTime};

use crate::almacen::Migracion;

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion {
    nombre: "bloqueo/0001_inicial",
    sql: include_str!("0001_inicial.sql"),
    paso: Some(migrar::desde_ajustes),
}];

/// Siempre bloqueados: nombre y dominio.
pub const FIJOS: [(&str, &str); 2] = [("TikTok", "tiktok.com"), ("YouTube", "youtube.com")];
pub const INSTAGRAM: &str = "instagram.com";
/// Otras direcciones del mismo sitio, que no son subdominios suyos.
pub const CORTAS: [(&str, &str); 2] = [("youtu.be", "youtube.com"), ("instagr.am", INSTAGRAM)];
pub const MINUTOS_INSTAGRAM: RangeInclusive<u32> = 5..=30;
/// La hora en punto en que abre.
pub const ABRE_INSTAGRAM: RangeInclusive<u32> = 12..=23;
/// Cada cuánto se puede aflojar Instagram.
pub const DIAS_PARA_AFLOJAR: u64 = 14;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitio {
    pub dominio: String,
    /// El primer día en que ya no estará bloqueado, si se está quitando.
    pub se_quita: Option<NaiveDate>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instagram {
    /// Minutos al día.
    pub minutos: u32,
    /// Hora en punto en que abre.
    pub abre: u32,
    /// Hasta ese día solo se puede endurecer.
    pub aflojar_desde: Option<NaiveDate>,
}

impl Default for Instagram {
    fn default() -> Self {
        Self {
            minutos: 20,
            abre: 19,
            aflojar_desde: None,
        }
    }
}

impl Instagram {
    pub fn se_puede_aflojar(&self, hoy: NaiveDate) -> bool {
        self.aflojar_desde.is_none_or(|desde| hoy >= desde)
    }

    pub fn abierto(&self, hora: NaiveTime) -> bool {
        use chrono::Timelike;
        hora.hour() >= self.abre
    }
}

/// Lo que vale un día.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Bloqueo {
    /// Sin los fijos, en el orden en que se agregaron.
    pub sitios: Vec<Sitio>,
    pub instagram: Instagram,
}

impl Bloqueo {
    /// Si el dominio, o uno que lo contiene, está bloqueado todo el día.
    pub fn bloquea(&self, dominio: &str) -> bool {
        let dominio = reglas::sin_acortar(dominio);
        FIJOS
            .iter()
            .map(|(_, fijo)| *fijo)
            .chain(self.sitios.iter().map(|sitio| sitio.dominio.as_str()))
            .any(|sitio| reglas::cubre(sitio, dominio))
    }
}
