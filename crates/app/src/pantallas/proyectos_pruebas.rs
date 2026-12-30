//! Proyectos con ratón y teclado, en la ventana completa.

use std::time::Duration;

use nucleo::{Almacen, Detalles, Elemento, Fecha, Id, Proyecto};
use slint::{ComponentHandle, Model, platform::Key};

use crate::{
    CajaProyecto, DatosAviso, DatosNotas, DatosProyectos, DatosTareas, Seccion, TareaProyecto,
    pruebas::App, reloj,
};

/// Dónde está el botón ＋ a 1280.
const MAS: (f32, f32) = (1240.0, 39.0);
/// La primera tarjeta, a cualquier ancho grande.
const PRIMERA: (f32, f32) = (300.0, 200.0);
/// La primera fila de tareas y de notas de la página, a 1280.
const FILA: f32 = 334.0;

fn proyectos(app: &App) -> Vec<Proyecto> {
    app.ctx.leer(|almacen, _| almacen.proyectos()).unwrap()
}

fn elementos(app: &App) -> Vec<Elemento> {
    app.ctx.leer(|almacen, _| almacen.elementos()).unwrap()
}

fn datos(app: &App) -> DatosProyectos<'_> {
    app.ventana.global::<DatosProyectos>()
}

fn cajas(app: &App) -> Vec<CajaProyecto> {
    datos(app).get_cajas().iter().collect()
}

/// Las tareas de la página, de arriba abajo.
fn tareas(app: &App) -> Vec<TareaProyecto> {
    let mut tareas: Vec<_> = datos(app).get_tareas().iter().collect();
    tareas.sort_by_key(|t| t.lugar);
    tareas
}

fn titulos(app: &App) -> Vec<String> {
    tareas(app).into_iter().map(|t| t.titulo.into()).collect()
}

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        app.tecla(letra);
    }
}

fn abierto(app: &App) -> Option<Id> {
    datos(app).get_abierto().parse().ok()
}

fn crear(almacen: &mut Almacen, titulo: &str, proyecto: Id, dias: Option<i64>) -> Id {
    let ahora = reloj::ahora();
    let dia = |dias| ahora.dia + chrono::TimeDelta::days(dias);
    let detalles = Detalles {
        proyecto: Some(proyecto),
        fecha: dias.map_or(Fecha::Sin, |dias| Fecha::Entrega(dia(dias))),
        ..Detalles::default()
    };
    almacen.crear_tarea(titulo, detalles, &ahora).unwrap().0
}

/// Moon con tres tareas y una nota, y Casa vacío. Abre en Proyectos.
fn con_proyectos(ancho: u32) -> (App, Id) {
    let mut id = None;
    let app = App::abrir(ancho, |almacen| {
        let ahora = reloj::ahora();
        let moon = almacen.crear_proyecto("Moon", &ahora).unwrap().0;
        let casa = almacen.crear_proyecto("Casa", &ahora).unwrap().0;
        let largo = "Todo lo de la casa que no cabe en una sola línea. ".repeat(6);
        almacen
            .editar_proyecto(casa, "Casa", &largo, &ahora)
            .unwrap();
        crear(almacen, "Sin fecha", moon, None);
        crear(almacen, "Mañana", moon, Some(1));
        crear(almacen, "Vieja", moon, Some(-2));
        almacen
            .crear_nota("Por qué", None, Some(moon), &ahora)
            .unwrap();
        id = Some(moon);
    });
    app.ctx.ir(Seccion::Proyectos, None);
    app.pasar(Duration::from_millis(400));
    (app, id.unwrap())
}

#[test]
fn tab_sigue_el_orden_que_se_ve() {
    let (app, moon) = con_proyectos(1280);
    app.ctx.ir(Seccion::Proyectos, Some(moon));
    app.pasar(Duration::from_millis(400));
    let en_el_modelo = || -> Vec<String> {
        let filas = datos(&app).get_tareas();
        filas.iter().map(|t| t.titulo.into()).collect()
    };
    let enfocada = || {
        let id = datos(&app).get_enfocada();
        tareas(&app)
            .into_iter()
            .find(|t| t.id == id)
            .map(|t| t.titulo.to_string())
    };
    // Se llega con Tab a la marca de la primera, y se termina con Espacio.
    for _ in 0..40 {
        app.tecla(Key::Tab);
        if enfocada().is_some() {
            break;
        }
    }
    assert_eq!(enfocada().as_deref(), Some("Vieja"));
    app.tecla(" ");
    app.pasar(Duration::from_millis(400));
    assert_eq!(titulos(&app), ["Mañana", "Sin fecha", "Vieja"]);
    assert_eq!(en_el_modelo(), titulos(&app));

    // El teclado sigue en la que se terminó, y antes está la de arriba.
    assert_eq!(enfocada().as_deref(), Some("Vieja"));
    app.tecla(Key::Backtab);
    assert_eq!(enfocada().as_deref(), Some("Sin fecha"));
    // Otra vez Espacio la devuelve.
    app.tecla(Key::Tab);
    app.tecla(" ");
    app.pasar(Duration::from_millis(400));
    assert_eq!(en_el_modelo(), ["Vieja", "Mañana", "Sin fecha"]);
    assert_eq!(enfocada().as_deref(), Some("Vieja"));
}

#[test]
fn las_tarjetas_dicen_cuanto_va_y_lo_que_sigue() {
    let (app, moon) = con_proyectos(1280);
    let [caja, casa] = &cajas(&app)[..] else {
        panic!("faltan tarjetas");
    };
    app.guardar("proyectos-largo");
    assert_eq!((caja.cuenta.as_str(), caja.vencida), ("0/3", true));
    assert_eq!((casa.cuenta.as_str(), casa.proxima.as_str()), ("", ""));

    // Al terminar la vieja, sigue la de mañana.
    app.tocar(PRIMERA.0, PRIMERA.1);
    assert_eq!(abierto(&app), Some(moon));
    assert_eq!(titulos(&app), ["Vieja", "Mañana", "Sin fecha"]);
    app.tocar(292.0, 258.0);
    assert_eq!(titulos(&app), ["Mañana", "Sin fecha", "Vieja"]);
    assert_eq!(datos(&app).get_cuenta(), "1/3");
    let caja = &cajas(&app)[0];
    assert_eq!((caja.cuenta.as_str(), caja.vencida), ("1/3", false));
    // Se vuelve a marcar en su nuevo lugar.
    app.tocar(292.0, FILA - 4.0);
    assert_eq!(datos(&app).get_cuenta(), "0/3");
    assert_eq!(titulos(&app), ["Vieja", "Mañana", "Sin fecha"]);
}

#[test]
fn se_crea_un_proyecto_y_se_dice_de_que_trata() {
    let app = App::abrir(1280, |_| {});
    app.ctx.ir(Seccion::Proyectos, None);
    app.pasar(Duration::from_millis(400));
    app.guardar("proyectos-vacio");
    app.tocar(MAS.0, MAS.1);
    escribir(&app, "Moon");
    app.guardar("proyectos-nuevo");
    app.tecla(Key::Return);
    assert!(!datos(&app).get_creando());
    let id = proyectos(&app)[0].id;
    assert_eq!(abierto(&app), Some(id));

    // El cursor ya está en la descripción, que admite varios renglones.
    escribir(&app, "Mi app");
    app.tecla(Key::Return);
    escribir(&app, "personal");
    app.pasar(Duration::from_millis(600));
    let guardado = app.ctx.base(|almacen| almacen.proyecto(id)).unwrap();
    assert_eq!(guardado.descripcion, "Mi app\npersonal");
    assert_eq!(datos(&app).get_descripcion(), "Mi app\npersonal");
    // Lo que se escribe queda a la vista, aunque pase de dos renglones.
    for renglon in ["", "tres", "cuatro"] {
        app.tecla(Key::Return);
        escribir(&app, renglon);
    }
    app.guardar("proyectos-descripcion");
}

#[test]
fn un_nombre_vacio_repetido_o_cancelado_no_crea_nada() {
    let (app, moon) = con_proyectos(1280);
    app.tocar(MAS.0, MAS.1);
    assert!(datos(&app).get_creando());
    app.tecla(Key::Return);
    assert!(!datos(&app).get_creando());

    app.tocar(MAS.0, MAS.1);
    escribir(&app, "Otro");
    app.tecla(Key::Escape);
    assert!(!datos(&app).get_creando());

    app.tocar(MAS.0, MAS.1);
    escribir(&app, "moon");
    app.tecla(Key::Return);
    let dice = "Ya hay un proyecto con ese nombre";
    assert_eq!(app.aviso(), Some((dice.into(), String::new())));
    assert_eq!(proyectos(&app).len(), 2);
    assert_eq!(abierto(&app), None);

    // Sin nombre, tocar una tarjeta la abre. La nueva las corrió un sitio.
    app.tocar(MAS.0, MAS.1);
    app.tocar(PRIMERA.0 + 257.0, PRIMERA.1);
    assert_eq!(abierto(&app), Some(moon));
}

#[test]
fn dejar_el_nombre_a_medias_tambien_crea_el_proyecto() {
    let (app, _) = con_proyectos(1280);
    // Al tocar donde no hay nada se crea y se abre.
    app.tocar(MAS.0, MAS.1);
    escribir(&app, "Uno");
    app.tocar(700.0, 700.0);
    assert_eq!(abierto(&app), Some(proyectos(&app)[2].id));

    // Con otra vez el botón, además empieza otro.
    app.tocar(MAS.0, MAS.1);
    escribir(&app, "Dos");
    app.tocar(MAS.0, MAS.1);
    assert!(datos(&app).get_creando());
    escribir(&app, "Tres");
    // Y al cambiar de pantalla se crea sin abrirse.
    app.tocar(110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
    let nombres: Vec<_> = proyectos(&app).into_iter().map(|p| p.nombre).collect();
    assert_eq!(nombres, ["Moon", "Casa", "Uno", "Dos", "Tres"]);
}

#[test]
fn cambiar_el_nombre_no_mueve_el_cursor_y_se_ve_en_todas_partes() {
    let (app, moon) = con_proyectos(1280);
    app.tocar(PRIMERA.0, PRIMERA.1);
    app.tocar(700.0, 121.0);
    escribir(&app, " dos ");
    app.pasar(Duration::from_millis(600));
    // El espacio del final no se guarda, pero sigue en el campo.
    assert_eq!(datos(&app).get_nombre(), "Moon dos ");
    escribir(&app, "x");
    app.ctx.ir(Seccion::Tareas, None);
    let nombre = app.ctx.base(|almacen| almacen.proyecto(moon)).unwrap();
    assert_eq!(nombre.nombre, "Moon dos x");
    let datos_tareas = app.ventana.global::<DatosTareas>();
    let nombres = datos_tareas.get_proyectos();
    assert!(nombres.iter().any(|p| p.nombre == "Moon dos x"));

    // Sin nombre, la tarjeta lo dice y la página lo deja vacío.
    app.ctx.ir(Seccion::Proyectos, Some(moon));
    datos(&app).set_nombre("".into());
    datos(&app).invoke_titular("".into());
    app.ctx.refrescar();
    assert_eq!(datos(&app).get_nombre(), "");
    assert_eq!(cajas(&app)[0].nombre, "Sin nombre");
}

#[test]
fn borrarlo_deja_sus_tareas_y_deshacer_vuelve_a_su_pagina() {
    let (app, moon) = con_proyectos(1280);
    app.tocar(PRIMERA.0, PRIMERA.1);
    app.tocar(1207.0, 121.0);
    assert_eq!(abierto(&app), None);
    assert_eq!(cajas(&app).len(), 1);
    assert_eq!(elementos(&app).len(), 4);
    assert!(elementos(&app).iter().all(|e| e.proyecto.is_none()));
    let dice = "Se borró el proyecto. Sus tareas y notas siguen";
    assert_eq!(app.aviso(), Some((dice.into(), "Deshacer".into())));

    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(abierto(&app), Some(moon));
    assert!(elementos(&app).iter().all(|e| e.proyecto == Some(moon)));
}

#[test]
fn una_tarea_nueva_nace_en_el_proyecto() {
    let (app, moon) = con_proyectos(1280);
    app.tocar(PRIMERA.0, PRIMERA.1);
    app.tocar(400.0, 258.0 + 3.0 * 36.0);
    escribir(&app, "Otra");
    app.tecla(Key::Return);
    // El campo queda vacío y listo para la siguiente.
    escribir(&app, "Y otra");
    app.tecla(Key::Return);
    app.tecla(Key::Return);
    assert_eq!(
        titulos(&app),
        ["Vieja", "Mañana", "Sin fecha", "Otra", "Y otra"]
    );
    assert!(elementos(&app).iter().all(|e| e.proyecto == Some(moon)));

    // Escape borra lo que se escribía.
    escribir(&app, "No");
    app.tecla(Key::Escape);
    assert_eq!(datos(&app).get_tarea_nueva(), "");
}

#[test]
fn una_nota_nueva_nace_en_el_proyecto_y_se_abre() {
    let (app, moon) = con_proyectos(1280);
    app.tocar(PRIMERA.0, PRIMERA.1);
    app.tocar(900.0, 258.0 + 36.0);
    assert_eq!(app.seccion(), Seccion::Notas);
    let nueva = elementos(&app).pop().unwrap();
    assert!(nueva.es_nota && nueva.titulo.is_empty());
    assert_eq!(nueva.proyecto, Some(moon));
    let abierta = app.ventana.global::<DatosNotas>().get_abierta();
    assert_eq!(abierta.to_string(), nueva.id.to_string());

    // El cursor ya está en el título.
    escribir(&app, "Ideas");
    app.ctx.ir(Seccion::Proyectos, Some(moon));
    app.pasar(Duration::from_millis(400));
    assert_eq!(datos(&app).get_notas().row_count(), 2);
    app.tocar(900.0, 258.0 + 36.0);
    assert_eq!(app.seccion(), Seccion::Notas);
    let titulo = app.ventana.global::<DatosNotas>().get_titulo();
    assert_eq!(titulo, "Ideas");
}

#[test]
fn la_ficha_se_abre_sobre_la_pagina_y_volver_la_cierra() {
    let (app, _) = con_proyectos(1280);
    app.tocar(PRIMERA.0, PRIMERA.1);
    let abierta = || app.ventana.global::<DatosTareas>().get_abierta();
    app.tocar(400.0, 258.0);
    assert_eq!(abierta(), tareas(&app)[0].id);
    app.tecla(Key::Escape);
    assert_eq!(abierta(), "");
    app.tocar(400.0, 258.0);
    app.tocar(287.0, 121.0);
    assert_eq!((abierta().as_str(), abierto(&app)), ("", None));

    // Desde el menú también se vuelve a todos.
    app.tocar(PRIMERA.0, PRIMERA.1);
    assert!(abierto(&app).is_some());
    app.tocar(110.0, 155.0);
    assert_eq!(abierto(&app), None);
}

#[test]
fn a_640_las_tarjetas_van_de_a_dos() {
    let (app, moon) = con_proyectos(640);
    app.tocar(500.0, 200.0);
    let casa = proyectos(&app)[1].id;
    assert_eq!(abierto(&app), Some(casa));
    app.tocar(129.0, 121.0);
    app.tocar(200.0, 200.0);
    assert_eq!(abierto(&app), Some(moon));
    app.tocar(134.0, 258.0);
    assert_eq!(datos(&app).get_cuenta(), "1/3");
}
