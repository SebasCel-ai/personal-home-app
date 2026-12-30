//! Lo que dice la tapa, sus botones y lo que se guarda. Todo en memoria.

use std::{cell::RefCell, rc::Rc, time::Duration};

use chrono::{Days, TimeDelta};
use nucleo::{Detalles, DiasSemana, Fecha, Id};
use slint::PhysicalSize;

use super::*;
use crate::{
    pruebas::{App, Mesa},
    reloj,
};

fn crear(almacen: &mut Almacen, titulo: &str, desde_hoy: i64) -> Id {
    let ahora = reloj::ahora();
    let detalles = Detalles {
        fecha: Fecha::Entrega(ahora.dia + TimeDelta::days(desde_hoy)),
        ..Detalles::default()
    };
    almacen.crear_tarea(titulo, detalles, &ahora).unwrap().0
}

fn sigue(app: &App) -> Sigue {
    let ctx = &app.ctx;
    ctx.leer(|almacen, ahora| que_sigue(ctx, almacen, ahora))
        .unwrap()
}

fn nombres(sigue: &Sigue) -> Vec<&str> {
    sigue.opciones.iter().map(|o| o.nombre.as_str()).collect()
}

#[test]
fn dice_la_tarea_en_proceso_y_su_siguiente_paso() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let id = crear(almacen, "Dibujar el flujo", 0);
        let texto = "- [x] Leer\n- [ ] Dibujar la ruta\n- [ ] Marcar dónde vence";
        almacen.guardar_texto(id, texto, &ahora).unwrap();
        almacen.tomar(id, &ahora).unwrap();
        crear(almacen, "Otra de hoy", 0);
    });
    let dice = sigue(&app);
    assert_eq!(dice.tarea, "Dibujar el flujo");
    assert_eq!(dice.paso, "Sigue: Dibujar la ruta");
    assert_eq!(dice.boton, "Volver a la tarea");
    assert!(dice.opciones.is_empty());
}

#[test]
fn una_rutina_en_proceso_tambien_vale() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let rutina = almacen.crear_rutina("Leer", DiasSemana::TODOS, None, &ahora);
        almacen.tomar(rutina.unwrap().0, &ahora).unwrap();
    });
    let dice = sigue(&app);
    assert_eq!((dice.tarea.as_str(), dice.paso.as_str()), ("Leer", ""));
}

#[test]
fn sin_nada_en_proceso_ofrece_hasta_tres_de_hoy() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        crear(almacen, "Mañana", 1);
        let madre = crear(almacen, "De hoy", 0);
        let paso = almacen.crear_subtarea(madre, "Su paso", &ahora).unwrap().0;
        let hoy = Fecha::Entrega(ahora.dia);
        almacen.poner_fecha(paso, hoy, &ahora).unwrap();
        crear(almacen, "De ayer", -1);
        crear(almacen, "Barrer", 0);
        crear(almacen, "La cuarta", 0);
        almacen.crear_nota("Una nota", None, None, &ahora).unwrap();
    });
    let dice = sigue(&app);
    assert_eq!(dice.tarea, "¿Con cuál sigues?");
    assert_eq!(nombres(&dice), ["De hoy", "De ayer", "Barrer"]);

    // Al elegir una queda en proceso y es la que se dice.
    let id = dice.opciones[1].id.parse().unwrap();
    assert!(app.ctx.tomar(id));
    assert_eq!(sigue(&app).tarea, "De ayer");
}

#[test]
fn sin_nada_hoy_dice_que_todo_esta_listo() {
    let app = App::abrir(1280, |almacen| {
        crear(almacen, "Mañana", 1);
    });
    let dice = sigue(&app);
    assert_eq!(dice.tarea, "Por hoy, todo listo");
    assert_eq!((dice.paso.as_str(), dice.boton), ("", "Abrir Moon"));
    assert!(dice.opciones.is_empty());
}

#[test]
fn explica_por_que_esta_cerrado() {
    for (sitio, motivo, dice) in [
        ("tiktok.com", Motivo::Siempre, "TikTok está bloqueado"),
        ("x.com", Motivo::Siempre, "x.com está bloqueado"),
        (
            "instagram.com",
            Motivo::AunNoAbre { abre: 19 },
            "Instagram abre a las 19:00",
        ),
        (
            "instagram.com",
            Motivo::CupoAgotado { minutos: 20 },
            "Ya usaste los 20 minutos de hoy",
        ),
    ] {
        assert_eq!(explicar(sitio, motivo), dice);
    }
}

#[test]
fn el_tiempo_se_guarda_en_su_dia_y_una_sola_vez() {
    let mut almacen = Almacen::en_memoria().unwrap();
    let ahora = reloj::ahora();
    let ayer = ahora.dia - Days::new(1);
    let uso = |dia, segundos, con_cupo| Uso {
        dia,
        dominio: "instagram.com".into(),
        segundos,
        con_cupo,
    };
    // Lo de antes de medianoche llega después.
    let mut usos = vec![uso(ahora.dia, 30, true), uso(ayer, 50, true)];
    guardar(&mut usos, &mut almacen, &ahora).unwrap();
    guardar(&mut usos, &mut almacen, &ahora).unwrap();
    assert!(usos.is_empty());
    assert_eq!(almacen.segundos_instagram(ahora.dia).unwrap(), 30);
    assert_eq!(almacen.segundos_instagram(ayer).unwrap(), 50);
}

/// La tapa sola, del tamaño que se diga.
fn tapa(ancho: u32, alto: u32, sigue: &Sigue) -> (Mesa, VentanaBloqueo) {
    let mesa = Mesa::nueva();
    let ventana = nueva_ventana().unwrap();
    ventana.set_quieta(true);
    ventana.set_dice("TikTok está bloqueado".into());
    ventana.set_a_la_vista(true);
    decir(&ventana, sigue);
    ventana.show().unwrap();
    mesa.abrir(PhysicalSize::new(ancho, alto));
    mesa.pasar(Duration::from_millis(400));
    (mesa, ventana)
}

fn tres() -> Sigue {
    Sigue {
        tarea: "¿Con cuál sigues?".into(),
        boton: "Abrir Moon",
        opciones: ["una", "dos", "tres"]
            .map(|id| OpcionBloqueo {
                id: id.into(),
                nombre: format!("Tarea {id}").into(),
            })
            .to_vec(),
        ..Sigue::default()
    }
}

#[test]
fn los_botones_responden_al_raton_y_al_teclado() {
    let (mesa, ventana) = tapa(640, 762, &tres());
    let tocadas = Rc::new(RefCell::new(Vec::new()));
    let (t, v) = (tocadas.clone(), tocadas.clone());
    ventana.on_elegir(move |id| t.borrow_mut().push(id.to_string()));
    ventana.on_volver(move || v.borrow_mut().push("volver".into()));
    // Los centros de cada opción en la captura, sin la barra del navegador.
    for y in [418.0, 476.0, 534.0] {
        mesa.tocar(320.0, y);
    }
    // Lo demás no hace nada: no hay forma de saltárselo.
    for (x, y) in [(320.0, 200.0), (320.0, 345.0), (20.0, 740.0), (630.0, 8.0)] {
        mesa.tocar(x, y);
    }
    mesa.tecla(slint::platform::Key::Escape);
    assert_eq!(*tocadas.borrow(), ["una", "dos", "tres"]);

    decir(
        &ventana,
        &Sigue {
            tarea: "Dibujar".into(),
            boton: "Volver a la tarea",
            ..Sigue::default()
        },
    );
    mesa.pasar(Duration::from_millis(400));
    mesa.tocar(320.0, 497.0);
    mesa.tecla(slint::platform::Key::Tab);
    mesa.tecla(" ");
    assert_eq!(tocadas.borrow()[3..], ["volver", "volver"]);
}

#[test]
fn un_titulo_largo_queda_en_renglones_parejos() {
    let largo = Sigue {
        tarea: "Escribir la introducción del trabajo de grado y enviarla hoy".into(),
        boton: "Volver a la tarea",
        ..Sigue::default()
    };
    let (_mesa, ventana) = tapa(1280, 762, &largo);
    assert_eq!(ventana.get_tope(), 680.0);
    let ancho = ventana.get_ancho_titulo();
    let alto = |a| {
        ventana.set_prueba(a);
        ventana.get_alto_de_prueba()
    };
    assert!((350.0..660.0).contains(&ancho), "{ancho}");
    assert_eq!(alto(ancho), alto(680.0));
    assert!(alto(ancho - 2.0) > alto(680.0));
}

#[test]
fn en_un_cuarto_de_pantalla_todo_se_puede_tocar() {
    // Un cuarto de 1920 × 1080 al 125 %, sin la barra del navegador.
    let (mesa, ventana) = tapa(768, 330, &tres());
    let tocadas = Rc::new(RefCell::new(Vec::new()));
    let t = tocadas.clone();
    ventana.on_elegir(move |id| t.borrow_mut().push(id.to_string()));
    for y in (4..330).step_by(8) {
        mesa.tocar(384.0, y as f32);
    }
    let mut vistas = tocadas.take();
    vistas.dedup();
    assert_eq!(vistas, ["una", "dos", "tres"]);
    mesa.guardar("bloqueo-cuarto");
}
