//! El esquema de las versiones anteriores a Moon. No se edita: hay bases con él.
//!
//! De sus tablas siguen en uso `habitos*`, `pomodoros`, `registros_dia`,
//! `registros_sitio` y `ajustes_ultimo_dia`. Las demás solo se leen al migrar:
//! `elementos`, `ajustes` y `bloqueo` se llevaron su contenido.

use crate::almacen::Migracion;

macro_rules! anterior {
    ($area:literal, $nombre:literal) => {
        Migracion::sql(
            concat!($area, "/", $nombre),
            include_str!(concat!($area, "_", $nombre, ".sql")),
        )
    };
}

pub(crate) const MIGRACIONES: &[Migracion] = &[
    anterior!("tareas", "0001_inicial"),
    anterior!("tareas", "0010_enfoque"),
    anterior!("dia", "0001_inicial"),
    anterior!("habitos", "0001_inicial"),
    anterior!("habitos", "0030_orden_archivo_y_dias"),
    anterior!("notas", "0001_inicial"),
    anterior!("notas", "0020_editor"),
    anterior!("ajustes", "0001_inicial"),
    anterior!("ajustes", "0030_pendientes"),
    anterior!("sitios", "0001_inicial"),
];
