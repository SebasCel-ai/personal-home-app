//! El tablero y el calendario con ratón y teclado, en la ventana completa.

use std::time::Duration;

use chrono::NaiveDate;
use nucleo::{Almacen, Detalles, Estado, Fecha, Friccion, Id};
use slint::{
    ComponentHandle, LogicalPosition, Model,
    platform::{Key, PointerEventButton, WindowEvent},
};

use super::tareas_pruebas::{
    con_ejemplo, con_parches, crear, dia, elementos, escribir, leer, por_titulo,
};
use crate::{
    Arrastre, BarraTareas, DatosTablero, DatosTareas, Seccion, TarjetaTareas, pruebas::App,
};

/// Dónde empieza el contenido, bajo el encabezado, a 1280.
const ZONA: (f32, f32) = (242.0, 76.0);

fn con_tablero(ancho: u32, llenar: impl FnOnce(&mut Almacen)) -> App {
    let app = App::abrir(ancho, llenar);
    app.ctx.ir(Seccion::Tareas, None);
    app.pasar(Duration::from_millis(400));
    app
}

fn tarjeta(app: &App, titulo: &str) -> TarjetaTareas {
    let tarjetas = app.ventana.global::<DatosTablero>().get_tarjetas();
    let suya = tarjetas.iter().find(|t| t.titulo == titulo);
    suya.unwrap_or_else(|| panic!("no se ve «{titulo}»"))
}

fn se_ve(app: &App, titulo: &str) -> bool {
    let tarjetas = app.ventana.global::<DatosTablero>().get_tarjetas();
    tarjetas.iter().any(|t| t.titulo == titulo)
}

fn barra(app: &App, texto: &str) -> BarraTareas {
    let barras = app.ventana.global::<DatosTablero>().get_barras();
    barras.iter().find(|b| b.texto.starts_with(texto)).unwrap()
}

/// El centro de una columna, a la altura `y` de la zona.
fn columna(app: &App, clave: &str, y: f32) -> (f32, f32) {
    let columnas = app.ventana.global::<DatosTablero>().get_columnas();
    let suya = columnas.iter().find(|c| c.clave == clave).unwrap();
    (ZONA.0 + suya.x + suya.ancho / 2.0, ZONA.1 + y)
}

/// Un punto de una tarjeta donde se toma sin tocar su nombre: el borde de abajo.
fn asa(tarjeta: &TarjetaTareas) -> (f32, f32) {
    (ZONA.0 + tarjeta.x + 20.0, ZONA.1 + tarjeta.y + 5.0)
}

fn tomar(app: &App, desde: (f32, f32), hasta: (f32, f32)) {
    let en = |(x, y)| LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    app.evento(WindowEvent::PointerMoved {
        position: en(desde),
    });
    app.evento(WindowEvent::PointerPressed {
        position: en(desde),
        button,
    });
    let medio = ((desde.0 + hasta.0) / 2.0, (desde.1 + hasta.1) / 2.0);
    app.evento(WindowEvent::PointerMoved {
        position: en(medio),
    });
    app.evento(WindowEvent::PointerMoved {
        position: en(hasta),
    });
}

fn soltar(app: &App, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    app.evento(WindowEvent::PointerReleased { position, button });
    app.pasar(Duration::from_millis(400));
}

fn arrastrar(app: &App, desde: (f32, f32), hasta: (f32, f32)) {
    tomar(app, desde, hasta);
    soltar(app, hasta);
}

fn con_dos(ancho: u32) -> (App, Id, Id) {
    let mut ids = None;
    let app = con_tablero(ancho, |almacen| {
        let una = crear(almacen, "Una", Fecha::Entrega(dia(0)));
        let otra = crear(almacen, "Otra", Fecha::Entrega(dia(0)));
        ids = Some((una, otra));
    });
    let (una, otra) = ids.unwrap();
    (app, una, otra)
}

#[test]
fn se_arrastra_entre_columnas() {
    let (app, una, _) = con_dos(1280);
    let hechas = columna(&app, Estado::Hecha.clave(), 400.0);
    arrastrar(&app, asa(&tarjeta(&app, "Una")), hechas);
    assert_eq!(leer(&app, una).estado, Estado::Hecha);
    // Y de vuelta.
    let pendientes = columna(&app, Estado::Pendiente.clave(), 400.0);
    arrastrar(&app, asa(&tarjeta(&app, "Una")), pendientes);
    assert_eq!(leer(&app, una).estado, Estado::Pendiente);
}

#[test]
fn una_rutina_del_lateral_no_va_dentro_de_una_tarea() {
    let app = con_tablero(1280, |almacen| {
        crear(almacen, "Una", Fecha::Entrega(dia(0)));
        let todos = nucleo::DiasSemana::TODOS;
        let ahora = crate::reloj::ahora();
        almacen.crear_rutina("Leer", todos, None, &ahora).unwrap();
    });
    let rutina = (60.0, 353.0);
    let una = tarjeta(&app, "Una");
    let medio = (ZONA.0 + una.x + 60.0, ZONA.1 + una.y + 20.0);
    app.evento(WindowEvent::PointerMoved {
        position: LogicalPosition::new(rutina.0, rutina.1),
    });
    app.evento(WindowEvent::PointerPressed {
        position: LogicalPosition::new(rutina.0, rutina.1),
        button: PointerEventButton::Left,
    });
    for x in [10.0, 12.0] {
        app.evento(WindowEvent::PointerMoved {
            position: LogicalPosition::new(rutina.0 + x, rutina.1),
        });
    }
    // Lo que se lleva sigue al ratón desde el lateral.
    let lleva = || app.ventana.global::<Arrastre>().get_origen();
    let (antes, desde) = (lleva(), rutina.0 + 12.0);
    app.evento(WindowEvent::PointerMoved {
        position: LogicalPosition::new(medio.0, medio.1),
    });
    assert!((lleva().x - antes.x - (medio.0 - desde)).abs() < 3.0);
    assert!((lleva().y - antes.y - (medio.1 - rutina.1)).abs() < 3.0);
    assert!(tarjeta(&app, "Una").recibe);
    app.guardar("tareas-rutina-encima");
    soltar(&app, medio);
    let aviso = app.aviso().map(|(texto, _)| texto);
    assert_eq!(aviso.as_deref(), Some("Las rutinas no llevan subtareas"));
    assert!(!tarjeta(&app, "Una").recibe);
    app.pasar(Duration::from_secs(3));

    // En una columna no pasa nada, y lo que se resaltó al pasar se apaga.
    tomar(&app, rutina, medio);
    let hechas = columna(&app, Estado::Hecha.clave(), 400.0);
    app.evento(WindowEvent::PointerMoved {
        position: LogicalPosition::new(hechas.0, hechas.1),
    });
    assert!(!tarjeta(&app, "Una").recibe);
    soltar(&app, hechas);
    assert_eq!(app.aviso(), None);
    assert_eq!(elementos(&app).len(), 1);
}

#[test]
fn soltar_en_medio_de_otra_la_mete_dentro() {
    let (app, una, otra) = con_dos(1280);
    let otra_tarjeta = tarjeta(&app, "Otra");
    let medio = (
        ZONA.0 + otra_tarjeta.x + 60.0,
        ZONA.1 + otra_tarjeta.y + 20.0,
    );
    tomar(&app, asa(&tarjeta(&app, "Una")), medio);
    assert!(tarjeta(&app, "Otra").recibe);
    app.guardar("t-mete-prueba");
    soltar(&app, medio);
    assert!(!tarjeta(&app, "Otra").recibe);
    assert_eq!(leer(&app, una).padre, Some(otra));
    let dice = "“Una” quedó dentro de “Otra”".to_owned();
    assert_eq!(app.aviso(), Some((dice, "Deshacer".into())));
    app.ventana
        .global::<crate::DatosAviso>()
        .invoke_tocar_accion();
    assert_eq!(leer(&app, una).padre, None);
}

#[test]
fn escape_suelta_sin_mover_y_tocar_el_nombre_abre_la_ficha() {
    let (app, una, _) = con_dos(1280);
    let antes = leer(&app, una);
    let hechas = columna(&app, Estado::Hecha.clave(), 400.0);
    tomar(&app, asa(&tarjeta(&app, "Una")), hechas);
    assert!(app.ventana.global::<DatosTablero>().get_llevando());
    app.tecla(Key::Escape);
    assert!(!app.ventana.global::<DatosTablero>().get_llevando());
    soltar(&app, hechas);
    assert_eq!(leer(&app, una).estado, antes.estado);

    let suya = tarjeta(&app, "Una");
    app.tocar(ZONA.0 + suya.x + 20.0, ZONA.1 + suya.y + 18.0);
    let abierta = app.ventana.global::<DatosTareas>().get_abierta();
    assert_eq!(abierta, una.to_string());
}

#[test]
fn la_marca_termina_la_tarea() {
    let (app, una, _) = con_dos(1280);
    let suya = tarjeta(&app, "Una");
    app.tocar(ZONA.0 + suya.x + suya.ancho - 19.0, ZONA.1 + suya.y + 18.0);
    assert_eq!(leer(&app, una).estado, Estado::Hecha);
    assert_eq!(app.ventana.global::<DatosTareas>().get_abierta(), "");
}

#[test]
fn agregar_nace_con_lo_de_su_columna() {
    let (app, ..) = con_dos(1280);
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_elegir_grupo("friccion".into());
    app.pasar(Duration::from_millis(400));
    let columnas = app.ventana.global::<DatosTablero>().get_columnas();
    let dificil = columnas.iter().find(|c| c.nombre == "Difícil").unwrap();
    app.tocar(
        ZONA.0 + dificil.x + dificil.ancho / 2.0,
        ZONA.1 + dificil.agregar_y + 18.0,
    );
    escribir(&app, "Nueva");
    app.tecla(Key::Return);
    let creada = por_titulo(&app, "Nueva");
    assert_eq!(creada.friccion, Some(Friccion::Dificil));
    assert_eq!(creada.fecha, Fecha::Entrega(dia(0)));
    assert!(se_ve(&app, "Nueva"));
}

#[test]
fn el_rango_y_el_proyecto_filtran_y_proponen() {
    let app = con_tablero(1280, |almacen| {
        let ahora = crate::reloj::ahora();
        let (moon, _) = almacen.crear_proyecto("Moon", &ahora).unwrap();
        crear(almacen, "Ayer", Fecha::Entrega(dia(-1)));
        crear(almacen, "Suelta", Fecha::Sin);
        let detalles = Detalles {
            proyecto: Some(moon),
            ..Detalles::default()
        };
        almacen.crear_tarea("De Moon", detalles, &ahora).unwrap();
    });
    // Lo de ayer sigue en hoy, en rojo.
    assert!(tarjeta(&app, "Ayer").vencida);
    assert!(!se_ve(&app, "Suelta"));
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_elegir_rango("sin".into());
    app.pasar(Duration::from_millis(400));
    assert!(se_ve(&app, "Suelta") && se_ve(&app, "De Moon") && !se_ve(&app, "Ayer"));
    let moon = datos.get_proyectos().row_data(1).unwrap().id;
    datos.invoke_elegir_proyecto(moon);
    app.pasar(Duration::from_millis(400));
    assert!(!se_ve(&app, "Suelta") && se_ve(&app, "De Moon"));
    app.tocar(1240.0, 36.0);
    escribir(&app, "Otra");
    app.tecla(Key::Return);
    let otra = por_titulo(&app, "Otra");
    assert_eq!(
        (otra.proyecto, otra.fecha),
        (por_titulo(&app, "De Moon").proyecto, Fecha::Sin)
    );
}

fn semana(app: &App) -> NaiveDate {
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_ver("semana".into());
    app.pasar(Duration::from_millis(400));
    super::tareas_selector::lunes(dia(0))
}

#[test]
fn en_la_semana_se_cambia_el_dia_y_se_quita_la_fecha() {
    let (app, una, _) = con_dos(1280);
    let lunes = semana(&app);
    let otro = if dia(0) == lunes {
        lunes + chrono::Days::new(3)
    } else {
        lunes
    };
    let ahi = columna(&app, &otro.to_string(), 500.0);
    arrastrar(&app, asa(&tarjeta(&app, "Una")), ahi);
    assert_eq!(leer(&app, una).fecha, Fecha::Entrega(otro));
    assert!(app.aviso().unwrap().0.starts_with("Queda "));
    arrastrar(
        &app,
        asa(&tarjeta(&app, "Una")),
        (ZONA.0 + 80.0, ZONA.1 + 600.0),
    );
    assert_eq!(leer(&app, una).fecha, Fecha::Sin);
}

#[test]
fn una_barra_se_mueve_entera_por_el_dia_que_se_toma() {
    let mut id = None;
    let app = con_tablero(1280, |almacen| {
        let lunes = super::tareas_selector::lunes(dia(0));
        let fecha = Fecha::rango(lunes, lunes + chrono::Days::new(2));
        id = Some(crear(almacen, "Viaje", fecha));
    });
    let lunes = semana(&app);
    let suya = barra(&app, "Viaje");
    let toma = (ZONA.0 + suya.x + 10.0, ZONA.1 + suya.y + 12.0);
    let jueves = lunes + chrono::Days::new(3);
    arrastrar(&app, toma, columna(&app, &jueves.to_string(), 500.0));
    let fecha = leer(&app, id.unwrap()).fecha;
    assert_eq!(fecha, Fecha::rango(jueves, jueves + chrono::Days::new(2)));
}

#[test]
fn se_vuelve_a_semanas_pasadas_y_a_hoy() {
    let app = con_tablero(1280, |almacen| {
        let vieja = crear(almacen, "Vieja", Fecha::Entrega(dia(-7)));
        let mut ese_dia = crate::reloj::ahora();
        ese_dia.dia = dia(-7);
        ese_dia.utc -= chrono::TimeDelta::days(7);
        almacen
            .cambiar_estado(vieja, Estado::Hecha, &ese_dia)
            .unwrap();
    });
    semana(&app);
    assert!(!se_ve(&app, "Vieja"));
    let datos = app.ventana.global::<DatosTareas>();
    let actual = datos.get_periodo();
    datos.invoke_pasar(false);
    app.pasar(Duration::from_millis(400));
    assert!(se_ve(&app, "Vieja") && datos.get_movido());
    datos.invoke_volver_a_hoy();
    assert_eq!(datos.get_periodo(), actual);
}

#[test]
fn en_el_mes_se_mueve_y_el_dia_lleva_a_su_semana() {
    let (app, una, _) = con_dos(1280);
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_ver("mes".into());
    app.pasar(Duration::from_millis(400));
    let suya = barra(&app, "Una");
    let toma = (ZONA.0 + suya.x + 20.0, ZONA.1 + suya.y + 10.0);
    // Una semana después, en la fila de abajo.
    let abajo = (toma.0, toma.1 + 144.0);
    arrastrar(&app, toma, abajo);
    assert_eq!(leer(&app, una).fecha, Fecha::Entrega(dia(7)));
    let numero = (ZONA.0 + suya.x + 10.0, ZONA.1 + suya.y - 13.0 + 144.0);
    app.tocar(numero.0, numero.1);
    assert_eq!(datos.get_vista(), "semana");
    assert!(datos.get_movido() && se_ve(&app, "Una"));
}

/// El medio de una barra, en la ventana.
fn medio(barra: &BarraTareas) -> (f32, f32) {
    let (x, y) = (barra.x + barra.ancho / 2.0, barra.y + barra.alto / 2.0);
    (ZONA.0 + x, ZONA.1 + y)
}

#[test]
fn una_sin_fecha_con_subtareas_se_une_desde_el_tablero() {
    let app = con_parches(1280);
    app.ctx.ir(Seccion::Tareas, None);
    app.pasar(Duration::from_millis(400));
    assert!(!se_ve(&app, "Moon v0.1.0"));
    let datos = app.ventana.global::<DatosTareas>();
    app.guardar("sin-fecha-apagada");
    // La llave «Sin fecha», después de los dos menús.
    app.tocar(710.0, 39.0);
    assert!(datos.get_sin_fecha());
    app.pasar(Duration::from_millis(400));
    app.guardar("sin-fecha");
    let version = tarjeta(&app, "Moon v0.1.0");
    let en_medio = (
        ZONA.0 + version.x + 60.0,
        ZONA.1 + version.y + version_alto(&app) / 2.0,
    );
    tomar(&app, asa(&tarjeta(&app, "Parches")), en_medio);
    assert!(tarjeta(&app, "Moon v0.1.0").recibe);
    app.guardar("sin-fecha-mete");
    soltar(&app, en_medio);
    let parches = por_titulo(&app, "Parches");
    assert_eq!(parches.padre, Some(por_titulo(&app, "Moon v0.1.0").id));
    assert_eq!(tarjeta(&app, "Moon v0.1.0").cuenta, "1/3");

    // Al pasarla a otra columna toma la fecha de los días que se miran.
    let pendientes = columna(&app, Estado::Pendiente.clave(), 400.0);
    arrastrar(&app, asa(&tarjeta(&app, "Moon v0.1.0")), pendientes);
    let version = || por_titulo(&app, "Moon v0.1.0").fecha;
    assert_eq!(version(), Fecha::Entrega(dia(0)));
    assert_eq!(app.aviso().unwrap().0, "Queda para hoy");
    let libres = columna(&app, "sin-fecha", 400.0);
    arrastrar(&app, asa(&tarjeta(&app, "Moon v0.1.0")), libres);
    assert_eq!(version(), Fecha::Sin);
    // Con «Todas» ya se ven: la llave sobra.
    datos.invoke_elegir_rango("todas".into());
    assert!(!datos.get_puede_sin_fecha());
    let columnas = app.ventana.global::<DatosTablero>().get_columnas();
    assert_eq!(columnas.row_count(), 3);
}

/// Lo que mide una tarjeta con un solo dato debajo del nombre.
fn version_alto(app: &App) -> f32 {
    let datos = app.ventana.global::<DatosTablero>();
    let agregar = datos.get_columnas().row_data(0).unwrap().agregar_y;
    agregar - 4.0 - 1.0 - tarjeta(app, "Moon v0.1.0").y
}

#[test]
fn soltar_en_una_barra_de_la_semana_la_mete_dentro() {
    se_mete_en_la_barra("semana");
}

#[test]
fn soltar_en_una_barra_del_mes_la_mete_dentro() {
    se_mete_en_la_barra("mes");
}

fn se_mete_en_la_barra(vista: &str) {
    let app = con_tablero(1280, |almacen| {
        let lunes = super::tareas_selector::lunes(dia(0));
        let fecha = Fecha::rango(lunes, lunes + chrono::Days::new(4));
        crear(almacen, "Viaje", fecha);
        crear(almacen, "Una", Fecha::Entrega(dia(0)));
    });
    app.ventana.global::<DatosTareas>().invoke_ver(vista.into());
    app.pasar(Duration::from_millis(400));
    let desde = if vista == "semana" {
        asa(&tarjeta(&app, "Una"))
    } else {
        medio(&barra(&app, "Una"))
    };
    let viaje = medio(&barra(&app, "Viaje"));
    tomar(&app, desde, viaje);
    assert!(barra(&app, "Viaje").recibe);
    app.guardar(&format!("mete-barra-{vista}"));
    soltar(&app, viaje);
    assert!(!barra(&app, "Viaje").recibe);
    let suya = por_titulo(&app, "Una").padre;
    assert_eq!(suya, Some(por_titulo(&app, "Viaje").id));
}

#[test]
fn soltar_en_una_tarea_de_la_agenda_la_mete_dentro() {
    let (app, una, otra) = con_dos(640);
    let lunes = semana(&app);
    let hoy = (dia(0) - lunes).num_days() as usize;
    let datos = app.ventana.global::<DatosTablero>();
    let clave = |id: Id| format!("{id}@{}", dia(0));
    datos.invoke_tomar(clave(una).into(), 200.0, 200.0, 60.0, 26.0, 210.0, 210.0);
    // La segunda de la fila de hoy: después de los 89 de su nombre.
    let fila = 112.0 + 1.0 + hoy as f32 * 49.0;
    let recibe = || {
        let dias = datos.get_dias().row_data(hoy).unwrap();
        let suya = dias.tareas.iter().find(|b| b.id == otra.to_string());
        suya.unwrap().recibe
    };
    let puesta = (0..500).step_by(4).find(|x| {
        datos.invoke_mover(84.0 + 89.0 + *x as f32, fila + 24.0);
        recibe()
    });
    assert!(puesta.is_some(), "ninguna respondió");
    app.guardar("mete-barra-agenda");
    datos.invoke_soltar();
    app.pasar(Duration::from_millis(400));
    assert_eq!(leer(&app, una).padre, Some(otra));
}

#[test]
fn en_la_agenda_se_mueve_y_se_agrega() {
    let (app, una, _) = con_dos(640);
    let lunes = semana(&app);
    let datos = app.ventana.global::<DatosTablero>();
    let dias = datos.get_dias();
    assert_eq!(dias.row_count(), 8);
    let hoy = (dia(0) - lunes).num_days() as usize;
    assert_eq!(dias.row_data(hoy).unwrap().tareas.row_count(), 2);
    assert!(datos.invoke_agregar(lunes.to_string().into(), "Del lunes".into()));
    assert_eq!(por_titulo(&app, "Del lunes").fecha, Fecha::Entrega(lunes));
    // La última fila es la de sin fecha.
    let clave = format!("{una}@{}", dia(0));
    datos.invoke_tomar(clave.into(), 200.0, 200.0, 60.0, 26.0, 210.0, 210.0);
    datos.invoke_mover(200.0, 112.0 + 7.0 * 49.0 + 30.0);
    datos.invoke_soltar();
    app.pasar(Duration::from_millis(400));
    assert_eq!(leer(&app, una).fecha, Fecha::Sin);
}

#[test]
fn una_columna_larga_se_desplaza_con_la_rueda() {
    let app = con_tablero(1280, |almacen| {
        for i in 0..20 {
            crear(almacen, &format!("Tarea {i}"), Fecha::Entrega(dia(0)));
        }
    });
    let primera = app
        .ventana
        .global::<DatosTablero>()
        .get_tarjetas()
        .row_data(0)
        .unwrap();
    let position = LogicalPosition::new(ZONA.0 + primera.x + 30.0, ZONA.1 + 200.0);
    let rueda = |delta_y| WindowEvent::PointerScrolled {
        position,
        delta_x: 0.0,
        delta_y,
    };
    app.evento(rueda(-60.0));
    assert_eq!(tarjeta(&app, &primera.titulo).y, primera.y - 60.0);
    app.evento(rueda(500.0));
    assert_eq!(tarjeta(&app, &primera.titulo).y, primera.y);
    // El pie se desvanece mientras quede algo debajo, y al final no tapa nada.
    let sigue = || {
        let columnas = app.ventana.global::<DatosTablero>().get_columnas();
        columnas.row_data(0).unwrap().sigue
    };
    assert!(sigue() > 0.0);
    app.evento(rueda(-9000.0));
    assert_eq!(sigue(), 0.0);
    assert_eq!(elementos(&app).len(), 20);
}

#[test]
fn capturas_del_tablero() {
    for (ancho, nombre) in [(1280, "t"), (640, "t-media")] {
        let captura = std::thread::spawn(move || {
            let Some(app) = con_ejemplo(ancho) else {
                return;
            };
            app.ctx.ir(Seccion::Tareas, None);
            // Que acabe el latido.
            app.pasar(Duration::from_secs(5));
            app.guardar(&format!("{nombre}-tablero"));
            let medio = tarjeta(&app, "Barrer");
            let arriba = if ancho == 1280 { ZONA } else { (84.0, 112.0) };
            let en = |t: &TarjetaTareas, x, y| (arriba.0 + t.x + x, arriba.1 + t.y + y);
            let desde = en(&tarjeta(&app, "Comprar pan"), 20.0, 5.0);
            tomar(&app, desde, en(&medio, 60.0, 33.0));
            app.guardar(&format!("{nombre}-mete"));
            app.tecla(Key::Escape);
            soltar(&app, desde);
            app.tocar(
                if ancho == 1280 { 552.0 } else { 110.0 },
                if ancho == 1280 { 39.0 } else { 84.0 },
            );
            app.guardar(&format!("{nombre}-rango"));
            app.tecla(Key::Escape);
            let datos = app.ventana.global::<DatosTareas>();
            datos.invoke_elegir_rango("todas".into());
            for grupo in ["friccion", "proyecto"] {
                datos.invoke_elegir_grupo(grupo.into());
                app.pasar(Duration::from_secs(5));
                app.guardar(&format!("{nombre}-{grupo}"));
            }
            for vista in ["semana", "mes"] {
                datos.invoke_ver(vista.into());
                app.pasar(Duration::from_secs(5));
                app.guardar(&format!("{nombre}-{vista}"));
            }
            datos.invoke_ver("semana".into());
            datos.invoke_pasar(false);
            app.pasar(Duration::from_secs(5));
            app.guardar(&format!("{nombre}-pasada"));
        });
        captura.join().unwrap();
    }
}

#[test]
fn los_botones_del_encabezado_se_tocan_donde_se_ven() {
    let (app, ..) = con_dos(1280);
    let datos = app.ventana.global::<DatosTareas>();
    let tocar = |x| app.tocar(x, 39.0);
    // El menú de los días, y en él «Todas».
    tocar(552.0);
    app.tocar(570.0, 185.0);
    assert_eq!(datos.get_rango(), "Todas");
    // El de agrupar, y en él «Por proyecto».
    tocar(645.0);
    app.tocar(660.0, 151.0);
    assert_eq!(datos.get_grupo(), "Por proyecto");
    tocar(488.0);
    assert_eq!(datos.get_vista(), "mes");
    tocar(424.0);
    assert_eq!(datos.get_vista(), "semana");
    let actual = datos.get_periodo();
    tocar(687.0);
    assert!(datos.get_movido());
    // Pegado a «Hoy» y más allá no hay nada que tocar.
    tocar(764.0);
    assert!(datos.get_movido());
    tocar(730.0);
    assert_eq!(datos.get_periodo(), actual);
    tocar(539.0);
    assert_ne!(datos.get_periodo(), actual);
    tocar(730.0);
    tocar(728.0);
    assert!(!datos.get_con_rutinas());
    tocar(350.0);
    assert_eq!(datos.get_vista(), "tablero");
}

#[test]
fn el_nombre_de_un_proyecto_lleva_a_su_pantalla() {
    let app = con_tablero(1280, |almacen| {
        let ahora = crate::reloj::ahora();
        almacen.crear_proyecto("Moon", &ahora).unwrap();
    });
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_elegir_grupo("proyecto".into());
    app.pasar(Duration::from_millis(400));
    app.tocar(ZONA.0 + 30.0, ZONA.1 + 22.0);
    assert_eq!(app.seccion(), Seccion::Proyectos);
}

#[test]
fn al_llegar_con_una_tarea_se_abre_y_se_ve_en_el_tablero() {
    let mut id = None;
    let app = App::abrir(1280, |almacen| {
        id = Some(crear(almacen, "Lejana", Fecha::Entrega(dia(40))));
    });
    app.ctx.ir(Seccion::Tareas, id);
    app.pasar(Duration::from_millis(800));
    let datos = app.ventana.global::<DatosTareas>();
    assert_eq!(datos.get_abierta(), id.unwrap().to_string());
    assert!(se_ve(&app, "Lejana"));
}

/// Lo que se ve en Tareas: la vista, los filtros, los días y dónde está cada cosa.
fn mirada(app: &App) -> (Vec<String>, Vec<(String, f32, f32)>) {
    let datos = app.ventana.global::<DatosTareas>();
    let tablero = app.ventana.global::<DatosTablero>();
    let filtros = [
        datos.get_vista(),
        datos.get_rango(),
        datos.get_grupo(),
        datos.get_proyecto(),
        datos.get_periodo(),
    ];
    let mut dice: Vec<String> = filtros.map(Into::into).into();
    let banderas = [
        datos.get_sin_fecha(),
        datos.get_con_rutinas(),
        datos.get_movido(),
    ];
    dice.extend(banderas.map(|b| b.to_string()));
    let mut sitios: Vec<(String, f32, f32)> =
        vec![("desplazo".into(), 0.0, tablero.get_desplazo())];
    let columnas = tablero.get_columnas();
    sitios.extend(columnas.iter().map(|c| (c.clave.into(), c.x, c.agregar_y)));
    let tarjetas = tablero.get_tarjetas();
    let tarjetas = tarjetas.iter().filter(|t| !t.saliendo);
    sitios.extend(tarjetas.map(|t| (t.id.into(), t.x, t.y)));
    let barras = tablero.get_barras();
    sitios.extend(barras.iter().map(|b| (b.clave.into(), b.x, b.y)));
    sitios.sort_by(|a, b| a.0.cmp(&b.0));
    (dice, sitios)
}

/// Va de Tareas a la nota de una y vuelve, por la ficha y por el lateral.
fn ir_a_la_nota_y_volver(ancho: u32, preparar: impl Fn(&App)) {
    let mut ids = None;
    let app = con_tablero(ancho, |almacen| {
        let ahora = crate::reloj::ahora();
        let moon = almacen.crear_proyecto("Moon", &ahora).unwrap().0;
        for i in 0..120 {
            let fecha = match i % 3 {
                0 => Fecha::Sin,
                _ => Fecha::Entrega(dia(i % 7 + 7)),
            };
            let id = crear(almacen, &format!("Tarea {i}"), fecha);
            almacen.poner_proyecto(id, Some(moon), &ahora).unwrap();
            almacen.guardar_texto(id, "Con nota.", &ahora).unwrap();
            ids = Some((moon, id));
        }
        crear(almacen, "De otra parte", Fecha::Sin);
    });
    let (moon, id) = ids.unwrap();
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_elegir_proyecto(moon.to_string().into());
    preparar(&app);
    app.pasar(Duration::from_millis(800));
    let antes = mirada(&app);
    // El mes cabe entero: no se desplaza.
    if datos.get_vista() != "mes" {
        let movido = antes.1.iter().any(|(_, x, y)| *x < 0.0 || *y < 0.0);
        let desplazo = app.ventana.global::<DatosTablero>().get_desplazo();
        assert!(movido || desplazo > 0.0, "la prueba no desplazó nada");
    }

    let ficha = app.ventana.global::<crate::DatosFicha>();
    for por_la_ficha in [true, false] {
        datos.invoke_abrir(id.to_string().into());
        app.pasar(Duration::from_millis(400));
        ficha.invoke_abrir_nota();
        app.pasar(Duration::from_millis(800));
        assert_eq!(app.seccion(), Seccion::Notas);
        if por_la_ficha {
            let notas = app.ventana.global::<crate::DatosNotas>();
            notas.invoke_volver_a_ficha();
        } else {
            app.ctx.ir(Seccion::Tareas, None);
        }
        app.pasar(Duration::from_millis(800));
        assert_eq!(app.seccion(), Seccion::Tareas);
        assert_eq!(ficha.get_abierta(), por_la_ficha);
        assert_eq!(mirada(&app), antes, "con la ficha: {por_la_ficha}");
        ficha.invoke_cerrar();
        app.pasar(Duration::from_millis(400));
        assert_eq!(mirada(&app), antes);
    }
}

/// La rueda sobre un punto de la zona.
fn rueda(app: &App, (x, y): (f32, f32), (delta_x, delta_y): (f32, f32)) {
    app.evento(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(x, y),
        delta_x,
        delta_y,
    });
}

#[test]
fn de_una_nota_se_vuelve_al_tablero_como_estaba() {
    ir_a_la_nota_y_volver(1280, |app| {
        let datos = app.ventana.global::<DatosTareas>();
        datos.invoke_elegir_rango("todas".into());
        app.pasar(Duration::from_millis(400));
        rueda(
            app,
            columna(app, Estado::Pendiente.clave(), 300.0),
            (0.0, -330.0),
        );
    });
}

#[test]
fn de_una_nota_se_vuelve_al_tablero_angosto_como_estaba() {
    ir_a_la_nota_y_volver(640, |app| {
        let datos = app.ventana.global::<DatosTareas>();
        datos.invoke_elegir_rango("todas".into());
        app.pasar(Duration::from_millis(400));
        datos.invoke_elegir_grupo("friccion".into());
        app.pasar(Duration::from_millis(400));
        // La última columna, que es la que las tiene, no cabe sin correrlas.
        rueda(app, (300.0, 400.0), (-1000.0, 0.0));
        rueda(app, (560.0, 400.0), (0.0, -330.0));
        let columnas = app.ventana.global::<DatosTablero>().get_columnas();
        assert!(columnas.row_data(0).unwrap().x < 0.0);
    });
}

/// La semana, o la agenda si la ventana es angosta, muestra las tareas del día.
fn la_semana_no_queda_vacia(ancho: u32) {
    let (app, ..) = con_dos(ancho);
    semana(&app);
    app.pasar(Duration::from_millis(400));
    if ancho >= 1080 {
        assert!(se_ve(&app, "Una"));
        return;
    }
    let dias = app.ventana.global::<DatosTablero>().get_dias();
    let mut barras = dias
        .iter()
        .flat_map(|d| d.tareas.iter().collect::<Vec<_>>());
    assert!(barras.any(|b| b.texto == "Una"));
}

#[test]
fn a_1024_la_agenda_no_queda_vacia() {
    la_semana_no_queda_vacia(1024);
}

#[test]
fn a_1079_la_agenda_no_queda_vacia() {
    la_semana_no_queda_vacia(1079);
}

#[test]
fn a_1080_la_semana_no_queda_vacia() {
    la_semana_no_queda_vacia(1080);
}

#[test]
fn de_una_nota_se_vuelve_a_la_misma_semana() {
    ir_a_la_nota_y_volver(1280, |app| {
        semana(app);
        let datos = app.ventana.global::<DatosTareas>();
        datos.invoke_pasar(true);
        datos.invoke_alternar_rutinas();
        app.pasar(Duration::from_millis(800));
        // La columna de las que no tienen fecha.
        rueda(app, (ZONA.0 + 80.0, ZONA.1 + 300.0), (0.0, -200.0));
    });
}

#[test]
fn de_una_nota_se_vuelve_a_la_misma_agenda() {
    ir_a_la_nota_y_volver(640, |app| {
        semana(app);
        let datos = app.ventana.global::<DatosTareas>();
        datos.invoke_pasar(true);
        app.pasar(Duration::from_millis(800));
        rueda(app, (300.0, 400.0), (0.0, -120.0));
    });
}

#[test]
fn de_una_nota_se_vuelve_al_mismo_mes() {
    ir_a_la_nota_y_volver(1280, |app| {
        let datos = app.ventana.global::<DatosTareas>();
        datos.invoke_ver("mes".into());
        datos.invoke_pasar(true);
        app.pasar(Duration::from_millis(800));
    });
}

#[test]
fn lo_escrito_en_agregar_se_conserva_al_cambiar_de_vista() {
    let (app, ..) = con_dos(1280);
    let columnas = app.ventana.global::<DatosTablero>().get_columnas();
    let primera = columnas.row_data(0).unwrap();
    app.tocar(
        ZONA.0 + primera.x + primera.ancho / 2.0,
        ZONA.1 + primera.agregar_y + 18.0,
    );
    escribir(&app, "A medias");
    semana(&app);
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_ver("tablero".into());
    app.pasar(Duration::from_millis(400));
    let escrito = app.ventana.global::<DatosTablero>();
    assert_eq!(escrito.invoke_escrito(primera.clave.clone()), "A medias");
    let columnas = app.ventana.global::<DatosTablero>().get_columnas();
    let primera = columnas.row_data(0).unwrap();
    app.tocar(
        ZONA.0 + primera.x + primera.ancho / 2.0,
        ZONA.1 + primera.agregar_y + 18.0,
    );
    app.tecla(Key::Return);
    assert!(se_ve(&app, "A medias"));
}
