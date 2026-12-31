//! Cómo se escriben las fechas y las horas, y los puntos del diseño.

use chrono::{Datelike, NaiveDate, NaiveTime};
use nucleo::Fecha;

const DIAS: [&str; 7] = [
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
    "Domingo",
];

const MESES: [&str; 12] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
];

/// "14:00"
pub fn hora(hora: NaiveTime) -> String {
    hora.format("%H:%M").to_string()
}

/// "Lunes 28"
pub fn largo(dia: NaiveDate) -> String {
    let nombre = DIAS[dia.weekday().num_days_from_monday() as usize];
    format!("{nombre} {}", dia.day())
}

/// "L 28"
#[allow(dead_code, reason = "lo usan las pantallas")]
pub fn corto(dia: NaiveDate) -> String {
    let letras = ["L", "M", "X", "J", "V", "S", "D"];
    let letra = letras[dia.weekday().num_days_from_monday() as usize];
    format!("{letra} {}", dia.day())
}

/// "Hoy", "Ayer" o "L 28"
pub fn cerca(dia: NaiveDate, hoy: NaiveDate) -> String {
    match (dia - hoy).num_days() {
        0 => "Hoy".into(),
        -1 => "Ayer".into(),
        _ => corto(dia),
    }
}

/// "Hoy", "L 28", "Hoy a V 1" o nada.
pub fn dias(fecha: Fecha, hoy: NaiveDate) -> String {
    match fecha {
        Fecha::Sin => String::new(),
        Fecha::Entrega(dia) => cerca(dia, hoy),
        Fecha::Rango { inicio, fin } => format!("{} a {}", cerca(inicio, hoy), cerca(fin, hoy)),
    }
}

/// "Hoy" o "Martes 29"
pub fn nombre(dia: NaiveDate, hoy: NaiveDate) -> String {
    if dia == hoy { "Hoy".into() } else { largo(dia) }
}

/// "Enero"
pub fn mes(dia: NaiveDate) -> &'static str {
    MESES[dia.month0() as usize]
}

/// Para los avisos: "para hoy", "para el martes 29", "del L 28 al V 1".
#[allow(dead_code, reason = "lo usan las pantallas")]
pub fn dicho(fecha: Fecha, hoy: NaiveDate) -> String {
    match fecha {
        Fecha::Sin => "sin fecha".into(),
        Fecha::Entrega(dia) if dia == hoy => "para hoy".into(),
        Fecha::Entrega(dia) => format!("para el {}", largo(dia).to_lowercase()),
        Fecha::Rango { inicio, fin } => format!("del {} al {}", corto(inicio), corto(fin)),
    }
}

/// Lo que se dice de las subtareas que cambiaron con su tarea. Nada si ninguna.
pub fn tambien(hechas: usize, pendientes: usize) -> Option<String> {
    let dice = |n, una: &str, varias: &str| match n {
        1 => format!("También quedó {una} 1 subtarea"),
        n => format!("También quedaron {varias} {n} subtareas"),
    };
    match (hechas, pendientes) {
        (0, 0) => None,
        (n, 0) => Some(dice(n, "hecha", "hechas")),
        (0, n) => Some(dice(n, "pendiente", "pendientes")),
        (a, b) => Some(format!("También cambiaron {} subtareas", a + b)),
    }
}

/// Un trazo relleno con un punto en cada centro.
pub fn puntos(centros: impl IntoIterator<Item = (f32, f32)>, radio: f32) -> String {
    let doble = radio * 2.0;
    centros
        .into_iter()
        .map(|(x, y)| {
            let x = x - radio;
            format!("M{x} {y}a{radio} {radio} 0 1 0 {doble} 0a{radio} {radio} 0 1 0 -{doble} 0z")
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    #[test]
    fn las_fechas_se_dicen_como_en_el_diseno() {
        let hoy = dia("2026-12-28");
        assert_eq!(largo(hoy), "Lunes 28");
        assert_eq!(corto(dia("2026-12-30")), "X 30");
        assert_eq!(dicho(Fecha::Sin, hoy), "sin fecha");
        assert_eq!(dicho(Fecha::Entrega(hoy), hoy), "para hoy");
        let martes = Fecha::Entrega(dia("2026-12-29"));
        assert_eq!(dicho(martes, hoy), "para el martes 29");
        let rango = Fecha::rango(hoy, dia("2027-01-01"));
        assert_eq!(dicho(rango, hoy), "del L 28 al V 1");
        assert_eq!(dias(rango, hoy), "Hoy a V 1");
        assert_eq!(cerca(dia("2026-12-27"), hoy), "Ayer");
        assert_eq!(nombre(dia("2026-12-29"), hoy), "Martes 29");
        assert_eq!(mes(dia("2027-01-01")), "Enero");
    }
}
