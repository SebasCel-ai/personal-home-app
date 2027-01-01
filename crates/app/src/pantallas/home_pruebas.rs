//! Home y el pomodoro con ratón y teclado, en la ventana completa.

use std::time::Duration;

use nucleo::{Almacen, Detalles, Elemento, Estado, Fecha, Id};
use slint::{
    ComponentHandle, LogicalPosition, Model,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{DatosHome, DatosPomodoro, FasePomodoro, FilaHome, pruebas::App, reloj};

// A 1280 y sin nada con hora en «Tu día».
const TARJETA: (f32, f32) = (370.0, 334.0);
const SALTO: f32 = 52.0;
const CURSO: (f32, f32) = (760.0, 332.0);
const HECHO: (f32, f32) = (1140.0, 520.0);
const LUNA: (f32, f32) = (988.0, 289.0);
/// Lo que tarda en irse una fila, y un poco más.
const SE_VA: Duration = Duration::from_millis(600);

/// Tareas de hoy; las primeras quedan en proceso.
fn con_tareas(ancho: u32, nombres: &[&str], en_proceso: usize) -> App {
    App::abrir(ancho, |almacen| {
        let mut ahora = reloj::ahora();
        for (i, nombre) in nombres.iter().enumerate() {
            ahora.utc += chrono::TimeDelta::milliseconds(1);
            let id = de_hoy(almacen, nombre, &ahora);
            if i < en_proceso {
                almacen.tomar(id, &ahora).unwrap();
            }
        }
    })
}

fn de_hoy(almacen: &mut Almacen, nombre: &str, ahora: &nucleo::Momento) -> Id {
    let detalles = Detalles {
        fecha: Fecha::Entrega(ahora.dia),
        ..Detalles::default()
    };
    almacen.crear_tarea(nombre, detalles, ahora).unwrap().0
}

fn datos(app: &App) -> DatosHome<'_> {
    app.ventana.global::<DatosHome>()
}

/// Los nombres en el orden en que se ven.
fn se_ven(filas: slint::ModelRc<FilaHome>) -> Vec<String> {
    let mut filas: Vec<_> = filas.iter().collect();
    filas.sort_by_key(|fila| fila.lugar);
    filas.into_iter().map(|fila| fila.nombre.into()).collect()
}

fn por_hacer(app: &App) -> Vec<String> {
    se_ven(datos(app).get_por_hacer())
}

fn en_proceso(app: &App) -> Vec<String> {
    se_ven(datos(app).get_en_proceso())
}

fn hechas(app: &App) -> Vec<String> {
    se_ven(datos(app).get_hechas())
}

fn tarea(app: &App, titulo: &str) -> Elemento {
    let todas = app.ctx.leer(|almacen, _| almacen.elementos()).unwrap();
    todas.into_iter().find(|t| t.titulo == titulo).unwrap()
}

fn arrastrar(app: &App, de: (f32, f32), a: (f32, f32)) {
    let button = PointerEventButton::Left;
    let en = |(x, y)| LogicalPosition::new(x, y);
    app.evento(WindowEvent::PointerMoved { position: en(de) });
    app.evento(WindowEvent::PointerPressed {
        position: en(de),
        button,
    });
    for parte in [0.1, 0.5, 1.0] {
        let punto = (de.0 + (a.0 - de.0) * parte, de.1 + (a.1 - de.1) * parte);
        app.evento(WindowEvent::PointerMoved {
            position: en(punto),
        });
    }
    app.evento(WindowEvent::PointerReleased {
        position: en(a),
        button,
    });
    app.pasar(SE_VA);
}

#[test]
fn se_arrastra_a_en_proceso_y_de_vuelta() {
    let app = con_tareas(1280, &["Uno", "Dos", "Tres"], 1);
    assert_eq!(en_proceso(&app), ["Uno"]);
    arrastrar(&app, TARJETA, (CURSO.0, 600.0));
    assert_eq!(en_proceso(&app), ["Uno", "Dos"]);
    assert_eq!(por_hacer(&app), ["Tres"]);
    // La fila de En proceso también se lleva.
    arrastrar(&app, CURSO, (370.0, 700.0));
    assert_eq!(en_proceso(&app), ["Dos"]);
    assert_eq!(por_hacer(&app).len(), 2);
}

#[test]
fn en_una_ventana_baja_en_proceso_y_por_hacer_van_lado_a_lado() {
    let app = con_tareas(1024, &["Uno", "Dos", "Tres"], 1);
    app.medir(1024, 675);
    let (tarjeta, curso) = ((640.0, 404.0), (250.0, 361.0));
    arrastrar(&app, tarjeta, (curso.0, 600.0));
    assert_eq!(en_proceso(&app), ["Uno", "Dos"]);
    arrastrar(&app, curso, (780.0, 600.0));
    assert_eq!(en_proceso(&app), ["Dos"]);
    assert_eq!(por_hacer(&app).len(), 2);
    // Elegir una no quita la lista que se mira al lado.
    datos(&app).set_pestana("hecho".into());
    app.tocar(curso.0, curso.1);
    assert_eq!(datos(&app).get_pestana(), "hecho");
}

#[test]
fn con_el_maximo_no_entra_otra_y_se_avisa() {
    let app = con_tareas(1280, &["A", "B", "C", "D"], 3);
    arrastrar(&app, TARJETA, (CURSO.0, 600.0));
    assert_eq!(en_proceso(&app).len(), 3);
    assert_eq!(por_hacer(&app), ["D"]);
    let dice = "Ya tienes 3 en proceso. Termina o devuelve una";
    assert_eq!(app.aviso().map(|(texto, _)| texto), Some(dice.into()));
}

#[test]
fn terminar_deshacer_y_volver_a_pendiente() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let uno = de_hoy(almacen, "Uno", &ahora);
        almacen.crear_subtarea(uno, "Hija", &ahora).unwrap();
        de_hoy(almacen, "Dos", &ahora);
    });
    app.tocar(276.0, TARJETA.1);
    app.pasar(SE_VA);
    assert_eq!(por_hacer(&app), ["Dos"]);
    assert_eq!(hechas(&app), ["Uno"]);
    // Solo se avisa si arrastró subtareas.
    let dice = ("También quedó hecha 1 subtarea".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(dice));
    app.ventana
        .global::<crate::DatosAviso>()
        .invoke_tocar_accion();
    app.pasar(SE_VA);
    assert_eq!(por_hacer(&app).len(), 2);
    assert!(hechas(&app).is_empty());

    // También soltándola en Hecho, y el círculo la devuelve.
    arrastrar(&app, TARJETA, HECHO);
    assert_eq!(hechas(&app).len(), 1);
    app.tocar(1066.0, 324.0);
    app.pasar(SE_VA);
    assert!(hechas(&app).is_empty());
    assert_eq!(por_hacer(&app).len(), 2);
}

fn deshacer(app: &App) {
    let aviso = app.ventana.global::<crate::DatosAviso>();
    aviso.invoke_tocar_accion();
    app.pasar(SE_VA);
}

/// "Madre", de ayer y hecha con todo lo de abajo, y la de "Hija" en su texto.
fn con_rama_hecha() -> App {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let madre = de_hoy(almacen, "Madre", &ahora);
        let ayer = Fecha::Entrega(ahora.dia.pred_opt().unwrap());
        almacen.poner_fecha(madre, ayer, &ahora).unwrap();
        let hija = almacen.crear_subtarea(madre, "Hija", &ahora).unwrap().0;
        almacen.crear_subtarea(hija, "Nieta", &ahora).unwrap();
        almacen
            .cambiar_estado(madre, Estado::Hecha, &ahora)
            .unwrap();
    });
    app.pasar(SE_VA);
    app
}

#[test]
fn desmarcar_en_home_se_deshace_con_su_fecha_y_lo_de_abajo() {
    let app = con_rama_hecha();
    let todas = || ["Madre", "Hija", "Nieta"].map(|cual| tarea(&app, cual));
    let antes = todas();
    let madre = antes[0].id.to_string();
    datos(&app).invoke_volver_a_pendiente(madre.as_str().into());
    let hoy = Fecha::Entrega(reloj::ahora().dia);
    assert!(todas().iter().all(|e| e.estado == Estado::Pendiente));
    assert_eq!(tarea(&app, "Madre").fecha, hoy);
    let dice = "También quedaron pendientes 2 subtareas";
    assert_eq!(app.aviso(), Some((dice.into(), "Deshacer".into())));
    deshacer(&app);
    assert_eq!(todas(), antes);

    // Sin nada debajo, se dice a qué día pasó.
    let sola = app
        .ctx
        .cambiar(|almacen, ahora| {
            let sola = almacen.crear_tarea("Sola", Default::default(), ahora)?.0;
            almacen.cambiar_estado(sola, Estado::Hecha, ahora)?;
            Ok(sola)
        })
        .unwrap();
    let antes = tarea(&app, "Sola");
    datos(&app).invoke_volver_a_pendiente(sola.to_string().into());
    assert_eq!(tarea(&app, "Sola").fecha, hoy);
    let dice = ("Queda para hoy".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(dice));
    deshacer(&app);
    assert_eq!(tarea(&app, "Sola"), antes);

    // La fila de una subtarea, para los dos lados.
    let hija = tarea(&app, "Hija").id.to_string();
    let todas = || ["Madre", "Hija", "Nieta"].map(|cual| tarea(&app, cual));
    for (hecha, dice) in [
        (false, "También quedó pendiente 1 subtarea"),
        (true, "También quedó hecha 1 subtarea"),
    ] {
        let antes = todas();
        datos(&app).invoke_marcar(hija.as_str().into(), hecha);
        assert_eq!(app.aviso(), Some((dice.into(), "Deshacer".into())));
        let cambiadas = todas();
        assert_ne!(cambiadas, antes);
        deshacer(&app);
        assert_eq!(todas(), antes);
        datos(&app).invoke_marcar(hija.as_str().into(), hecha);
        app.pasar(SE_VA);
    }
}

#[test]
fn marcar_en_el_pomodoro_se_deshace() {
    let app = con_rama_hecha();
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    let todas = || ["Madre", "Hija", "Nieta"].map(|cual| tarea(&app, cual));
    let id = |cual| tarea(&app, cual).id.to_string();
    // Desmarcarla la deja en proceso, y pendiente lo de abajo.
    let antes = todas();
    pomodoro.invoke_marcar(id("Madre").into(), false);
    let dice = "También quedaron pendientes 2 subtareas";
    assert_eq!(app.aviso(), Some((dice.into(), "Deshacer".into())));
    assert_eq!(en_proceso(&app), ["Madre"]);
    deshacer(&app);
    assert_eq!(todas(), antes);
    assert!(en_proceso(&app).is_empty());

    pomodoro.invoke_marcar(id("Madre").into(), false);
    let antes = todas();
    pomodoro.invoke_marcar(id("Madre").into(), true);
    assert!(todas().iter().all(|e| e.estado == Estado::Hecha));
    deshacer(&app);
    assert_eq!(todas(), antes);

    // Y cada paso.
    pomodoro.invoke_marcar_paso(id("Hija").into(), -1, true);
    let dice = ("También quedó hecha 1 subtarea".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(dice));
    deshacer(&app);
    assert_eq!(todas(), antes);
}

#[test]
fn se_ordena_cerca_del_borde_y_se_mete_en_el_medio() {
    let app = con_tareas(1280, &["A", "B", "C"], 0);
    let fila = |i: f32| (TARJETA.0, TARJETA.1 + SALTO * i);
    arrastrar(&app, fila(2.0), (TARJETA.0, TARJETA.1 - 18.0));
    assert_eq!(por_hacer(&app), ["C", "A", "B"]);
    arrastrar(&app, fila(0.0), (TARJETA.0, fila(2.0).1 + 18.0));
    assert_eq!(por_hacer(&app), ["A", "B", "C"]);
    arrastrar(&app, fila(2.0), fila(0.0));
    assert_eq!(tarea(&app, "C").padre, Some(tarea(&app, "A").id));
}

#[test]
fn soltarla_en_un_dia_o_en_una_hora_la_mueve() {
    let app = con_tareas(1280, &["A", "B"], 0);
    let hoy = reloj::ahora().dia;
    arrastrar(&app, TARJETA, (611.0, 38.0));
    assert_eq!(tarea(&app, "A").fecha.fin(), hoy.succ_opt());
    // Los días también se miran, y ahí todas las horas están libres.
    app.tocar(611.0, 38.0);
    assert_eq!(datos(&app).get_dia(), 1);
    assert_eq!(por_hacer(&app), ["A"]);
    arrastrar(&app, TARJETA, (760.0, 160.0));
    assert!(tarea(&app, "A").hora.is_some());
    assert_eq!(tarea(&app, "A").fecha.fin(), hoy.succ_opt());
    assert_eq!(datos(&app).get_citas().row_count(), 1);
}

#[test]
fn se_escribe_una_tarea_y_se_elige_la_que_se_ve() {
    let app = con_tareas(1280, &["Uno", "Dos"], 2);
    app.tocar(1100.0, 38.0);
    for letra in "Pan".chars() {
        app.tecla(letra);
    }
    app.tecla(Key::Return);
    assert_eq!(por_hacer(&app), ["Pan"]);
    assert_eq!(datos(&app).get_nueva(), "");

    // La primera ya está elegida; la segunda se elige y se devuelve.
    assert_eq!(datos(&app).get_lugar_elegida(), 0);
    app.tocar(CURSO.0, 384.0);
    assert_eq!(datos(&app).get_lugar_elegida(), 1);
    app.tocar(991.0, 378.0);
    assert_eq!(en_proceso(&app), ["Uno"]);
    assert_eq!(por_hacer(&app).len(), 2);
}

#[test]
fn las_subtareas_se_marcan() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let id = de_hoy(almacen, "Madre", &ahora);
        almacen.crear_subtarea(id, "Hija", &ahora).unwrap();
        almacen.tomar(id, &ahora).unwrap();
    });
    let subtareas = datos(&app).get_subtareas();
    assert_eq!(subtareas.row_count(), 1);
    let fila = subtareas.row_data(0).unwrap();
    datos(&app).invoke_marcar(fila.id, true);
    assert!(subtareas.row_data(0).unwrap().hecha);
    assert_eq!(tarea(&app, "Hija").estado, Estado::Hecha);
    assert_eq!(datos(&app).get_pasos_hechos(), 1);
}

#[test]
fn sin_nada_en_proceso_se_escribe_y_empieza() {
    let app = App::abrir(1280, |_| {});
    app.tocar(700.0, 364.0);
    for letra in "Leer".chars() {
        app.tecla(letra);
    }
    app.tecla(Key::Return);
    assert_eq!(en_proceso(&app), ["Leer"]);
}

#[test]
fn una_rutina_del_lateral_se_arrastra_a_en_proceso() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let todos = nucleo::DiasSemana::TODOS;
        almacen.crear_rutina("Leer", todos, None, &ahora).unwrap();
    });
    arrastrar(&app, (60.0, 353.0), (CURSO.0, 600.0));
    assert_eq!(en_proceso(&app), ["Leer"]);
    // Terminarla la marca como hecha hoy.
    app.tocar(544.0, CURSO.1);
    app.pasar(SE_VA);
    assert!(en_proceso(&app).is_empty());
    let rutinas = app.ventana.global::<crate::DatosLateral>().get_rutinas();
    assert!(rutinas.row_data(0).unwrap().hecha);
}

#[test]
fn el_pomodoro_bloquea_la_app_hasta_pausar() {
    let app = con_tareas(1280, &["Uno", "Dos"], 2);
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    app.tocar(LUNA.0, LUNA.1);
    assert!(pomodoro.get_abierto());
    assert_eq!(pomodoro.get_quedan(), "25:00");
    pomodoro.invoke_cambiar_minutos(1);
    pomodoro.invoke_cambiar_minutos(1);
    pomodoro.invoke_cambiar_minutos(-1);
    assert_eq!(pomodoro.get_quedan(), "30:00");
    pomodoro.invoke_alternar(tarea(&app, "Dos").id.to_string().into());
    pomodoro.invoke_empezar();
    assert_eq!(pomodoro.get_fase(), FasePomodoro::Corre);
    assert_eq!(pomodoro.get_tareas().row_count(), 1);

    app.tecla(Key::Escape);
    assert!(pomodoro.get_abierto());
    app.tocar(1232.0, 48.0);
    assert!(pomodoro.get_abierto());

    pomodoro.invoke_pausar();
    app.pasar(Duration::from_millis(400));
    app.tecla(Key::Escape);
    assert!(!pomodoro.get_abierto());
    assert_eq!(pomodoro.get_fase(), FasePomodoro::Pausa);
    pomodoro.invoke_terminar();
    assert_eq!(pomodoro.get_fase(), FasePomodoro::Quieto);
}

/// Guarda las capturas para comparar con el diseño. Solo corre si se le da la
/// base de ejemplo: `MOON_DB_HOME=copia.db MOON_AHORA=2026-12-28T10:37
/// MOON_CAPTURAS=carpeta`.
#[test]
fn capturas_de_home() {
    let Ok(ruta) = std::env::var("MOON_DB_HOME") else {
        return;
    };
    let nombre = std::env::var("MOON_NOMBRE").unwrap_or_else(|_| "home".into());
    let ancho = std::env::var("MOON_ANCHO").map_or(1280, |a| a.parse().unwrap());
    let app = App::abrir(ancho, |almacen| {
        *almacen = Almacen::abrir(std::path::Path::new(&ruta)).unwrap();
    });
    app.pasar(Duration::from_secs(5));
    app.guardar(&nombre);
    let toques = std::env::var("MOON_TOCAR").unwrap_or_default();
    for (i, toque) in toques.split(';').filter(|t| !t.is_empty()).enumerate() {
        let (x, y) = toque.trim_end_matches('!').split_once(',').unwrap();
        let (x, y) = (x.parse().unwrap(), y.parse().unwrap());
        if toque.ends_with('!') {
            let position = LogicalPosition::new(x, y);
            app.evento(WindowEvent::PointerMoved { position });
        } else {
            app.tocar(x, y);
        }
        app.pasar(Duration::from_millis(600));
        app.guardar(&format!("{nombre}-{}", i + 1));
    }
}
