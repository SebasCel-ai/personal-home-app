//! Esconder, volver y registrarse, sin poner nada en la pantalla ni en Windows.

use std::{cell::Cell, time::Duration};

use chrono::{Local, TimeDelta};
use nucleo::{Almacen, Momento};
use slint::platform::WindowEvent;

use super::*;
use crate::pruebas::App;

thread_local! {
    /// Los títulos de los avisos de Windows que se habrían mostrado.
    pub static AVISOS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[test]
fn la_x_esconde_y_avisa_solo_la_primera_vez() {
    let app = App::abrir(1280, |_| {});
    conectar(&app.ctx, &app.ventana, AlCerrar::EsconderEnPrueba);
    let ventana = app.ventana.window();
    for veces in 1..=2 {
        ventana.dispatch_event(WindowEvent::CloseRequested);
        assert!(!ventana.is_visible(), "{veces}");
        assert!(!app.ctx.se_ve());
        app.ventana.show().unwrap();
        app.ctx.poner_a_la_vista(true);
    }
    assert_eq!(AVISOS.take(), ["Moon sigue aquí"]);
    terminar();
}

#[test]
fn se_registra_una_vez_y_despues_solo_corrige_la_ruta() {
    let app = App::abrir(1280, |_| {});
    let programa = Path::new(r"C:\Moon\moon.exe");
    // Si Windows no deja, se intenta la próxima vez.
    registrar(&app.ctx, programa, |_, nueva| {
        assert!(nueva);
        false
    });
    registrar(&app.ctx, programa, |ruta, nueva| {
        assert_eq!((ruta, nueva), (programa, true));
        true
    });
    let llamada = Cell::new(false);
    registrar(&app.ctx, programa, |_, nueva| {
        llamada.set(true);
        assert!(!nueva, "si la persona lo quitó, no vuelve");
        true
    });
    assert!(llamada.get());
}

/// Las pantallas guardan copias del contexto: soltar la suya no cierra la base.
#[test]
fn al_salir_todo_queda_en_un_solo_archivo() {
    let ruta = std::env::temp_dir().join(format!("moon-salir-{}.db", std::process::id()));
    let aparte = ruta.with_extension("db-wal");
    let app = App::abrir(1280, |almacen| *almacen = Almacen::abrir(&ruta).unwrap());
    app.ctx
        .cambiar(|almacen, ahora| almacen.primera_vez(UnaVez::Escondida, ahora));
    assert!(aparte.metadata().unwrap().len() > 0);
    app.ctx.cerrar();
    assert!(!aparte.exists());
    assert!(
        Almacen::abrir(&ruta)
            .unwrap()
            .ya_paso(UnaVez::Escondida)
            .unwrap()
    );
    std::fs::remove_file(&ruta).unwrap();
}

/// Los avisos de Windows de un pomodoro de 25 minutos que empezó hace tanto.
fn avisos_del_pomodoro(hace: i64, escondida: bool) -> Vec<String> {
    let app = App::abrir(1280, |_| {});
    app.ctx.poner_a_la_vista(!escondida);
    let antes = Momento::desde(Local::now() - TimeDelta::minutes(hace));
    app.ctx
        .cambiar(|almacen, _| almacen.empezar_pomodoro(25, &[], &antes))
        .unwrap();
    app.pasar(Duration::from_secs(1));
    AVISOS.take()
}

#[test]
fn escondida_avisa_el_fin_del_pomodoro() {
    assert_eq!(avisos_del_pomodoro(26, true), ["Terminaste. Descansa"]);
}

#[test]
fn a_la_vista_no_hace_falta_un_aviso_de_windows() {
    assert_eq!(avisos_del_pomodoro(26, false), [""; 0]);
}

#[test]
fn el_fin_del_descanso_se_avisa_una_vez() {
    // Terminaron los dos con el equipo suspendido: solo importa el último.
    assert_eq!(avisos_del_pomodoro(40, true), ["Se acabó el descanso"]);
}

#[test]
fn si_no_falta_nada_no_se_avisa() {
    assert_eq!(avisos_del_pomodoro(5, true), [""; 0]);
}
