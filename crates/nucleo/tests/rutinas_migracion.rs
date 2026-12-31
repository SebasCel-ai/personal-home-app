//! Las rutinas de la versión 0.1.0 quedan igual. `datos/v0.1.0.sqlite` salió del
//! ejemplo `datos_de_prueba` de esa versión y no se vuelve a generar.

use std::{collections::BTreeMap, fs};

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{Almacen, rutinas::EstadoDia};
use rusqlite::{Connection, types::Value};

/// Todas las filas, con las columnas que tenían entonces.
fn filas(conexion: &Connection, tabla: &str, columnas: &str) -> Vec<Vec<Value>> {
    let consulta = format!("SELECT {columnas} FROM {tabla} ORDER BY id");
    let mut consulta = conexion.prepare(&consulta).unwrap();
    let ancho = consulta.column_count();
    consulta
        .query_map([], |f| (0..ancho).map(|i| f.get(i)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn las_rutinas_de_antes_quedan_igual() {
    let ruta = std::env::temp_dir().join(format!("moon-rutinas-{}.db", std::process::id()));
    fs::copy("tests/datos/v0.1.0.sqlite", &ruta).unwrap();
    let conexion = Connection::open(&ruta).unwrap();
    // Una cambió de días y otra está borrada.
    let lectura: String = conexion
        .query_row("SELECT id FROM habitos WHERE nombre = 'Lectura'", [], |f| {
            f.get(0)
        })
        .unwrap();
    conexion
        .execute_batch(&format!(
            "INSERT INTO habitos_dias VALUES ('cambio', '{lectura}', '2026-12-20', 21, '', 0);
             UPDATE habitos SET dias_semana = 21 WHERE id = '{lectura}';
             UPDATE habitos SET borrado = 1 WHERE nombre = 'Tender la cama';"
        ))
        .unwrap();
    let tablas = [
        ("habitos", "*"),
        ("habitos_cumplidos", "*"),
        (
            "habitos_dias",
            "id, habito_id, desde, dias_semana, actualizado_en, borrado",
        ),
    ];
    let guardado = |conexion: &Connection| tablas.map(|(t, c)| filas(conexion, t, c));
    let antes = guardado(&conexion);
    assert!(antes.iter().all(|filas| filas.len() > 3));

    // Cómo se leían en 0.1.0.
    let mut reglas: BTreeMap<String, BTreeMap<NaiveDate, u8>> = BTreeMap::new();
    let mut consulta = conexion
        .prepare("SELECT habito_id, desde, dias_semana FROM habitos_dias")
        .unwrap();
    let leidas = consulta.query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)));
    for fila in leidas.unwrap() {
        let (id, desde, dias) = fila.unwrap();
        reglas.entry(id).or_default().insert(desde, dias);
    }
    drop(consulta);
    drop(conexion);

    for _ in 0..2 {
        let almacen = Almacen::abrir(&ruta).unwrap();
        let rutinas = almacen.rutinas().unwrap();
        let nombres: Vec<_> = rutinas.iter().map(|r| r.nombre.as_str()).collect();
        assert_eq!(nombres, ["Inglés", "Medicamento", "Lectura"]);
        let hoy: NaiveDate = "2026-12-28".parse().unwrap();
        for rutina in &rutinas {
            let suyas = &reglas[&rutina.id.to_string()];
            for dia in (hoy - Days::new(60)).iter_days().take(120) {
                let regla = suyas.range(..=dia).next_back();
                let bit = 1 << dia.weekday().num_days_from_monday();
                let toca = regla.is_some_and(|(_, dias)| dias & bit != 0);
                let espera = if dia > hoy {
                    EstadoDia::Futuro
                } else if rutina.hechas.contains(&dia) {
                    EstadoDia::Hecha
                } else if !toca {
                    EstadoDia::NoToca
                } else if dia == hoy {
                    EstadoDia::Pendiente
                } else {
                    EstadoDia::SinHacer
                };
                assert_eq!(rutina.toca(dia), toca, "{} {dia}", rutina.nombre);
                assert_eq!(rutina.estado(dia, hoy), espera, "{} {dia}", rutina.nombre);
            }
        }
        almacen.cerrar().unwrap();
        assert_eq!(guardado(&Connection::open(&ruta).unwrap()), antes);
    }
    fs::remove_file(&ruta).unwrap();
}
