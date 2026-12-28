#![allow(dead_code)]

use chrono::{DateTime, FixedOffset};
use nucleo::{Almacen, Columna, DetallesTarea, Id, Momento, Tarea};

/// Un momento con su zona, por ejemplo `2026-03-10T09:00:00-05:00`.
pub fn momento(texto: &str) -> Momento {
    Momento::desde(texto.parse::<DateTime<FixedOffset>>().unwrap())
}

pub fn manana() -> Momento {
    momento("2026-03-10T09:00:00-05:00")
}

pub fn noche() -> Momento {
    momento("2026-03-10T21:00:00-05:00")
}

pub fn almacen() -> Almacen {
    Almacen::en_memoria().unwrap()
}

pub fn crear(almacen: &mut Almacen, titulo: &str, columna: Columna, ahora: &Momento) -> Id {
    let id = almacen
        .crear_tarea(DetallesTarea::con_titulo(titulo), ahora)
        .unwrap()
        .id;
    if columna != Columna::Bandeja {
        almacen.mover_tarea(id, columna, None, ahora).unwrap();
    }
    id
}

pub fn ver(almacen: &Almacen, id: Id) -> Tarea {
    let tareas = almacen.tareas().unwrap();
    tareas.into_iter().find(|t| t.id == id).unwrap()
}

pub fn titulos(almacen: &Almacen, columna: Columna) -> Vec<String> {
    let tareas = almacen.tareas().unwrap();
    tareas
        .into_iter()
        .filter(|t| t.columna == columna)
        .map(|t| t.titulo)
        .collect()
}
