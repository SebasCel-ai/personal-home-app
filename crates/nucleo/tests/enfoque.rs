mod comun;

use comun::*;
use nucleo::{Ajustes, Almacen, Columna::*, Id, Momento, tareas::enfoque::Fase};

fn a_las(hora: &str) -> Momento {
    momento(&format!("2026-03-10T{hora}-05:00"))
}

fn enfocada(a: &mut Almacen) -> Id {
    let id = crear(a, "tarea", Curso, &a_las("09:00:00"));
    a.empezar_enfoque(&a_las("09:00:00")).unwrap();
    id
}

#[test]
fn se_apaga_un_punto_por_minuto_segun_el_reloj() {
    let mut a = almacen();
    enfocada(&mut a);
    let p = a.pomodoro().unwrap().unwrap();
    for (hora, quedan) in [
        ("09:00:00", 25),
        ("09:00:59", 25),
        ("09:01:00", 24),
        ("09:24:59", 1),
        ("09:25:00", 0),
        // El equipo estuvo suspendido, o el reloj se atrasó.
        ("15:00:00", 0),
        ("08:00:00", 25),
    ] {
        let ahora = a_las(hora);
        assert_eq!(p.minutos_restantes(ahora.utc), quedan, "{hora}");
        assert_eq!(p.cumplido(ahora.utc), quedan == 0, "{hora}");
    }
}

#[test]
fn terminar_antes_suma_lo_trabajado_sin_la_pausa() {
    let mut a = almacen();
    let id = enfocada(&mut a);
    a.pausar_o_seguir(&a_las("09:10:30")).unwrap();
    assert!(a.pomodoro().unwrap().unwrap().en_pausa());
    a.pausar_o_seguir(&a_las("10:00:00")).unwrap();
    a.terminar_pomodoro(&a_las("10:02:00")).unwrap();

    assert_eq!(ver(&a, id).minutos_enfoque, 12);
    assert_eq!(a.pomodoro().unwrap(), None);
    a.terminar_pomodoro(&a_las("10:30:00")).unwrap();
    assert_eq!(ver(&a, id).minutos_enfoque, 12);
}

#[test]
fn suspender_el_equipo_no_suma_de_mas() {
    let mut a = almacen();
    let id = enfocada(&mut a);
    a.terminar_pomodoro(&a_las("18:00:00")).unwrap();
    assert_eq!(ver(&a, id).minutos_enfoque, 25);
}

#[test]
fn el_enfoque_termina_y_suma_si_la_tarea_deja_de_estar_en_curso() {
    type Salida = fn(&mut Almacen, Id, &Momento);
    let salidas: [Salida; 4] = [
        |a, id, ahora| a.mover_tarea(id, Hecho, None, ahora).unwrap(),
        |a, _, ahora| {
            crear(a, "otra", Curso, ahora);
        },
        |a, _, ahora| a.cambiar_dia(None, ahora).unwrap(),
        |a, id, ahora| {
            a.borrar_tarea(id, ahora).unwrap();
            a.restaurar_tarea(id, ahora).unwrap();
        },
    ];
    for salida in salidas {
        let mut a = almacen();
        let id = enfocada(&mut a);
        salida(&mut a, id, &a_las("09:07:00"));
        assert_eq!(a.pomodoro().unwrap(), None);
        assert_eq!(ver(&a, id).minutos_enfoque, 7);
    }
}

#[test]
fn el_descanso_no_suma_ni_arranca_otro_enfoque() {
    let mut a = almacen();
    let id = enfocada(&mut a);
    a.empezar_descanso(&a_las("09:25:00")).unwrap();
    let descanso = a.pomodoro().unwrap().unwrap();
    assert_eq!((descanso.fase, descanso.minutos), (Fase::Descanso, 5));
    assert_eq!(ver(&a, id).minutos_enfoque, 25);

    a.terminar_pomodoro(&a_las("09:30:00")).unwrap();
    assert_eq!(a.pomodoro().unwrap(), None);
    assert_eq!(ver(&a, id).minutos_enfoque, 25);
    assert_eq!(ver(&a, id).columna, Curso);
}

#[test]
fn la_duracion_sale_de_ajustes_y_no_cambia_a_mitad() {
    let mut a = almacen();
    let ajustes = |minutos_enfoque| Ajustes {
        minutos_enfoque,
        ..Ajustes::default()
    };
    a.guardar_ajustes(&ajustes(40), &manana()).unwrap();
    enfocada(&mut a);
    a.guardar_ajustes(&ajustes(10), &manana()).unwrap();
    assert_eq!(a.pomodoro().unwrap().unwrap().minutos, 40);
}

#[test]
fn sin_tarea_en_curso_no_hay_enfoque() {
    let mut a = almacen();
    crear(&mut a, "tarea", Hoy, &manana());
    assert!(a.empezar_enfoque(&manana()).is_err());
    assert_eq!(a.pomodoro().unwrap(), None);
}
