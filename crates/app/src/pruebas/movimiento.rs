//! Lo que se mueve no estorba: se puede tocar lo de abajo y cambiar de idea a
//! medio camino.

use slint::platform::PointerEventButton;

use super::*;
use crate::DatosNueva;

/// Sin esperar entre apretar y soltar, como un toque de verdad.
fn tocar_ya(app: &App, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for evento in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.ventana.window().dispatch_event(evento);
        app.pasar(Duration::from_millis(16));
    }
}

fn con_pomodoro() -> App {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    pomodoro.invoke_abrir(700.0, 240.0);
    app.pasar(Duration::from_secs(1));
    assert!(pomodoro.get_abierto());
    app
}

#[test]
fn el_pomodoro_que_se_va_deja_tocar_lo_de_abajo() {
    let app = con_pomodoro();
    // Abierto, tapa el lateral.
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Home);

    app.ventana.global::<DatosPomodoro>().invoke_cerrar();
    app.pasar(Duration::from_millis(60));
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
}

#[test]
fn el_pomodoro_se_puede_volver_a_abrir_mientras_se_va() {
    let app = con_pomodoro();
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    pomodoro.invoke_cerrar();
    app.pasar(Duration::from_millis(60));
    pomodoro.invoke_abrir(700.0, 240.0);
    app.pasar(Duration::from_secs(1));
    assert!(pomodoro.get_abierto());
    // Volvió a tapar el lateral, y responde al teclado.
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Home);
    app.tecla(Key::Escape);
    assert!(!pomodoro.get_abierto());
}

#[test]
fn la_ventanita_se_puede_volver_a_abrir_mientras_se_va() {
    let app = App::abrir(1280, |_| {});
    let nueva = app.ventana.global::<DatosNueva>();
    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    assert!(nueva.get_abierta());

    let text = SharedString::from(Key::Escape);
    let escape = WindowEvent::KeyPressed { text };
    app.ventana.window().dispatch_event(escape);
    app.pasar(Duration::from_millis(60));
    assert!(!nueva.get_abierta());

    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    assert!(nueva.get_abierta());
    app.tecla("a");
    assert_eq!(nueva.get_nombre(), "a");
}

#[test]
fn la_luna_del_pomodoro_queda_a_la_izquierda_del_reloj() {
    let app = con_pomodoro();
    let imagen = app.dibujar();
    // Los bordes de los cuadros de la luna, en un renglón que los cruza.
    let bordes = |desde: usize, hasta: usize| {
        let renglon = &imagen[435 * 1280..436 * 1280];
        renglon[desde..hasta]
            .windows(2)
            .filter(|par| par[0].b.abs_diff(par[1].b) > 6)
            .count()
    };
    assert!(bordes(200, 400) > 4);
    assert_eq!(bordes(540, 640), 0);
}

/// Cuántos puntos cambian entre dos imágenes en una zona de la ventana.
fn cambian(una: &[Rgb8Pixel], otra: &[Rgb8Pixel], x: [usize; 2], y: [usize; 2]) -> usize {
    (y[0]..y[1])
        .flat_map(|y| (x[0]..x[1]).map(move |x| y * 1280 + x))
        .filter(|i| una[*i].b.abs_diff(otra[*i].b) > 6)
        .count()
}

#[test]
fn al_cerrarse_se_va_desde_donde_estaba_y_no_nace_otra_vez() {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    app.pasar(Duration::from_secs(1));
    let sin_nada = app.dibujar();

    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    let zona = ([900, 1200], [90, 200]);
    let abierta = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    // Al tocar fuera, todavía tapa casi todo lo que tapaba.
    tocar_ya(&app, 760.0, 700.0);
    assert!(!app.ventana.global::<DatosNueva>().get_abierta());
    let yendose = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    assert!(yendose * 2 > abierta, "{yendose} de {abierta}");
    app.pasar(Duration::from_secs(1));
    let ida = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    assert!(ida * 10 < abierta, "{ida} de {abierta}");
}
