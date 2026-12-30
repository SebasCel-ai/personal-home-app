mod comun;

use chrono::Weekday;
use comun::*;
use nucleo::{Almacen, DiasSemana, Id, Rutina, rutinas::EstadoDia};

fn crear(a: &mut Almacen, nombre: &str, dias: DiasSemana, desde: i64) -> Id {
    a.crear_rutina(nombre, dias, None, &momento(desde, 8, 0))
        .unwrap()
        .0
}

fn leer(a: &Almacen) -> Rutina {
    a.rutinas().unwrap().remove(0)
}

#[test]
fn pide_nombre_dias_y_no_repite() {
    let mut a = almacen();
    crear(&mut a, "Inglés", DiasSemana::LUNES_A_VIERNES, 0);
    let mut error = |nombre, dias| {
        a.crear_rutina(nombre, dias, None, &hoy())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        error("ingles", DiasSemana::TODOS),
        "Ya tienes una rutina con ese nombre."
    );
    assert_eq!(error("Leer", DiasSemana::de(&[])), "Elige al menos un día.");
}

#[test]
fn cambiar_los_dias_no_toca_el_pasado() {
    let mut a = almacen();
    let id = crear(&mut a, "Inglés", DiasSemana::LUNES_A_VIERNES, -7);
    a.marcar_rutina(id, dia(-7), true, &hoy()).unwrap();
    a.poner_dias_rutina(id, DiasSemana::de(&[Weekday::Sat]), &hoy())
        .unwrap();
    let r = leer(&a);
    assert_eq!(r.estado(dia(-8), dia(0)), EstadoDia::NoToca);
    assert_eq!(r.estado(dia(-7), dia(0)), EstadoDia::Hecha);
    assert_eq!(r.estado(dia(-6), dia(0)), EstadoDia::SinHacer);
    assert_eq!(r.estado(dia(0), dia(0)), EstadoDia::NoToca);
    assert!(r.toca(dia(5)));
    assert_eq!(r.del_mes(dia(0)), (1, 5));
    assert!(
        a.poner_dias_rutina(id, DiasSemana::de(&[]), &hoy())
            .is_err()
    );
}

#[test]
fn se_corrige_el_pasado_pero_no_el_futuro_ni_un_dia_que_no_toca() {
    let mut a = almacen();
    let id = crear(&mut a, "Inglés", DiasSemana::LUNES_A_VIERNES, -7);
    let deshacer = a.marcar_rutina(id, dia(-3), true, &hoy()).unwrap();
    assert!(leer(&a).hecha(dia(-3)));
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert!(!leer(&a).hecha(dia(-3)));
    assert!(a.marcar_rutina(id, dia(1), true, &hoy()).is_err());
    assert!(a.marcar_rutina(id, dia(-1), true, &hoy()).is_err());
}

#[test]
fn terminarla_la_saca_de_en_proceso_y_tomarla_la_desmarca() {
    let mut a = almacen();
    let id = crear(&mut a, "Lectura", DiasSemana::TODOS, 0);
    a.tomar(id, &hoy()).unwrap();
    assert!(leer(&a).en_proceso(dia(0)));
    a.marcar_rutina(id, dia(0), true, &hoy()).unwrap();
    assert!(a.en_proceso(&hoy()).unwrap().is_empty());
    a.tomar(id, &hoy()).unwrap();
    assert!(!leer(&a).hecha(dia(0)));
    a.poner_dias_rutina(id, DiasSemana::FIN_DE_SEMANA, &hoy())
        .unwrap();
    assert!(a.en_proceso(&hoy()).unwrap().is_empty());
}

#[test]
fn hora_texto_nombre_y_borrado() {
    let mut a = almacen();
    let id = crear(&mut a, "Lectura", DiasSemana::TODOS, 0);
    a.poner_hora_rutina(id, Some(hora(18, 0)), &hoy()).unwrap();
    a.guardar_texto_rutina(id, "- [ ] Diez páginas", &hoy())
        .unwrap();
    a.renombrar_rutina(id, "Leer", &hoy()).unwrap();
    let antes = leer(&a);
    assert_eq!(
        (antes.nombre.as_str(), antes.hora),
        ("Leer", Some(hora(18, 0)))
    );
    let deshacer = a.borrar_rutina(id, &hoy()).unwrap();
    assert!(a.rutinas().unwrap().is_empty());
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!(leer(&a), antes);
}
