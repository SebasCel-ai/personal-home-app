//! Una base creada por la primera versión publicada en main se abre sin perder
//! datos. `datos/ed46c48.sqlite` salió del ejemplo `datos_de_prueba` de ese
//! commit y no se vuelve a generar.

use std::{collections::BTreeMap, fs, path::Path};

use nucleo::{Almacen, Columna, DetallesTarea, Momento};
use rusqlite::{Connection, types::Value};

/// Por tabla, sus columnas y sus filas.
type Contenido = BTreeMap<String, (Vec<String>, Vec<Vec<Value>>)>;

fn tablas(conexion: &Connection) -> Vec<String> {
    conexion
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .unwrap()
        .query_map([], |f| f.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn columnas(conexion: &Connection, tabla: &str) -> Vec<String> {
    conexion
        .prepare("SELECT name FROM pragma_table_info(?1)")
        .unwrap()
        .query_map([tabla], |f| f.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn filas(conexion: &Connection, tabla: &str, columnas: &[String]) -> Vec<Vec<Value>> {
    let consulta = format!("SELECT {} FROM {tabla} ORDER BY 1", columnas.join(", "));
    conexion
        .prepare(&consulta)
        .unwrap()
        .query_map([], |f| (0..columnas.len()).map(|i| f.get(i)).collect())
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn contenido(ruta: &Path) -> Contenido {
    let conexion = Connection::open(ruta).unwrap();
    tablas(&conexion)
        .into_iter()
        .map(|tabla| {
            let columnas = columnas(&conexion, &tabla);
            let filas = filas(&conexion, &tabla, &columnas);
            (tabla, (columnas, filas))
        })
        .collect()
}

#[test]
fn una_base_de_la_primera_version_se_abre_sin_perder_nada() {
    let ruta = std::env::temp_dir().join(format!("quiet-home-migra-{}.db", std::process::id()));
    let _ = fs::remove_file(&ruta);
    fs::copy("tests/datos/ed46c48.sqlite", &ruta).unwrap();
    let antes = contenido(&ruta);
    assert_eq!(antes["tareas"].1.len(), 5);

    // Dos veces: la segunda ya no migra.
    for _ in 0..2 {
        drop(Almacen::abrir(&ruta).unwrap());
        let conexion = Connection::open(&ruta).unwrap();
        for (tabla, (columnas, viejas)) in &antes {
            let ahora = filas(&conexion, tabla, columnas);
            if tabla == "migraciones" {
                assert!(viejas.iter().all(|fila| ahora.contains(fila)));
            } else {
                assert_eq!(&ahora, viejas, "cambió {tabla}");
            }
        }
    }

    // Y sirve para trabajar.
    let mut a = Almacen::abrir(&ruta).unwrap();
    let ahora = Momento::ahora();
    let habitos = a.habitos().unwrap();
    let nombres: Vec<_> = habitos.iter().map(|h| h.nombre.as_str()).collect();
    assert_eq!(nombres, ["Tomar agua al despertar", "Caminar 20 minutos"]);
    assert_eq!(a.buscar_notas("PARED").unwrap().len(), 1);
    let curso = a.tareas().unwrap();
    let curso = curso.iter().find(|t| t.columna == Columna::Curso).unwrap();
    assert_eq!(curso.titulo, "Escribir el informe de lectura");
    a.empezar_enfoque(&ahora).unwrap();
    a.crear_tarea(DetallesTarea::con_titulo("Nueva"), &ahora)
        .unwrap();
    drop(a);
    for resto in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}
