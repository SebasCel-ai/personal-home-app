mod comun;

use comun::*;
use nucleo::{Ajustes, Columna::*, Error};

#[test]
fn se_puede_cerrar_al_cumplir_todo_el_compromiso() {
    let mut a = almacen();
    let ahora = manana();
    let uno = crear(&mut a, "uno", Hoy, &ahora);
    let dos = crear(&mut a, "dos", Hoy, &ahora);

    a.mover_tarea(uno, Hecho, None, &ahora).unwrap();
    assert!(!a.puede_cerrar(&ahora).unwrap());
    a.mover_tarea(dos, Hecho, None, &ahora).unwrap();
    assert!(a.puede_cerrar(&ahora).unwrap());
}

#[test]
fn se_puede_cerrar_desde_la_hora_configurada() {
    let mut a = almacen();
    crear(&mut a, "pendiente", Hoy, &manana());
    assert!(
        !a.puede_cerrar(&momento("2026-03-10T20:59:59-05:00"))
            .unwrap()
    );
    assert!(a.puede_cerrar(&noche()).unwrap());

    let ajustes = Ajustes {
        cerrar_desde: "22:30:00".parse().unwrap(),
        ..Ajustes::default()
    };
    a.guardar_ajustes(&ajustes, &manana()).unwrap();
    assert!(!a.puede_cerrar(&noche()).unwrap());
}

#[test]
fn sin_compromiso_hay_que_esperar_a_la_hora() {
    let mut a = almacen();
    assert!(!a.puede_cerrar(&manana()).unwrap());
    // Terminar algo que nunca se eligió para hoy tampoco abre el cierre.
    crear(&mut a, "suelta", Hecho, &manana());
    assert!(!a.puede_cerrar(&manana()).unwrap());
    assert!(a.puede_cerrar(&noche()).unwrap());
}

#[test]
fn quitar_borrar_o_mover_no_adelanta_el_cierre() {
    let mut a = almacen();
    let ahora = manana();
    let hecha = crear(&mut a, "hecha", Hoy, &ahora);
    let movida = crear(&mut a, "movida", Hoy, &ahora);
    a.mover_tarea(hecha, Hecho, None, &ahora).unwrap();

    a.mover_tarea(movida, Bandeja, None, &ahora).unwrap();
    assert!(!a.puede_cerrar(&ahora).unwrap());
    a.borrar_tarea(movida, &ahora).unwrap();
    assert!(!a.puede_cerrar(&ahora).unwrap());
    assert_eq!(a.registro_de_hoy(&ahora).unwrap().compromiso.len(), 2);
}

#[test]
fn borrar_lo_ya_cumplido_no_atrasa_el_cierre() {
    let mut a = almacen();
    let ahora = manana();
    let id = crear(&mut a, "hecha", Hoy, &ahora);
    a.mover_tarea(id, Hecho, None, &ahora).unwrap();
    a.borrar_tarea(id, &ahora).unwrap();
    assert!(a.puede_cerrar(&ahora).unwrap());
}

#[test]
fn lo_que_quedo_de_ayer_es_compromiso_aunque_lo_primero_sea_quitarlo() {
    let mut a = almacen();
    let ayer = crear(&mut a, "de ayer", Hoy, &manana());
    let hoy = momento("2026-03-11T08:00:00-05:00");

    a.mover_tarea(ayer, Bandeja, None, &hoy).unwrap();
    let otra = crear(&mut a, "otra", Hoy, &hoy);
    a.mover_tarea(otra, Hecho, None, &hoy).unwrap();

    assert_eq!(a.registro_de_hoy(&hoy).unwrap().compromiso, [ayer, otra]);
    assert!(!a.puede_cerrar(&hoy).unwrap());
}

#[test]
fn se_cierra_una_sola_vez_por_dia() {
    let mut a = almacen();
    assert!(matches!(
        a.cerrar_dia(&manana()),
        Err(Error::AunNoSePuedeCerrar)
    ));
    assert!(!a.registro_de_hoy(&manana()).unwrap().cerrado());

    a.cerrar_dia(&noche()).unwrap();
    assert!(a.registro_de_hoy(&noche()).unwrap().cerrado());
    assert!(!a.puede_cerrar(&noche()).unwrap());
    assert!(matches!(a.cerrar_dia(&noche()), Err(Error::DiaYaCerrado)));

    let siguiente_noche = momento("2026-03-11T21:00:00-05:00");
    a.cerrar_dia(&siguiente_noche).unwrap();
}

#[test]
fn hoy_es_el_dia_local_y_no_el_utc() {
    let mut a = almacen();
    // Las 20:00 del 10 en Bogotá ya son el 11 en UTC.
    let tarde = momento("2026-03-10T20:00:00-05:00");
    assert_eq!(tarde.utc.date_naive().to_string(), "2026-03-11");
    assert_eq!(a.registro_de_hoy(&tarde).unwrap().dia, manana().dia);

    a.sumar_instagram(60, &manana()).unwrap();
    a.sumar_instagram(30, &tarde).unwrap();
    assert_eq!(a.registro_de_hoy(&tarde).unwrap().segundos_instagram, 90);
}

#[test]
fn cambiar_el_dia_deja_una_o_ninguna_y_no_adelanta_el_cierre() {
    let mut a = almacen();
    let ahora = manana();
    let curso = crear(&mut a, "curso", Curso, &ahora);
    crear(&mut a, "dos", Hoy, &ahora);
    let tres = crear(&mut a, "tres", Hoy, &ahora);

    a.cambiar_dia(Some(tres), &ahora).unwrap();
    assert_eq!(titulos(&a, Hoy), ["tres"]);
    assert!(titulos(&a, Curso).is_empty());
    assert_eq!(titulos(&a, Bandeja).len(), 2);
    assert_eq!(ver(&a, curso).veces_pospuesta, 1);

    a.mover_tarea(tres, Hecho, None, &ahora).unwrap();
    assert!(!a.puede_cerrar(&ahora).unwrap());

    // Con el día lleno se puede elegir una de la Bandeja: las demás salen.
    let nueva = crear(&mut a, "nueva", Bandeja, &ahora);
    for titulo in ["x", "y", "z"] {
        crear(&mut a, titulo, Hoy, &ahora);
    }
    a.cambiar_dia(Some(nueva), &ahora).unwrap();
    assert_eq!(titulos(&a, Hoy), ["nueva"]);

    a.cambiar_dia(None, &ahora).unwrap();
    assert!(titulos(&a, Hoy).is_empty());
    assert!(!a.puede_cerrar(&ahora).unwrap());
}

#[test]
fn cambiar_el_dia_conserva_en_curso_la_elegida() {
    let mut a = almacen();
    let curso = crear(&mut a, "curso", Curso, &manana());
    crear(&mut a, "otra", Hoy, &manana());
    a.cambiar_dia(Some(curso), &manana()).unwrap();
    assert_eq!(titulos(&a, Curso), ["curso"]);
    assert!(titulos(&a, Hoy).is_empty());
}
