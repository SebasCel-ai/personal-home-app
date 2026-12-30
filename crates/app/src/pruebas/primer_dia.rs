//! La app recién instalada, sin nada guardado: lo primero que hace alguien, a
//! los dos anchos.

use std::time::Duration;

use nucleo::Estado;
use slint::{ComponentHandle, Model, platform::Key};

use super::App;
use crate::{DatosAviso, DatosHome, DatosProyectos, DatosRutinas, Navegacion, Seccion};

const SECCIONES: [(&str, Seccion); 6] = [
    ("home", Seccion::Home),
    ("tareas", Seccion::Tareas),
    ("proyectos", Seccion::Proyectos),
    ("notas", Seccion::Notas),
    ("rutinas", Seccion::Rutinas),
    ("ajustes", Seccion::Ajustes),
];

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        app.tecla(letra);
    }
}

fn recorrer(ancho: u32) {
    let app = App::abrir(ancho, |_| {});
    let angosta = ancho < 1080;
    // El botón ＋ de cada pantalla, y el campo grande de Home.
    let (mas, campo) = if angosta {
        ((604.0, 36.0), (200.0, 440.0))
    } else {
        ((1240.0, 39.0), (700.0, 364.0))
    };
    let foto = |nombre: &str| app.guardar(&format!("{nombre}-{ancho}"));
    let ir = |seccion| {
        app.ventana.global::<Navegacion>().invoke_ir(seccion);
        app.pasar(Duration::from_millis(400));
    };
    for (i, (nombre, seccion)) in SECCIONES.into_iter().enumerate() {
        let i = i as f32;
        if angosta {
            app.tocar(31.0, 84.0 + 40.0 * i);
        } else {
            app.tocar(110.0, 83.0 + 36.0 * i);
        }
        assert_eq!(app.seccion(), seccion);
        assert_eq!(app.aviso(), None);
        foto(&format!("1-vacia-{nombre}"));
    }

    // La primera tarea, desde Home.
    ir(Seccion::Home);
    app.tocar(campo.0, campo.1);
    escribir(&app, "Pagar el agua");
    app.tecla(Key::Return);
    let tareas = app.ctx.base(|a| a.elementos().unwrap());
    let [tarea] = &tareas[..] else {
        panic!("debería haber una: {tareas:?}")
    };
    assert_eq!(
        (&*tarea.titulo, tarea.estado),
        ("Pagar el agua", Estado::Proceso)
    );
    app.pasar(Duration::from_secs(1));
    foto("2-tarea-home");

    // La primera nota.
    ir(Seccion::Notas);
    app.tocar(mas.0, mas.1);
    foto("3-nota-nueva");
    escribir(&app, "Ideas");
    app.tecla(Key::Return);
    escribir(&app, "Una cosa");
    app.ctx.guardar();
    foto("3-nota-escrita");
    let notas = app.ctx.base(|a| a.elementos().unwrap());
    let nota = notas.iter().find(|e| e.es_nota).expect("no hay nota");
    assert_eq!((&*nota.titulo, &*nota.texto), ("Ideas", "Una cosa"));

    // El primer proyecto.
    ir(Seccion::Proyectos);
    app.tocar(mas.0, mas.1);
    foto("4-proyecto-nombre");
    escribir(&app, "Casa");
    app.tecla(Key::Return);
    escribir(&app, "Arreglos");
    app.ctx.guardar();
    foto("4-proyecto-pagina");
    let proyectos = app.ctx.base(|a| a.proyectos().unwrap());
    let suyo = &proyectos[0];
    assert_eq!((&*suyo.nombre, &*suyo.descripcion), ("Casa", "Arreglos"));
    app.ctx.ir(Seccion::Proyectos, None);
    app.pasar(Duration::from_millis(400));
    assert_eq!(
        app.ventana
            .global::<DatosProyectos>()
            .get_cajas()
            .row_count(),
        1
    );
    foto("4-proyectos");

    // La primera rutina.
    ir(Seccion::Rutinas);
    app.tocar(mas.0, mas.1);
    foto("5-rutina-menu");
    escribir(&app, "Leer");
    foto("5-rutina-nombre");
    app.ventana.global::<DatosRutinas>().invoke_crear();
    app.pasar(Duration::from_millis(400));
    foto("5-rutinas");
    assert_eq!(app.ctx.base(|a| a.rutinas().unwrap()).len(), 1);
    app.ventana.global::<DatosAviso>().set_visto(false);

    // Todo de nuevo, ya con algo.
    for (nombre, seccion) in SECCIONES {
        ir(seccion);
        foto(&format!("6-con-algo-{nombre}"));
    }
    ir(Seccion::Tareas);
    for vista in ["semana", "mes"] {
        app.ventana
            .global::<crate::DatosTareas>()
            .invoke_ver(vista.into());
        app.pasar(Duration::from_millis(400));
        foto(&format!("6-con-algo-{vista}"));
    }

    // Y terminar lo único que había.
    ir(Seccion::Home);
    app.ventana
        .global::<DatosHome>()
        .invoke_terminar(tarea.id.to_string().into());
    app.pasar(Duration::from_secs(1));
    assert_eq!(
        app.ctx.base(|a| a.elemento(tarea.id).unwrap()).estado,
        Estado::Hecha
    );
    foto("7-todo-hecho-home");
}

#[test]
fn el_primer_dia_a_todo_el_ancho() {
    recorrer(1280);
}

#[test]
fn el_primer_dia_a_media_pantalla() {
    recorrer(640);
}
