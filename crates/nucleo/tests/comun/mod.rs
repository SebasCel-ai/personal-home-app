#![allow(dead_code)]

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use nucleo::{Almacen, Detalles, Elemento, Id, Momento, elementos::reglas};

/// Lunes 28 de diciembre de 2026 a las 10:37, más esos días.
pub fn dia(mas: i64) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 28).unwrap() + chrono::TimeDelta::days(mas)
}

pub fn hora(horas: u32, minutos: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(horas, minutos, 0).unwrap()
}

pub fn momento(mas: i64, horas: u32, minutos: u32) -> Momento {
    Momento::desde(Utc.from_utc_datetime(&dia(mas).and_time(hora(horas, minutos))))
}

pub fn hoy() -> Momento {
    momento(0, 10, 37)
}

pub fn almacen() -> Almacen {
    Almacen::en_memoria().unwrap()
}

pub fn tarea(a: &mut Almacen, titulo: &str) -> Id {
    a.crear_tarea(titulo, Detalles::default(), &hoy())
        .unwrap()
        .0
}

pub fn con_texto(a: &mut Almacen, titulo: &str, texto: &str) -> Id {
    let id = tarea(a, titulo);
    a.guardar_texto(id, texto, &hoy()).unwrap();
    id
}

pub fn hijas(a: &Almacen, madre: Id) -> Vec<Elemento> {
    let elementos = a.elementos().unwrap();
    reglas::subtareas(&elementos, madre)
        .into_iter()
        .cloned()
        .collect()
}

pub fn texto(a: &Almacen, id: Id) -> String {
    a.elemento(id).unwrap().texto
}
