#![allow(dead_code)]

use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
use nucleo::{
    Almacen, Detalles, Elemento, Estado, Id, Momento,
    elementos::{casillas::casillas, reglas},
};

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

/// Cada casilla con texto tiene su subtarea, igual y en el mismo orden, también
/// en el texto de las subtareas. Ninguna queda suelta ni pasa del tercer nivel.
pub fn cuadra(a: &Almacen, madre: Id) {
    let elementos = a.elementos().unwrap();
    let familia = reglas::Familia::de(&elementos);
    let mut hojas = vec![madre];
    hojas.extend(reglas::arbol(&elementos, madre).iter().map(|(_, e)| e.id));
    for (_, e) in reglas::arbol(&elementos, madre) {
        assert!(familia.nivel(e) < 3, "un cuarto nivel: {}", e.titulo);
        assert!(e.hoja.is_some() || e.casilla.is_none());
    }
    for hoja in hojas {
        let escrito = texto(a, hoja);
        let mut suyas: Vec<_> = elementos.iter().filter(|e| e.hoja == Some(hoja)).collect();
        if familia.nivel(&a.elemento(hoja).unwrap()) == 2 {
            assert!(suyas.is_empty(), "un cuarto nivel:\n{escrito}");
            continue;
        }
        suyas.sort_by_key(|e| e.casilla);
        let cajas: Vec<_> = casillas(&escrito)
            .into_iter()
            .enumerate()
            .filter(|(_, c)| !c.titulo.is_empty())
            .map(|(i, c)| (Some(i), c.titulo, c.hecha))
            .collect();
        let dichas: Vec<_> = suyas
            .iter()
            .map(|e| (e.casilla, e.titulo.clone(), e.estado == Estado::Hecha))
            .collect();
        assert_eq!(dichas, cajas, "no cuadra:\n{escrito}");
        for e in suyas {
            let madre = familia.madre(e).expect("quedó sin su tarea");
            assert!(madre.id == hoja || madre.hoja == Some(hoja));
            assert!(e.subtitulo.is_empty() || madre.id == hoja);
        }
    }
}

pub fn texto(a: &Almacen, id: Id) -> String {
    a.elemento(id).unwrap().texto
}
