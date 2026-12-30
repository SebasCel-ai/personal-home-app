mod comun;

use comun::*;
use nucleo::{DiasSemana, pomodoro::Fase};

#[test]
fn al_terminar_empieza_el_descanso_y_luego_queda_quieto() {
    let mut a = almacen();
    let uno = tarea(&mut a, "Caché");
    let rutina = a
        .crear_rutina("Inglés", DiasSemana::TODOS, None, &hoy())
        .unwrap()
        .0;
    a.empezar_pomodoro(25, &[uno, rutina], &momento(0, 9, 0))
        .unwrap();
    assert_eq!(
        a.avanzar_pomodoro(&momento(0, 9, 24)).unwrap(),
        Default::default()
    );
    let p = a.pomodoro().unwrap().unwrap();
    assert_eq!(p.segundos_restantes(momento(0, 9, 24).utc), 60);
    assert!(
        a.avanzar_pomodoro(&momento(0, 9, 26))
            .unwrap()
            .termino_trabajo
    );
    let descanso = a.pomodoro().unwrap().unwrap();
    assert_eq!((descanso.fase, descanso.minutos), (Fase::Descanso, 5));
    // Empezó justo al terminar, no cuando se miró.
    assert_eq!(descanso.segundos(momento(0, 9, 26).utc), 60);
    assert_eq!(descanso.tareas, [uno, rutina]);
    assert!(
        a.avanzar_pomodoro(&momento(0, 9, 30))
            .unwrap()
            .termino_descanso
    );
    assert!(a.pomodoro().unwrap().is_none());

    let tramos = a.tramos_del_dia(dia(0), &hoy()).unwrap();
    assert_eq!(tramos.len(), 1);
    assert_eq!((tramos[0].desde, tramos[0].segundos), (hora(9, 0), 25 * 60));
    assert_eq!(tramos[0].nombres, ["Caché", "Inglés"]);
    assert_eq!(a.pomodoros_por_dia(dia(-6), dia(0)).unwrap()[&dia(0)], 1);
}

#[test]
fn una_pausa_separa_los_tramos_y_no_corre() {
    let mut a = almacen();
    a.empezar_pomodoro(25, &[], &momento(0, 9, 0)).unwrap();
    a.pausar_pomodoro(&momento(0, 9, 10)).unwrap();
    assert!(
        !a.avanzar_pomodoro(&momento(0, 11, 0))
            .unwrap()
            .termino_trabajo
    );
    a.seguir_pomodoro(&momento(0, 11, 0)).unwrap();
    let tramos = a.tramos_del_dia(dia(0), &momento(0, 11, 5)).unwrap();
    let ratos: Vec<_> = tramos.iter().map(|t| (t.desde, t.segundos / 60)).collect();
    assert_eq!(ratos, [(hora(9, 0), 10), (hora(11, 0), 5)]);
    // Terminarlo antes guarda el tiempo pero no cuenta como completo.
    a.terminar_pomodoro(&momento(0, 11, 5)).unwrap();
    assert!(a.pomodoro().unwrap().is_none());
    assert_eq!(a.tramos_del_dia(dia(0), &hoy()).unwrap().len(), 2);
    assert!(a.pomodoros_por_dia(dia(0), dia(0)).unwrap().is_empty());
}

#[test]
fn con_el_equipo_suspendido_terminan_los_dos() {
    let mut a = almacen();
    a.empezar_pomodoro(25, &[], &momento(0, 23, 50)).unwrap();
    let avance = a.avanzar_pomodoro(&momento(1, 8, 0)).unwrap();
    assert!(avance.termino_trabajo && avance.termino_descanso);
    assert_eq!(
        a.tramos_del_dia(dia(0), &momento(1, 8, 0)).unwrap()[0].segundos,
        1500
    );
    assert_eq!(a.pomodoros_por_dia(dia(0), dia(1)).unwrap()[&dia(1)], 1);
}

#[test]
fn dura_entre_10_y_90_minutos() {
    let mut a = almacen();
    assert!(a.empezar_pomodoro(5, &[], &hoy()).is_err());
    assert!(a.empezar_pomodoro(95, &[], &hoy()).is_err());
}
