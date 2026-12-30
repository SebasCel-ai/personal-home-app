//! Ajustes con ratón y teclado, en la ventana completa.

use std::time::Duration;

use chrono::Days;
use nucleo::{Almacen, Detalles, Momento};
use slint::{ComponentHandle, Model, platform::Key};

use super::*;
use crate::{
    DatosAviso, DatosHome, DatosPomodoro, Seccion,
    pruebas::{App, copiar},
    reloj,
};

type Punto = (f32, f32);

const OTRO: Punto = (490.0, 154.0);
const MENOS_MINUTOS: Punto = (609.0, 287.0);
const MAS_MINUTOS: Punto = (735.0, 287.0);
const MAS_TARDE: Punto = (735.0, 363.0);
const MAS_TEMPRANO: Punto = (609.0, 363.0);
const GUARDAR: Punto = (710.0, 420.0);
const NADA: Punto = (600.0, 780.0);

fn tocar(app: &App, (x, y): Punto) {
    app.tocar(x, y);
}

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        app.tecla(letra);
    }
}

fn datos(app: &App) -> DatosAjustes<'_> {
    app.ventana.global::<DatosAjustes>()
}

fn hoy() -> NaiveDate {
    reloj::ahora().dia
}

fn hace(dias: u64) -> Momento {
    Momento {
        dia: hoy() - Days::new(dias),
        ..reloj::ahora()
    }
}

fn abrir(ancho: u32, llenar: impl FnOnce(&mut Almacen)) -> App {
    let app = App::abrir(ancho, llenar);
    app.ctx.ir(Seccion::Ajustes, None);
    app.pasar(Duration::from_millis(400));
    app
}

fn aflojado_hace(dias: u64) -> App {
    abrir(1280, |almacen| {
        almacen.cambiar_instagram(25, 19, &hace(dias)).unwrap();
    })
}

fn instagram(app: &App) -> Instagram {
    let leido = app.ctx.leer(|almacen, ahora| almacen.bloqueo(ahora.dia));
    leido.unwrap().instagram
}

fn sitios(app: &App) -> Vec<(String, String)> {
    let sitios = datos(app).get_sitios();
    sitios
        .iter()
        .map(|s| (s.nombre.into(), s.hasta.into()))
        .collect()
}

fn dice(app: &App) -> String {
    datos(app).get_dice().into()
}

fn ajustes(app: &App) -> Ajustes {
    app.ctx.leer(|almacen, _| almacen.ajustes()).unwrap()
}

#[test]
fn un_sitio_se_agrega_pegado_y_se_deshace() {
    let app = abrir(1280, |_| {});
    let fijos = [
        ("TikTok".to_owned(), String::new()),
        ("YouTube".to_owned(), String::new()),
    ];
    assert_eq!(sitios(&app), fijos);
    tocar(&app, OTRO);
    // Vacío, Entrar no dice nada.
    app.tecla(Key::Return);
    assert_eq!(app.aviso(), None);
    copiar("https://www.reddit.com/r/rust?a=1");
    app.evento(slint::platform::WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    app.tecla('v');
    app.evento(slint::platform::WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    app.tecla(Key::Return);
    assert_eq!(sitios(&app)[2].0, "reddit.com");
    assert_eq!(datos(&app).get_sitio_nuevo(), "");
    let aviso = ("reddit.com quedó bloqueado".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(aviso));
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(sitios(&app), fijos);
}

#[test]
fn lo_que_no_es_un_sitio_se_rechaza_y_no_se_borra() {
    let app = abrir(1280, |_| {});
    tocar(&app, OTRO);
    for (escrito, dice) in [
        ("hola", "Escribe la dirección, como x.com"),
        ("dos palabras.com", "Escribe la dirección, como x.com"),
        ("m.youtube.com", "Ya está bloqueado"),
        ("instagram.com", "Instagram se ajusta aquí abajo"),
    ] {
        escribir(&app, escrito);
        app.tecla(Key::Return);
        assert_eq!(app.aviso().unwrap().0, dice);
        assert_eq!(datos(&app).get_sitio_nuevo(), escrito);
        assert_eq!(sitios(&app).len(), 2);
        for _ in escrito.chars() {
            app.tecla(Key::Backspace);
        }
    }
}

#[test]
fn quitar_un_sitio_vale_manana_y_se_puede_arrepentir() {
    let app = abrir(1280, |almacen| {
        almacen.bloquear_sitio("x.com", &hace(3)).unwrap();
    });
    // La ✕ de x.com.
    tocar(&app, (497.0, 155.0));
    assert_eq!(sitios(&app)[2], ("x.com".into(), "hasta mañana".into()));
    app.guardar("ajustes-quitando");
    let bloquea = |app: &App, dia: NaiveDate| {
        let leido = app.ctx.leer(|almacen, _| almacen.bloqueo(dia));
        leido.unwrap().bloquea("x.com")
    };
    let manana = hoy() + Days::new(1);
    assert!(bloquea(&app, hoy()) && !bloquea(&app, manana));
    // Se corre a la derecha al decir hasta cuándo.
    tocar(&app, (586.0, 155.0));
    assert_eq!(sitios(&app)[2].1, "");
    assert!(bloquea(&app, manana));
}

#[test]
fn instagram_se_afloja_una_vez_y_luego_espera() {
    let app = abrir(1280, |_| {});
    assert_eq!(
        dice(&app),
        "Puedes subirlo una vez cada 2 semanas, hasta 30 min."
    );
    // Más temprano y más minutos, a la vez.
    tocar(&app, MAS_MINUTOS);
    tocar(&app, MAS_TEMPRANO);
    app.guardar("ajustes-cambio");
    assert_eq!(
        (datos(&app).get_minutos(), datos(&app).get_abre()),
        (25, 18)
    );
    assert_eq!(
        dice(&app),
        "Vale ya, pero luego esperas 2 semanas para volver a subirlo."
    );
    // Nada vale hasta guardarlo.
    assert_eq!(instagram(&app), Instagram::default());
    tocar(&app, GUARDAR);
    let en_14 = hoy() + Days::new(14);
    let guardado = instagram(&app);
    assert_eq!((guardado.minutos, guardado.abre), (25, 18));
    assert_eq!(guardado.aflojar_desde, Some(en_14));
    assert!(!datos(&app).get_hay_cambio());
    let espera = format!(
        "Puedes subirlo el {}. Bajarlo, cuando quieras.",
        fecha(en_14)
    );
    assert_eq!(dice(&app), espera);

    // Aflojar otra vez no se puede ni elegir.
    tocar(&app, MAS_MINUTOS);
    tocar(&app, MAS_TEMPRANO);
    assert!(!datos(&app).get_hay_cambio());

    // Bajar y volver a subir tampoco se salta la espera.
    tocar(&app, MENOS_MINUTOS);
    tocar(&app, MAS_TARDE);
    assert_eq!(
        dice(&app),
        "Vale ya. Volver a subirlo puede tardar 2 semanas."
    );
    tocar(&app, GUARDAR);
    let guardado = instagram(&app);
    assert_eq!((guardado.minutos, guardado.abre), (20, 19));
    assert_eq!(guardado.aflojar_desde, Some(en_14));
    tocar(&app, MAS_MINUTOS);
    tocar(&app, MAS_TEMPRANO);
    assert!(!datos(&app).get_hay_cambio());
    assert_eq!(dice(&app), espera);
    datos(&app).invoke_cambiar_instagram(30, 12);
    datos(&app).invoke_guardar_instagram();
    assert_eq!(instagram(&app), guardado);
    assert_eq!(app.aviso().unwrap().0, "Todavía no puedes subirlo");
}

#[test]
fn la_espera_sigue_a_los_trece_dias() {
    let app = aflojado_hace(13);
    tocar(&app, MAS_MINUTOS);
    assert!(!datos(&app).get_hay_cambio());
    assert_eq!(datos(&app).get_minutos(), 25);
}

#[test]
fn la_espera_termina_a_los_catorce_dias() {
    let app = aflojado_hace(14);
    tocar(&app, MAS_MINUTOS);
    tocar(&app, GUARDAR);
    assert_eq!(instagram(&app).minutos, 30);
    assert_eq!(instagram(&app).aflojar_desde, Some(hoy() + Days::new(14)));
}

#[test]
fn instagram_no_pasa_de_sus_limites() {
    let app = abrir(1280, |_| {});
    for _ in 0..8 {
        tocar(&app, MAS_MINUTOS);
        tocar(&app, MAS_TEMPRANO);
    }
    assert_eq!(
        (datos(&app).get_minutos(), datos(&app).get_abre()),
        (30, 12)
    );
    for _ in 0..12 {
        tocar(&app, MENOS_MINUTOS);
        tocar(&app, MAS_TARDE);
    }
    assert_eq!((datos(&app).get_minutos(), datos(&app).get_abre()), (5, 23));
}

#[test]
fn el_dia_se_dice_aunque_cambie_el_mes_o_el_ano() {
    let dia = |texto: &str| -> NaiveDate { texto.parse().unwrap() };
    let espera = |desde, hoy| {
        let vigente = Instagram {
            aflojar_desde: Some(dia(desde)),
            ..Instagram::default()
        };
        (
            explicar(&vigente, 20, 19, dia(hoy)),
            topes(&vigente, dia(hoy)),
        )
    };
    let (dice, topes) = espera("2027-01-11", "2026-12-28");
    assert_eq!(
        dice,
        "Puedes subirlo el 11 de enero. Bajarlo, cuando quieras."
    );
    assert_eq!(topes, (20, 19));
    assert_eq!(espera("2028-03-01", "2028-02-29").1, (20, 19));
    assert_eq!(espera("2028-03-01", "2028-03-01").1, (30, 12));
}

#[test]
fn si_el_reloj_se_atraso_se_dice_hasta_que_dia() {
    let app = abrir(1280, |almacen| {
        almacen.bloquear_sitio("x.com", &hace(3)).unwrap();
        let adelantado = Momento {
            dia: hoy() + Days::new(5),
            ..reloj::ahora()
        };
        almacen.anotar_dia_visto(&adelantado).unwrap();
        almacen.alternar_sitio("x.com", &reloj::ahora()).unwrap();
    });
    let hasta = format!("hasta el {}", fecha(hoy() + Days::new(6)));
    assert_eq!(sitios(&app)[2].1, hasta);
}

#[test]
fn en_proceso_y_pomodoro_valen_ya_en_home() {
    let app = abrir(1280, |almacen| {
        for i in 0..3 {
            let titulo = format!("Tarea {i}");
            let nueva = almacen.crear_tarea(&titulo, Detalles::default(), &reloj::ahora());
            let id = nueva.unwrap().0;
            if i < 2 {
                almacen.tomar(id, &reloj::ahora()).unwrap();
            }
        }
    });
    tocar(&app, (1102.0, 164.0));
    assert_eq!(ajustes(&app).en_proceso, 2);
    assert_eq!(app.ventana.global::<DatosHome>().get_tope(), 2);
    let tercera = app.ctx.leer(|almacen, _| almacen.elementos()).unwrap();
    let tercera = tercera.iter().find(|e| e.titulo == "Tarea 2").unwrap().id;
    assert!(!app.ctx.tomar(tercera));
    tocar(&app, (1140.0, 164.0));
    assert!(app.ctx.tomar(tercera));

    // Los atajos y los botones.
    tocar(&app, (980.0, 281.0));
    let pomodoro = |app: &App| (ajustes(app).trabajo, ajustes(app).descanso);
    assert_eq!(pomodoro(&app), (50, 10));
    tocar(&app, (1088.0, 331.0));
    tocar(&app, (1214.0, 385.0));
    assert_eq!(pomodoro(&app), (45, 15));
    tocar(&app, (1050.0, 281.0));
    assert_eq!(pomodoro(&app), (90, 10));
    // Ya está en el tope.
    tocar(&app, (1214.0, 331.0));
    assert_eq!(pomodoro(&app), (90, 10));
    tocar(&app, (849.0, 281.0));
    tocar(&app, (1088.0, 331.0));
    tocar(&app, (1088.0, 331.0));
    tocar(&app, (1088.0, 385.0));
    assert_eq!(pomodoro(&app), (10, 5));
    app.ctx.ir(Seccion::Home, None);
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    pomodoro.invoke_abrir(0.0, 0.0);
    assert_eq!(pomodoro.get_minutos(), "10");
}

#[test]
fn a_media_pantalla_todo_se_puede_tocar() {
    let app = abrir(640, |_| {});
    tocar(&app, (574.0, 271.0));
    assert_eq!(datos(&app).get_minutos(), 25);
    app.guardar("ajustes-cambio-640");
    tocar(&app, (550.0, 404.0));
    assert_eq!(instagram(&app).minutos, 25);
    tocar(&app, (537.0, 533.0));
    assert_eq!(ajustes(&app).en_proceso, 4);
    tocar(&app, (574.0, 749.0));
    assert_eq!(ajustes(&app).descanso, 10);
    tocar(&app, NADA);
}
