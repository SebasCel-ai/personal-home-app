mod comun;

use comun::*;
use nucleo::{
    Columna::*,
    DetallesTarea, Error,
    tareas::reglas::{propuesta, siguiente, terminada_hoy},
};

#[test]
fn hoy_y_en_curso_suman_tres_como_maximo() {
    let mut a = almacen();
    let ahora = manana();
    crear(&mut a, "uno", Curso, &ahora);
    let dos = crear(&mut a, "dos", Hoy, &ahora);
    crear(&mut a, "tres", Hoy, &ahora);
    let cuatro = crear(&mut a, "cuatro", Bandeja, &ahora);

    for destino in [Hoy, Curso] {
        let resultado = a.mover_tarea(cuatro, destino, None, &ahora);
        assert!(matches!(resultado, Err(Error::HoyLleno)));
    }
    assert_eq!(ver(&a, cuatro).columna, Bandeja);

    // Con el día lleno, las que ya están sí pueden cambiar entre sí.
    a.mover_tarea(dos, Curso, None, &ahora).unwrap();
    // Y terminar una deja sitio.
    a.mover_tarea(dos, Hecho, None, &ahora).unwrap();
    a.mover_tarea(cuatro, Hoy, None, &ahora).unwrap();
}

#[test]
fn la_anterior_en_curso_vuelve_al_inicio_de_hoy() {
    let mut a = almacen();
    let ahora = manana();
    crear(&mut a, "primera", Curso, &ahora);
    crear(&mut a, "otra", Hoy, &ahora);
    let nueva = crear(&mut a, "nueva", Hoy, &ahora);

    a.mover_tarea(nueva, Curso, None, &ahora).unwrap();

    assert_eq!(titulos(&a, Curso), ["nueva"]);
    assert_eq!(titulos(&a, Hoy), ["primera", "otra"]);
}

#[test]
fn solo_pasar_del_dia_a_bandeja_cuenta_como_pospuesta() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "tarea", Hoy, &ahora);

    a.mover_tarea(id, Bandeja, None, &ahora).unwrap();
    assert_eq!(ver(&a, id).veces_pospuesta, 1);

    a.mover_tarea(id, Bandeja, Some(0), &ahora).unwrap();
    assert_eq!(ver(&a, id).veces_pospuesta, 1);

    a.mover_tarea(id, Curso, None, &ahora).unwrap();
    a.mover_tarea(id, Bandeja, None, &ahora).unwrap();
    assert_eq!(ver(&a, id).veces_pospuesta, 2);

    a.mover_tarea(id, Hecho, None, &ahora).unwrap();
    a.mover_tarea(id, Bandeja, None, &ahora).unwrap();
    assert_eq!(ver(&a, id).veces_pospuesta, 2);
}

#[test]
fn siguiente_es_en_curso_luego_hoy_luego_la_ultima_pospuesta() {
    let mut a = almacen();
    let ahora = manana();
    let proxima = |a: &nucleo::Almacen| {
        let tareas = a.tareas().unwrap();
        siguiente(&tareas).map(|t| t.titulo.clone())
    };
    crear(&mut a, "nunca elegida", Bandeja, &ahora);
    assert_eq!(proxima(&a), None);

    let hoy = crear(&mut a, "hoy", Hoy, &ahora);
    let curso = crear(&mut a, "curso", Curso, &ahora);
    assert_eq!(proxima(&a).as_deref(), Some("curso"));

    a.mover_tarea(curso, Bandeja, None, &ahora).unwrap();
    assert_eq!(proxima(&a).as_deref(), Some("hoy"));

    let despues = momento("2026-03-10T10:00:00-05:00");
    a.mover_tarea(hoy, Bandeja, Some(0), &despues).unwrap();
    assert_eq!(proxima(&a).as_deref(), Some("hoy"));
}

#[test]
fn mover_a_una_posicion_reordena_la_columna() {
    let mut a = almacen();
    let ahora = manana();
    crear(&mut a, "a", Bandeja, &ahora);
    crear(&mut a, "b", Bandeja, &ahora);
    let c = crear(&mut a, "c", Bandeja, &ahora);

    a.mover_tarea(c, Bandeja, Some(1), &ahora).unwrap();
    assert_eq!(titulos(&a, Bandeja), ["a", "c", "b"]);
    a.mover_tarea(c, Bandeja, Some(99), &ahora).unwrap();
    assert_eq!(titulos(&a, Bandeja), ["a", "b", "c"]);
}

#[test]
fn terminada_se_anota_y_se_quita_al_volver() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "tarea", Hecho, &ahora);
    assert_eq!(ver(&a, id).terminada_en, Some(ahora.utc));

    a.mover_tarea(id, Hecho, Some(0), &noche()).unwrap();
    assert_eq!(ver(&a, id).terminada_en, Some(ahora.utc));

    a.mover_tarea(id, Hoy, None, &ahora).unwrap();
    assert_eq!(ver(&a, id).terminada_en, None);
}

#[test]
fn editar_conserva_columna_y_guarda_todos_los_detalles() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "tarea", Hoy, &ahora);
    let nota = a.crear_nota("nota", "", "", &ahora).unwrap();
    let detalles = DetallesTarea {
        titulo: "  dentista ".into(),
        fecha: Some(ahora.dia),
        hora: Some(ahora.hora),
        nota_id: Some(nota),
    };
    a.editar_tarea(id, detalles, &ahora).unwrap();
    a.sumar_enfoque(id, 25, &ahora).unwrap();

    let tarea = ver(&a, id);
    assert_eq!(tarea.titulo, "dentista");
    assert_eq!(tarea.columna, Hoy);
    assert_eq!(
        (tarea.fecha, tarea.hora),
        (Some(ahora.dia), Some(ahora.hora))
    );
    assert_eq!(tarea.nota_id, Some(nota));
    assert_eq!(tarea.minutos_enfoque, 25);

    let vacia = a.editar_tarea(id, DetallesTarea::con_titulo("  "), &ahora);
    assert!(matches!(vacia, Err(Error::TextoVacio)));
}

#[test]
fn borrar_quita_la_tarea_y_libera_el_cupo() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "uno", Hoy, &ahora);
    crear(&mut a, "dos", Hoy, &ahora);
    crear(&mut a, "tres", Hoy, &ahora);

    a.borrar_tarea(id, &ahora).unwrap();
    assert_eq!(titulos(&a, Hoy), ["dos", "tres"]);
    crear(&mut a, "cuatro", Hoy, &ahora);
    assert!(matches!(a.borrar_tarea(id, &ahora), Err(Error::NoExiste)));
}

#[test]
fn deshacer_un_borrado_la_devuelve_a_su_sitio_si_cabe() {
    let mut a = almacen();
    let ahora = manana();
    let uno = crear(&mut a, "uno", Hoy, &ahora);
    crear(&mut a, "dos", Hoy, &ahora);
    a.borrar_tarea(uno, &ahora).unwrap();
    a.restaurar_tarea(uno, &ahora).unwrap();
    assert_eq!(titulos(&a, Hoy), ["uno", "dos"]);
    assert!(matches!(
        a.restaurar_tarea(uno, &ahora),
        Err(Error::NoExiste)
    ));

    // Otra ocupó En curso: vuelve a Hoy.
    a.mover_tarea(uno, Curso, None, &ahora).unwrap();
    a.borrar_tarea(uno, &ahora).unwrap();
    crear(&mut a, "tres", Curso, &ahora);
    a.restaurar_tarea(uno, &ahora).unwrap();
    assert_eq!(ver(&a, uno).columna, Hoy);

    // Ya no cabe en el día: va a la Bandeja y no cuenta como pospuesta.
    a.borrar_tarea(uno, &ahora).unwrap();
    crear(&mut a, "cuatro", Hoy, &ahora);
    a.restaurar_tarea(uno, &ahora).unwrap();
    assert_eq!(ver(&a, uno).columna, Bandeja);
    assert_eq!(ver(&a, uno).veces_pospuesta, 0);
}

#[test]
fn propuesta_ofrece_la_bandeja_si_no_se_planeo_nada() {
    let mut a = almacen();
    let ahora = manana();
    let titulo = |a: &nucleo::Almacen| propuesta(&a.tareas().unwrap()).map(|t| t.titulo.clone());
    crear(&mut a, "hecha", Hecho, &ahora);
    assert_eq!(titulo(&a), None);
    crear(&mut a, "primera", Bandeja, &ahora);
    crear(&mut a, "segunda", Bandeja, &ahora);
    assert_eq!(titulo(&a).as_deref(), Some("primera"));
    crear(&mut a, "hoy", Hoy, &ahora);
    assert_eq!(titulo(&a).as_deref(), Some("hoy"));
}

#[test]
fn hecho_de_hoy_usa_el_dia_local() {
    let mut a = almacen();
    // En UTC ya es el 11.
    let id = crear(&mut a, "tarde", Hecho, &noche());
    let tarea = ver(&a, id);
    assert!(terminada_hoy(&tarea, &momento("2026-03-10T23:59:59-05:00")));
    assert!(!terminada_hoy(
        &tarea,
        &momento("2026-03-11T00:00:00-05:00")
    ));
}

#[test]
fn el_primer_paso_se_guarda_y_se_quita() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "informe", Hoy, &ahora);
    a.guardar_primer_paso(id, " abrir el archivo ", &ahora)
        .unwrap();
    a.mover_tarea(id, Curso, None, &ahora).unwrap();
    assert_eq!(ver(&a, id).primer_paso.as_deref(), Some("abrir el archivo"));
    a.guardar_primer_paso(id, "  ", &ahora).unwrap();
    assert_eq!(ver(&a, id).primer_paso, None);
}
