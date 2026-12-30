//! Tareas con ratón y teclado, en la ventana completa.

use nucleo::{Elemento, Fecha, Friccion};
use slint::{ComponentHandle, Model, platform::Key};

use crate::{
    DatosNueva, DatosSelector, PropuestaTarea, Seccion, VentanaPrincipal, pruebas::App, reloj,
};

/// Dónde está el botón ＋ a 1280.
const MAS: (f32, f32) = (1240.0, 36.0);

fn elementos(app: &App) -> Vec<Elemento> {
    app.ctx.leer(|almacen, _| almacen.elementos()).unwrap()
}

fn abierta(ventana: &VentanaPrincipal) -> bool {
    ventana.global::<DatosNueva>().get_abierta()
}

fn campo(ventana: &VentanaPrincipal) -> String {
    ventana.global::<DatosSelector>().get_campo().into()
}

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        app.tecla(letra);
    }
}

fn con_nueva(ancho: u32) -> App {
    let app = App::abrir(ancho, |almacen| {
        let ahora = reloj::ahora();
        almacen.crear_proyecto("Moon", &ahora).unwrap();
    });
    app.ctx.ir(Seccion::Tareas, None);
    app.tocar(ancho as f32 - 40.0, MAS.1);
    assert!(abierta(&app.ventana));
    app
}

#[test]
fn se_crea_una_tarea_con_todo_desde_la_ventanita() {
    let app = con_nueva(1280);
    // El cursor ya está en el nombre.
    escribir(&app, "Pagar el agua");
    app.tocar(880.0, 144.0);
    assert_eq!(campo(&app.ventana), "proyecto");
    app.guardar("nueva-proyecto");
    app.tocar(900.0, 189.0);
    assert_eq!(campo(&app.ventana), "");
    app.tocar(965.0, 144.0);
    assert_eq!(campo(&app.ventana), "friccion");
    app.guardar("nueva-friccion");
    app.tocar(900.0, 257.0);
    app.guardar("nueva-llena");
    app.tecla(Key::Escape);
    assert!(!abierta(&app.ventana));

    // Escape no la creó; con Enter sí.
    assert!(elementos(&app).is_empty());
    app.tocar(MAS.0, MAS.1);
    escribir(&app, "Pagar el agua");
    app.tecla(Key::Return);
    assert!(!abierta(&app.ventana));
    let creada = &elementos(&app)[0];
    assert_eq!(creada.titulo, "Pagar el agua");
    assert_eq!(creada.fecha, Fecha::Entrega(reloj::ahora().dia));
}

#[test]
fn lo_elegido_en_los_menus_queda_en_la_tarea() {
    let app = con_nueva(640);
    let datos = app.ventana.global::<DatosSelector>();
    escribir(&app, "Leer");
    datos.invoke_abrir("nueva".into(), "friccion".into());
    datos.invoke_elegir("3".into());
    datos.invoke_abrir("nueva".into(), "proyecto".into());
    // Si ya hay uno con ese nombre, usa ese.
    datos.invoke_crear_proyecto("moon".into());
    datos.invoke_abrir("nueva".into(), "fecha".into());
    datos.invoke_poner_varios(true);
    let dia = |i| datos.get_dias().row_data(i).unwrap().dia;
    datos.invoke_tocar_dia(dia(9));
    assert_eq!(datos.get_pista(), "Ahora el último");
    // Al revés también es un rango.
    datos.invoke_tocar_dia(dia(7));
    app.ventana.global::<DatosNueva>().invoke_crear(false);
    let creada = &elementos(&app)[0];
    assert_eq!(creada.friccion, Some(Friccion::Dificil));
    assert!(creada.proyecto.is_some());
    let (inicio, fin) = (dia(7).parse().unwrap(), dia(9).parse().unwrap());
    assert_eq!(creada.fecha, Fecha::rango(inicio, fin));
}

#[test]
fn la_hora_se_escribe_en_el_menu_de_fecha() {
    let app = con_nueva(1280);
    let datos = app.ventana.global::<DatosSelector>();
    escribir(&app, "Dentista");
    datos.invoke_abrir("nueva".into(), "fecha".into());
    datos.invoke_elegir_rapida("quitar".into());
    datos.invoke_abrir("nueva".into(), "fecha".into());
    app.pasar(std::time::Duration::from_millis(400));
    app.guardar("nueva-fecha");
    app.tocar(880.0, 518.0);
    escribir(&app, "1630");
    app.guardar("nueva-hora");
    assert_eq!(
        (datos.get_hora(), datos.get_minuto()),
        ("16".into(), "30".into())
    );
    // Sigue abierto: escribir la hora no lo cierra.
    assert_eq!(campo(&app.ventana), "fecha");
    app.tecla(Key::Escape);
    assert!(abierta(&app.ventana));
    app.ventana.global::<DatosNueva>().invoke_crear(false);
    let creada = &elementos(&app)[0];
    assert_eq!(creada.fecha, Fecha::Entrega(reloj::ahora().dia));
    assert_eq!(creada.hora, chrono::NaiveTime::from_hms_opt(16, 30, 0));
}

#[test]
fn tocar_fuera_cierra_y_el_toque_llega_a_lo_de_abajo() {
    let app = con_nueva(1280);
    // Vacía, el toque la cierra y además cambia de pantalla.
    app.tocar(110.0, 155.0);
    assert!(!abierta(&app.ventana));
    assert_eq!(app.seccion(), Seccion::Proyectos);

    // Con algo escrito solo se cierra el menú.
    let datos = app.ventana.global::<DatosNueva>();
    datos.invoke_abrir(PropuestaTarea {
        nombre: "Algo".into(),
        ..Default::default()
    });
    app.pasar(std::time::Duration::from_millis(400));
    app.tocar(880.0, 144.0);
    assert_eq!(campo(&app.ventana), "proyecto");
    app.tocar(110.0, 119.0);
    assert_eq!(campo(&app.ventana), "");
    assert!(abierta(&app.ventana));
    assert_eq!(app.seccion(), Seccion::Tareas);
    // El botón ＋ también la cierra.
    app.tocar(MAS.0, MAS.1);
    assert!(!abierta(&app.ventana));
}

#[test]
fn sin_nombre_no_se_crea() {
    let app = con_nueva(1280);
    escribir(&app, "  ");
    app.tecla(Key::Return);
    assert!(abierta(&app.ventana));
    assert!(elementos(&app).is_empty());
}
