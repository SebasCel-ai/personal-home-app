mod comun;

use comun::*;
use nucleo::{Columna::*, DetallesTarea, Error, tareas::reglas::siguiente};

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
