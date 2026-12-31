//! Lo que se unió antes de que unir no escribiera nada queda igual.
//! `datos/87b171e-unidas.sqlite` la llenó esa versión y no se vuelve a generar:
//! una nota que es tarea, con su línea `- [ ] Parches`, y dentro otra nota de
//! 1571 letras con nueve casillas.

mod comun;

use std::{collections::HashMap, fs};

use nucleo::{Almacen, elementos::reglas};
use rusqlite::{Connection, types::Value};

use comun::{cuadra, hoy, texto};

type Filas = HashMap<String, Vec<(String, Value)>>;

/// Todas las filas de las tareas, con las columnas de ahora.
fn filas(ruta: &std::path::Path) -> Filas {
    let conexion = Connection::open(ruta).unwrap();
    let mut consulta = conexion.prepare("SELECT * FROM elementos").unwrap();
    let nombres: Vec<String> = consulta.column_names().map(Into::into).collect();
    let leidas = consulta.query_map([], |f| {
        let valores = nombres.iter().enumerate();
        let fila: Vec<(String, Value)> = valores
            .map(|(i, nombre)| Ok((nombre.clone(), f.get(i)?)))
            .collect::<Result<_, rusqlite::Error>>()?;
        Ok((f.get("id")?, fila))
    });
    leidas.unwrap().collect::<Result<_, _>>().unwrap()
}

#[test]
fn lo_unido_antes_conserva_su_linea_y_sus_textos() {
    let ruta = std::env::temp_dir().join(format!("moon-unidas-{}.db", std::process::id()));
    fs::copy("tests/datos/87b171e-unidas.sqlite", &ruta).unwrap();
    let antes = filas(&ruta);
    Almacen::abrir(&ruta).unwrap().cerrar().unwrap();

    // Las mismas filas, letra por letra. Solo se suma la columna nueva.
    let ahora = filas(&ruta);
    assert_eq!(antes.len(), ahora.len());
    for (id, fila) in &ahora {
        let vieja: Vec<_> = fila.iter().filter(|(n, _)| n != "unida").cloned().collect();
        assert_eq!(vieja, antes[id]);
        assert!(fila.contains(&("unida".into(), Value::Integer(0))));
    }
    // Abrirla otra vez da lo mismo.
    let mut a = Almacen::abrir(&ruta).unwrap();
    assert_eq!(filas(&ruta), ahora);

    let elementos = a.elementos().unwrap();
    let de = |titulo: &str| elementos.iter().find(|e| e.titulo == titulo).unwrap();
    let (version, parches) = (de("v0.1.X Moon App").clone(), de("Parches").clone());
    assert!(version.texto.contains("\n- [ ] Parches"));
    assert_eq!(parches.texto.chars().count(), 1571);
    assert_eq!(parches.padre, Some(version.id));
    assert_eq!(reglas::subtareas(&elementos, parches.id).len(), 9);
    cuadra(&a, version.id);

    // Mientras la línea exista sigue a la tarea, y al revés.
    a.renombrar(parches.id, "Parches de enero", &hoy()).unwrap();
    assert!(texto(&a, version.id).contains("- [ ] Parches de enero"));
    a.renombrar(parches.id, "Parches", &hoy()).unwrap();
    assert_eq!(texto(&a, version.id), version.texto);

    // Si se borra la tarea de arriba, la nota queda aparte con todo lo suyo. De
    // la otra solo se van las casillas.
    let completa = a.elementos().unwrap();
    let cambio = a.borrar(version.id, &hoy()).unwrap();
    let quedan = a.elementos().unwrap();
    assert!(quedan.iter().all(|e| e.id != version.id));
    let sola = a.elemento(parches.id).unwrap();
    assert_eq!((sola.padre, sola.hoja), (None, None));
    assert_eq!(sola.texto, parches.texto);
    assert_eq!(sola.texto.chars().count(), 1571);
    let nueve = |elementos: &[nucleo::Elemento]| -> Vec<nucleo::Elemento> {
        let suyas = reglas::subtareas(elementos, parches.id);
        suyas.into_iter().cloned().collect()
    };
    assert_eq!(nueve(&quedan).len(), 9);
    assert_eq!(nueve(&quedan), nueve(&completa));
    assert!(reglas::notas(&quedan).any(|e| e.id == parches.id));
    for e in reglas::subtareas(&completa, version.id) {
        let sigue = quedan.iter().any(|otra| otra.id == e.id);
        assert_eq!(sigue, e.tiene_nota(), "{}", e.titulo);
    }
    cuadra(&a, parches.id);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), completa);

    // Si se borra su línea, la nota queda unida con todo lo suyo.
    let sin_linea = version.texto.replace("- [ ] Parches", "");
    a.escribir_texto(version.id, &sin_linea, &hoy()).unwrap();
    let elementos_sin = a.elementos().unwrap();
    assert_eq!(elementos_sin.len(), elementos.len());
    let queda = a.elemento(parches.id).unwrap();
    assert_eq!((queda.padre, queda.hoja), (Some(version.id), None));
    assert_eq!(queda.texto, parches.texto);
    assert_eq!(
        (queda.proyecto, queda.carpeta),
        (parches.proyecto, parches.carpeta)
    );
    assert_eq!(reglas::subtareas(&elementos_sin, parches.id).len(), 9);
    assert!(reglas::notas(&elementos_sin).any(|e| e.id == parches.id));
    assert_eq!(texto(&a, version.id), sin_linea);
    cuadra(&a, version.id);
    a.cerrar().unwrap();

    // Y sigue así al volver a abrir.
    let a = Almacen::abrir(&ruta).unwrap();
    assert_eq!(a.elementos().unwrap(), elementos_sin);
    a.cerrar().unwrap();
    for resto in ["", "-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}
