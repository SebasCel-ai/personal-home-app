//! Lo que se escribe no se pierde ni pisa los demás cambios.

use std::{cell::Cell, rc::Rc, time::Duration};

use nucleo::{Elemento, Error, Estado, Id, elementos::reglas};
use slint::ComponentHandle;

use super::App;
use crate::{
    DatosFicha, DatosNotas, DatosProyectos, DatosRutinas, DatosTareas, Editores, Seccion,
    contexto::Escrito, papeles::FICHA, reloj,
};

/// Con una tarea abierta en la ficha.
fn con_ficha(texto: &str) -> (App, Id) {
    let mut id = None;
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let (nueva, _) = almacen
            .crear_tarea("Mercado", Default::default(), &ahora)
            .unwrap();
        almacen.guardar_texto(nueva, texto, &ahora).unwrap();
        id = Some(nueva);
    });
    let id = id.unwrap();
    app.ventana
        .global::<DatosTareas>()
        .invoke_abrir(id.to_string().into());
    app.pasar(Duration::from_millis(400));
    (app, id)
}

/// Como si se tecleara de golpe: no pasa el tiempo.
fn escribir(app: &App, texto: &str) {
    app.ventana
        .global::<Editores>()
        .invoke_recibir(FICHA as i32, texto.into());
}

/// Sin que guardar se adelante a la lectura, como haría `ctx.leer`.
fn en_la_base(app: &App, id: Id) -> Elemento {
    app.ctx.base(|almacen| almacen.elemento(id).unwrap())
}

fn subtareas(app: &App, id: Id) -> Vec<Elemento> {
    let todas = app.ctx.base(|almacen| almacen.elementos().unwrap());
    reglas::subtareas(&todas, id).into_iter().cloned().collect()
}

#[test]
fn guarda_poco_despues_de_dejar_de_escribir() {
    let (app, id) = con_ficha("");
    escribir(&app, "a");
    assert_eq!(en_la_base(&app, id).texto, "");
    app.pasar(Duration::from_millis(500));
    assert_eq!(en_la_base(&app, id).texto, "a");

    // Sin dejar de escribir también se guarda.
    for _ in 0..12 {
        escribir(&app, "b");
        app.pasar(Duration::from_millis(200));
    }
    assert!(en_la_base(&app, id).texto.starts_with("abbbbbb"));
}

#[test]
fn cerrar_y_cambiar_de_pantalla_guardan_sin_esperar() {
    let (app, id) = con_ficha("");
    escribir(&app, "uno ");
    app.ventana.invoke_cerrando();
    assert_eq!(en_la_base(&app, id).texto, "uno ");
    escribir(&app, "dos");
    app.ctx.ir(Seccion::Home, None);
    assert_eq!(en_la_base(&app, id).texto, "uno dos");
}

/// Lo que solo se guarda al dejar el campo.
#[test]
fn cerrar_sin_salir_del_campo_tambien_lo_guarda() {
    let mut id = None;
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let todos = nucleo::DiasSemana::TODOS;
        id = Some(almacen.crear_rutina("Leer", todos, None, &ahora).unwrap().0);
    });
    let rutina = || app.ctx.base(|almacen| almacen.rutinas().unwrap().remove(0));

    // La hora de una rutina, con el nombre recién cambiado.
    app.ctx.ir(Seccion::Rutinas, id);
    let datos = app.ventana.global::<DatosRutinas>();
    datos.invoke_titular("Leer más".into());
    datos.invoke_poner_hora();
    for tecla in "0730".chars() {
        assert!(datos.invoke_tecla_hora(tecla.to_string().into()));
    }
    assert_eq!(rutina().hora, None);
    assert!(app.ctx.puede_cerrar());
    assert_eq!(rutina().hora, chrono::NaiveTime::from_hms_opt(7, 30, 0));
    assert_eq!(rutina().nombre, "Leer más");

    // El nombre de una carpeta.
    app.ctx.ir(Seccion::Notas, None);
    let datos = app.ventana.global::<DatosNotas>();
    datos.invoke_nueva_carpeta("".into());
    datos.set_nombre("Ideas".into());
    assert!(app.ctx.puede_cerrar());
    let carpetas = app.ctx.base(|almacen| almacen.carpetas().unwrap());
    assert_eq!(carpetas[0].nombre, "Ideas");

    // El de un proyecto nuevo, y el de uno que ya estaba con su descripción.
    app.ctx.ir(Seccion::Proyectos, None);
    let datos = app.ventana.global::<DatosProyectos>();
    datos.invoke_nuevo();
    datos.set_nombre_nuevo("Moon".into());
    assert!(app.ctx.puede_cerrar());
    let proyecto = || {
        app.ctx
            .base(|almacen| almacen.proyectos().unwrap().remove(0))
    };
    assert_eq!(proyecto().nombre, "Moon");
    app.ctx.ir(Seccion::Proyectos, Some(proyecto().id));
    datos.invoke_titular("Moon 2".into());
    datos.invoke_describir("La app".into());
    assert!(app.ctx.puede_cerrar());
    let suyo = proyecto();
    assert_eq!((&*suyo.nombre, &*suyo.descripcion), ("Moon 2", "La app"));
}

#[test]
fn marcar_y_deshacer_no_pisan_lo_escrito() {
    let (app, id) = con_ficha("Lista\n- [ ] pan\n- [ ] leche");
    escribir(&app, "Hoy ");
    let pan = subtareas(&app, id)[0].id;
    app.ventana
        .global::<DatosFicha>()
        .invoke_marcar_subtarea(pan.to_string().into());
    let marcado = "Hoy Lista\n- [x] pan\n- [ ] leche";
    assert_eq!(en_la_base(&app, id).texto, marcado);
    assert_eq!(subtareas(&app, id)[0].estado, Estado::Hecha);

    let cambio = app
        .ctx
        .cambiar(|almacen, ahora| almacen.cambiar_estado(id, Estado::Hecha, ahora));
    app.ctx.avisar_deshacer("Hecha", cambio.unwrap().1);
    escribir(&app, "y mañana ");
    app.ctx.tocar_accion();
    let queda = "Hoy y mañana Lista\n- [x] pan\n- [ ] leche";
    assert_eq!(en_la_base(&app, id).texto, queda);
    app.pasar(Duration::from_secs(3));
    assert_eq!(en_la_base(&app, id).texto, queda);
    assert_eq!(en_la_base(&app, id).estado, Estado::Pendiente);
}

#[test]
fn si_no_se_puede_guardar_se_conserva_y_se_dice() {
    let (app, id) = con_ficha("");
    let falla = Rc::new(Cell::new(true));
    let f = falla.clone();
    app.ctx.escribir(
        id,
        Escrito::Titulo,
        "Mercado del lunes".into(),
        move |almacen, titulo, ahora| {
            if f.get() {
                return Err(Error::Invalido("Disco lleno".into()));
            }
            almacen.renombrar(id, titulo, ahora).map(drop)
        },
    );
    app.pasar(Duration::from_millis(500));
    let (aviso, _) = app.aviso().unwrap();
    assert!(aviso.contains("No se guardó") && aviso.contains("Disco lleno"));
    let escrito = app.ctx.sin_guardar(id, Escrito::Titulo);
    assert_eq!(escrito.as_deref(), Some("Mercado del lunes"));

    // Ningún otro cambio se le adelanta, y cerrar pide insistir.
    let otro = app.ctx.cambiar(|almacen, ahora| almacen.borrar(id, ahora));
    assert!(otro.is_none());
    assert!(!app.ctx.puede_cerrar());
    assert!(app.aviso().unwrap().0.contains("Cierra otra vez"));
    assert!(app.ctx.puede_cerrar());

    // Lo reintenta solo.
    falla.set(false);
    app.pasar(Duration::from_secs(6));
    assert_eq!(en_la_base(&app, id).titulo, "Mercado del lunes");
    assert_eq!(app.ctx.sin_guardar(id, Escrito::Titulo), None);
}
