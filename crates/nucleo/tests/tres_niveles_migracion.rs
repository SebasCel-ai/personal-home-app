//! Las tareas de la versión 0.1.0 pasan a tres niveles sin perder nada.
//! `datos/v0.1.0-tareas.sqlite` la llenó esa versión y no se vuelve a generar:
//! tiene casillas dentro de otras y subtareas con texto y casillas propias.

mod comun;

use std::{collections::HashMap, fs};

use nucleo::{Almacen, Elemento, Friccion, Id, Momento, elementos::reglas};
use rusqlite::{Connection, types::Value};

use comun::{cuadra, texto};

/// Todo lo que había en una tabla, con las columnas de entonces.
fn filas(conexion: &Connection, tabla: &str) -> (Vec<String>, HashMap<String, Vec<Value>>) {
    let mut consulta = conexion.prepare(&format!("SELECT * FROM {tabla}")).unwrap();
    let nombres: Vec<String> = consulta.column_names().map(Into::into).collect();
    let ancho = nombres.len();
    let id = nombres.iter().position(|n| n == "id").unwrap();
    let leidas = consulta.query_map([], |f| {
        let fila: Vec<Value> = (0..ancho).map(|i| f.get(i)).collect::<Result<_, _>>()?;
        Ok((f.get(id)?, fila))
    });
    (nombres, leidas.unwrap().collect::<Result<_, _>>().unwrap())
}

#[test]
fn las_tareas_de_antes_quedan_en_su_nivel_y_no_se_pierde_ninguna() {
    let ruta = std::env::temp_dir().join(format!("moon-niveles-{}.db", std::process::id()));
    fs::copy("tests/datos/v0.1.0-tareas.sqlite", &ruta).unwrap();
    let conexion = Connection::open(&ruta).unwrap();
    let (columnas, antes) = filas(&conexion, "elementos");
    drop(conexion);
    assert!(antes.len() > 40);

    let mut a = Almacen::abrir(&ruta).unwrap();
    let conexion = Connection::open(&ruta).unwrap();
    let (nuevas, ahora) = filas(&conexion, "elementos");
    // Solo cambia de quién es cada una, y el subtítulo de las que bajan.
    let cambian = ["padre", "subtitulo", "actualizado_en"];
    for (id, fila) in &antes {
        for (n, columna) in columnas.iter().enumerate() {
            let suya = nuevas.iter().position(|c| c == columna).unwrap();
            if !cambian.contains(&columna.as_str()) {
                assert_eq!(ahora[id][suya], fila[n], "cambió {columna} de {id}");
            }
        }
    }
    drop(conexion);

    let elementos = a.elementos().unwrap();
    let de = |titulo: &str| -> &Elemento {
        let suyo = elementos.iter().find(|e| e.titulo == titulo);
        suyo.unwrap_or_else(|| panic!("no está «{titulo}»"))
    };
    let familia = reglas::Familia::de(&elementos);
    let viaje = de("Viaje");
    let arbol: Vec<_> = reglas::arbol(&elementos, viaje.id)
        .into_iter()
        .map(|(nivel, e)| (nivel, e.titulo.as_str()))
        .collect();
    // Cable colgaba de Cargador: en el tercer nivel es su hermana.
    let esperado = [
        (0, "Maleta"),
        (1, "Ropa"),
        (1, "Cargador"),
        (1, "Cable"),
        (0, "Tiquetes"),
        (0, "Museo"),
    ];
    assert_eq!(arbol, esperado);
    assert_eq!(de("Cargador").friccion, Some(Friccion::Dificil));
    assert_eq!(de("Museo").subtitulo, "Allá");
    let raices: Vec<Id> = elementos
        .iter()
        .filter(|e| e.padre.is_none() && !e.es_nota)
        .map(|e| e.id)
        .collect();
    for id in raices {
        cuadra(&a, id);
    }
    // Las casillas que una subtarea ya tenía en su texto ahora son suyas.
    let repasar = de("Repasar ejercicios");
    assert_eq!(familia.nivel(repasar), 1);
    let suyas = reglas::subtareas(&elementos, repasar.id).len();
    let casillas = nucleo::elementos::casillas::casillas(&texto(&a, repasar.id));
    assert!(suyas > 0 && suyas == casillas.len());

    // Y ahora se puede lo que antes no.
    let (parches, version) = (de("Parches").id, de("Moon v0.1.0").id);
    a.meter(parches, version, &Momento::ahora()).unwrap();
    cuadra(&a, version);
    let elementos = a.elementos().unwrap();
    assert_eq!(reglas::arbol(&elementos, version).len(), 4);
    a.cerrar().unwrap();

    // La segunda vez ya no cambia nada.
    let a = Almacen::abrir(&ruta).unwrap();
    assert_eq!(a.elementos().unwrap(), elementos);
    a.cerrar().unwrap();
    for resto in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}
