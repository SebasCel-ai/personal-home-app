use chrono::{DateTime, Local, NaiveDate, NaiveTime, TimeZone, Utc};

/// Un instante visto desde el reloj del equipo: el día y la hora son locales,
/// y `utc` es lo que se guarda como marca de tiempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Momento {
    pub utc: DateTime<Utc>,
    pub dia: NaiveDate,
    pub hora: NaiveTime,
}

impl Momento {
    pub fn ahora() -> Self {
        Self::desde(Local::now())
    }

    pub fn desde<Z: TimeZone>(instante: DateTime<Z>) -> Self {
        let local = instante.naive_local();
        Self {
            utc: instante.to_utc(),
            dia: local.date(),
            hora: local.time(),
        }
    }
}
