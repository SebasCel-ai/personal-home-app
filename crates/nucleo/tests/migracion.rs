//! Una base creada por la primera versión publicada en main se abre sin perder
//! datos. `datos/ed46c48.sqlite` salió del ejemplo `datos_de_prueba` de ese
//! commit y no se vuelve a generar.

use std::{collections::BTreeMap, fs, path::Path};

use nucleo::{Almacen, Detalles, Estado, Momento};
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
    let ruta = std::env::temp_dir().join(format!("moon-migra-{}.db", std::process::id()));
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
    let rutinas = a.rutinas().unwrap();
    let nombres: Vec<_> = rutinas.iter().map(|r| r.nombre.as_str()).collect();
    assert_eq!(nombres, ["Tomar agua al despertar", "Caminar 20 minutos"]);
    assert_eq!(a.buscar_notas("PARED").unwrap().len(), 1);
    let elementos = a.elementos().unwrap();
    let tareas = elementos.iter().filter(|e| !e.es_nota).count();
    assert_eq!(
        (tareas, elementos.len()),
        (
            antes["tareas"].1.len(),
            antes["tareas"].1.len() + antes["notas"].1.len()
        )
    );
    let curso = a.en_proceso(&ahora).unwrap();
    assert_eq!(curso.len(), 1);
    let curso = a.elemento(curso[0].id).unwrap();
    assert_eq!(curso.titulo, "Escribir el informe de lectura");
    a.empezar_pomodoro(25, &[curso.id], &ahora).unwrap();
    a.crear_tarea("Nueva", Detalles::default(), &ahora).unwrap();
    drop(a);
    for resto in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}

/// Una base justo antes de Moon, con lo que esa versión podía guardar.
#[test]
fn tareas_notas_carpetas_y_bloqueos_pasan_a_lo_nuevo() {
    let ruta = std::env::temp_dir().join(format!("moon-anterior-{}.db", std::process::id()));
    let _ = fs::remove_file(&ruta);
    let conexion = Connection::open(&ruta).unwrap();
    conexion
        .execute_batch("CREATE TABLE migraciones (nombre TEXT PRIMARY KEY NOT NULL, aplicada_en TEXT NOT NULL)")
        .unwrap();
    for nombre in [
        "tareas/0001_inicial",
        "tareas/0010_enfoque",
        "dia/0001_inicial",
        "habitos/0001_inicial",
        "habitos/0030_orden_archivo_y_dias",
        "notas/0001_inicial",
        "notas/0020_editor",
        "ajustes/0001_inicial",
        "ajustes/0030_pendientes",
        "sitios/0001_inicial",
    ] {
        let archivo = format!("src/anteriores/{}.sql", nombre.replace('/', "_"));
        conexion
            .execute_batch(&fs::read_to_string(archivo).unwrap())
            .unwrap();
        conexion
            .execute("INSERT INTO migraciones VALUES (?1, '')", [nombre])
            .unwrap();
    }
    let id = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
    let cuando = "2026-03-10 17:00:00+00:00";
    let nota = |n, titulo: &str, carpeta: &str, cuerpo: &str| {
        conexion
            .execute(
                "INSERT INTO notas (id, titulo, carpeta, cuerpo, creada_en, actualizado_en)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                [&id(n), titulo, carpeta, cuerpo, cuando],
            )
            .unwrap();
    };
    nota(
        1,
        "Sala",
        "Casa/Ideas",
        "Pared clara.\n- [x] Medir\n- [ ] Pintar",
    );
    nota(2, "Lista", "Casa", "- [ ] Pan");
    let tarea = |n, titulo: &str, columna: &str, nota: Option<String>, paso: Option<&str>| {
        conexion
            .execute(
                "INSERT INTO tareas (id, titulo, columna, orden, nota_id, primer_paso, creada_en,
                    actualizado_en) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
                rusqlite::params![id(n), titulo, columna, n, nota, paso, cuando],
            )
            .unwrap();
    };
    tarea(
        10,
        "Arreglar la sala",
        "hoy",
        Some(id(1)),
        Some("Buscar el metro"),
    );
    tarea(11, "Pan", "bandeja", Some(id(2)), None);
    tarea(12, "Agua", "hecho", None, None);
    conexion
        .execute(
            "INSERT INTO notas_casillas (id, nota_id, tarea_id, orden, titulo, hecha, actualizado_en)
             VALUES (?1, ?2, ?3, 0, 'Pan', 0, ?4)",
            [&id(20), &id(2), &id(11), cuando],
        )
        .unwrap();
    conexion
        .execute(
            "INSERT INTO ajustes VALUES (?1, 'Geist', 27, 5, '21:00:00', 13,
                'tiktok.com\nx.com', 'instagram.com\nreddit.com', ?2, 0)",
            [&id(30), cuando],
        )
        .unwrap();
    conexion
        .execute(
            "INSERT INTO pomodoros (id, fase, tarea_id, minutos, segundos_previos, terminado_en,
                actualizado_en) VALUES (?1, 'enfoque', ?2, 25, 1500, ?3, ?3)",
            [&id(40), &id(10), cuando],
        )
        .unwrap();
    drop(conexion);

    let a = Almacen::abrir(&ruta).unwrap();
    let elementos = a.elementos().unwrap();
    let de = |titulo: &str| elementos.iter().find(|e| e.titulo == titulo).unwrap();
    let sala = de("Arreglar la sala");
    assert_eq!(
        sala.texto,
        "Buscar el metro\n\n# Sala\n\nPared clara.\n- [x] Medir\n- [ ] Pintar"
    );
    assert!(sala.en_notas && !sala.es_nota && sala.fecha.fin().is_some());
    assert_eq!(de("Medir").padre, Some(sala.id));
    assert_eq!(de("Medir").estado, Estado::Hecha);
    assert_eq!(de("Pintar").subtitulo, "Sala");
    assert!(elementos.iter().all(|e| e.titulo != "Sala"));
    // Esa nota tenía casillas con tarea: cada una queda por su lado.
    assert!(de("Lista").es_nota && de("Pan").padre.is_none());
    assert_eq!(de("Agua").hecha_dia.unwrap().to_string(), "2026-03-10");

    let carpetas = a.carpetas().unwrap();
    let carpeta = |id| carpetas.iter().find(|c| Some(c.id) == id).unwrap();
    let ideas = carpeta(sala.carpeta);
    assert_eq!(
        (ideas.nombre.as_str(), carpeta(ideas.padre).nombre.as_str()),
        ("Ideas", "Casa")
    );

    let bloqueo = a.bloqueo(Momento::ahora().dia).unwrap();
    let sitios: Vec<_> = bloqueo.sitios.iter().map(|s| s.dominio.as_str()).collect();
    assert_eq!(sitios, ["x.com", "reddit.com"]);
    assert_eq!(
        (bloqueo.instagram.minutos, bloqueo.instagram.abre),
        (10, 19)
    );
    assert_eq!(a.ajustes().unwrap().trabajo, 25);
    let dia = "2026-03-10".parse().unwrap();
    assert_eq!(a.pomodoros_por_dia(dia, dia).unwrap()[&dia], 1);
    drop(a);
    for resto in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}
