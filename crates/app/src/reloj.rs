//! La hora de la app. Al desarrollar se puede fingir otra, para comparar con
//! las capturas del diseño: `MOON_AHORA=2026-12-28T10:37`.

use nucleo::Momento;

#[cfg(not(debug_assertions))]
pub fn ahora() -> Momento {
    Momento::ahora()
}

#[cfg(debug_assertions)]
pub fn ahora() -> Momento {
    use chrono::{Local, NaiveDateTime, TimeDelta};
    use std::sync::LazyLock;

    /// Cuánto se corre el reloj. El tiempo sigue pasando.
    static CORRE: LazyLock<TimeDelta> = LazyLock::new(|| {
        std::env::var("MOON_AHORA")
            .ok()
            .and_then(|texto| NaiveDateTime::parse_from_str(&texto, "%Y-%m-%dT%H:%M").ok())
            .map_or(TimeDelta::zero(), |fingida| {
                fingida - Local::now().naive_local()
            })
    });
    let corre = *CORRE;
    Momento::desde(Local::now() + corre)
}
