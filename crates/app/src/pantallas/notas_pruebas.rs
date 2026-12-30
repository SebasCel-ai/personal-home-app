//! Notas con ratón y teclado, en la ventana completa.

use std::time::Duration;

use nucleo::{Almacen, Detalles, Elemento, Estado, Id, elementos::reglas};
use slint::{
    ComponentHandle, LogicalPosition, Model,
    platform::{Key, PointerEventButton, WindowEvent},
};

use crate::{
    DatosAviso, DatosNotas, DatosSelector, FilaNotas, QueFilaNotas, Seccion,
    papeles::FICHA,
    pruebas::{App, copiar},
    reloj,
};

/// La mitad de la primera fila del árbol, a 1280.
const FILA: (f32, f32) = (330.0, 148.0);
const TITULO: (f32, f32) = (700.0, 123.0);
const PRENDE: (f32, f32) = (1184.0, 123.0);
const MAS: (f32, f32) = (1240.0, 39.0);
const NUEVA_CARPETA: (f32, f32) = (465.0, 104.0);

fn abrir(ancho: u32, llenar: impl FnOnce(&mut Almacen)) -> App {
    let app = App::abrir(ancho, llenar);
    app.ctx.ir(Seccion::Notas, None);
    app.pasar(Duration::from_millis(400));
    app
}

fn nota(almacen: &mut Almacen, titulo: &str, carpeta: Option<Id>) -> Id {
    let ahora = reloj::ahora();
    almacen.crear_nota(titulo, carpeta, None, &ahora).unwrap().0
}

fn carpeta(almacen: &mut Almacen, nombre: &str, en: Option<Id>) -> Id {
    almacen
        .crear_carpeta(nombre, en, &reloj::ahora())
        .unwrap()
        .0
}

fn datos(app: &App) -> DatosNotas<'_> {
    app.ventana.global::<DatosNotas>()
}

fn tocar(app: &App, (x, y): (f32, f32)) {
    app.tocar(x, y);
}

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        let text = slint::SharedString::from(letra);
        let ventana = app.ventana.window();
        ventana.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ventana.dispatch_event(WindowEvent::KeyReleased { text });
    }
}

fn con_control(app: &App, tecla: &str) {
    let text = slint::SharedString::from(Key::Control);
    app.evento(WindowEvent::KeyPressed { text: text.clone() });
    app.tecla(tecla);
    app.evento(WindowEvent::KeyReleased { text });
}

/// Los nombres de la lista, de arriba abajo.
fn lista(app: &App) -> Vec<String> {
    let nombre = |f: FilaNotas| match f.que {
        QueFilaNotas::Nombre => "…".into(),
        QueFilaNotas::Carpeta => format!("{}/", f.nombre),
        QueFilaNotas::Nota => f.nombre.into(),
    };
    let filas = datos(app).get_arbol().iter().collect::<Vec<_>>();
    let sueltas = datos(app).get_sueltas().iter().collect::<Vec<_>>();
    filas.into_iter().chain(sueltas).map(nombre).collect()
}

fn una(app: &App, titulo: &str) -> Elemento {
    let todas = app.ctx.leer(|almacen, _| almacen.elementos()).unwrap();
    let suya = todas.into_iter().find(|e| e.titulo == titulo);
    suya.unwrap_or_else(|| panic!("no está “{titulo}”"))
}

fn subtareas(app: &App, id: Id) -> Vec<(String, Estado)> {
    let todas = app.ctx.leer(|almacen, _| almacen.elementos()).unwrap();
    let suyas = reglas::subtareas(&todas, id).into_iter();
    suyas.map(|s| (s.titulo.clone(), s.estado)).collect()
}

fn arrastrar(app: &App, de: (f32, f32), a: (f32, f32)) {
    let button = PointerEventButton::Left;
    let en = |(x, y)| LogicalPosition::new(x, y);
    app.evento(WindowEvent::PointerMoved { position: en(de) });
    app.evento(WindowEvent::PointerPressed {
        position: en(de),
        button,
    });
    for parte in [0.3, 0.7, 1.0] {
        let punto = (de.0 + (a.0 - de.0) * parte, de.1 + (a.1 - de.1) * parte);
        app.evento(WindowEvent::PointerMoved {
            position: en(punto),
        });
    }
    app.guardar("notas-arrastrando");
    app.evento(WindowEvent::PointerReleased {
        position: en(a),
        button,
    });
}

fn aviso(app: &App) -> String {
    app.aviso().map(|(texto, _)| texto).unwrap_or_default()
}

fn deshacer(app: &App) {
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    app.pasar(Duration::from_millis(400));
}

#[test]
fn las_carpetas_nacen_se_renombran_y_se_borran() {
    let app = abrir(1280, |a| {
        nota(a, "Regalos", None);
    });
    assert_eq!(lista(&app), ["Regalos"]);
    tocar(&app, NUEVA_CARPETA);
    assert_eq!(lista(&app), ["…", "Regalos"]);
    escribir(&app, "Casa");
    app.guardar("notas-nombre");
    app.tecla(Key::Return);
    assert_eq!(lista(&app), ["Casa/", "Regalos"]);

    // Escape no la crea; con el nombre repetido se avisa.
    tocar(&app, NUEVA_CARPETA);
    escribir(&app, "Otra");
    app.tecla(Key::Escape);
    assert_eq!(lista(&app), ["Casa/", "Regalos"]);
    tocar(&app, NUEVA_CARPETA);
    escribir(&app, "casa");
    app.tecla(Key::Return);
    assert_eq!(lista(&app), ["Casa/", "Regalos"]);
    assert_eq!(aviso(&app), "Ya hay una carpeta con ese nombre");

    // El primer botón de la fila crea una nota ahí; el segundo, una carpeta.
    tocar(&app, (412.0, FILA.1));
    escribir(&app, "Pintar");
    assert_eq!(lista(&app), ["Casa/", "Pintar", "Regalos"]);
    tocar(&app, (436.0, FILA.1));
    escribir(&app, "Cocina");
    // Tocar otra cosa también la guarda.
    tocar(&app, TITULO);
    assert_eq!(lista(&app), ["Casa/", "Cocina/", "Pintar", "Regalos"]);

    // Un toque la cierra, otro la abre, y el doble cambia su nombre.
    tocar(&app, FILA);
    assert_eq!(lista(&app), ["Casa/", "Regalos"]);
    app.pasar(Duration::from_secs(1));
    let position = LogicalPosition::new(FILA.0, FILA.1);
    let button = PointerEventButton::Left;
    for _ in 0..2 {
        let ventana = app.ventana.window();
        ventana.dispatch_event(WindowEvent::PointerPressed { position, button });
        ventana.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    app.pasar(Duration::from_millis(400));
    assert_eq!(datos(&app).get_nombre(), "Casa");
    con_control(&app, "a");
    escribir(&app, "Hogar");
    app.tecla(Key::Return);
    assert_eq!(lista(&app), ["Hogar/", "Regalos"]);

    // El último botón la borra; lo de adentro sigue.
    tocar(&app, (460.0, FILA.1));
    assert_eq!(lista(&app), ["Cocina/", "Regalos", "Pintar"]);
    assert_eq!(aviso(&app), "Se borró la carpeta. Sus notas siguen aquí");
    deshacer(&app);
    assert_eq!(lista(&app), ["Hogar/", "Regalos"]);
}

#[test]
fn una_nota_se_arrastra_a_una_carpeta_y_afuera() {
    let app = abrir(1280, |a| {
        let casa = carpeta(a, "Casa", None);
        nota(a, "Primera", Some(casa));
        nota(a, "Regalos", None);
    });
    assert_eq!(lista(&app), ["Casa/", "Primera", "Regalos"]);
    let (primera, regalos) = ((330.0, 181.0), (330.0, 213.0));
    arrastrar(&app, regalos, FILA);
    assert_eq!(lista(&app), ["Casa/", "Primera", "Regalos"]);
    assert!(una(&app, "Regalos").carpeta.is_some());
    assert_eq!(aviso(&app), "Quedó en Casa");
    // En la misma no pasa nada.
    app.pasar(Duration::from_secs(7));
    arrastrar(&app, primera, FILA);
    assert_eq!(app.aviso(), None);

    // Debajo de todo queda fuera.
    arrastrar(&app, primera, (330.0, 240.0));
    assert!(una(&app, "Primera").carpeta.is_none());
    assert_eq!(aviso(&app), "Quedó fuera de la carpeta");
    deshacer(&app);
    assert!(una(&app, "Primera").carpeta.is_some());
}

#[test]
fn se_escribe_una_nota_nueva_sin_perder_nada() {
    let app = abrir(1280, |a| {
        nota(a, "Vieja", None);
    });
    tocar(&app, MAS);
    escribir(&app, "Ideas  de ");
    // La lista ya lo dice y guardar no toca lo que se escribe.
    assert_eq!(lista(&app), ["Vieja", "Ideas  de"]);
    app.pasar(Duration::from_secs(1));
    assert_eq!(datos(&app).get_titulo(), "Ideas  de ");
    escribir(&app, "enero");
    app.tecla(Key::Return);
    escribir(&app, "Uno");
    app.tecla(Key::Return);
    escribir(&app, "dos");
    // Cambiar de nota guarda sin esperar.
    tocar(&app, (330.0, 147.0));
    assert_eq!(datos(&app).get_titulo(), "Vieja");
    let ideas = una(
        &app,
        datos(&app)
            .get_sueltas()
            .row_data(1)
            .unwrap()
            .nombre
            .as_str(),
    );
    assert!(ideas.titulo.ends_with("de enero"));
    assert_eq!(ideas.texto, "Uno\ndos");

    // Con Ctrl+L la línea es una casilla.
    tocar(&app, (330.0, 179.0));
    tocar(&app, TITULO);
    app.tecla(Key::Return);
    con_control(&app, "l");
    app.ventana.invoke_cerrando();
    let texto = app.ctx.base(|a| a.elemento(ideas.id).unwrap().texto);
    assert_eq!(texto, "- [ ] Uno\ndos");

    // Una que no se llegó a escribir no se conserva.
    tocar(&app, MAS);
    assert_eq!(lista(&app).last().unwrap(), "Sin título");
    app.ctx.ir(Seccion::Tareas, None);
    app.ctx.ir(Seccion::Notas, None);
    assert_eq!(lista(&app).len(), 2);
}

const DE_OBSIDIAN: &str = "---\ntags: [js, repaso]\n---\n\n# Event loop  \n\n> [!note] Ojo\n> Una cosa a la vez\n\n- [ ] leer [[Promesas|esto]]\n\t- [x] con tabulador\n    - cuatro espacios\n* asterisco\n1) uno\n\n```js\nconst a = `x`;\t// y\n\n```\n\n| a | b |\n|:--|--:|\n| 1 | ==2== |\n\n![[imagen.png]] ~~no~~ **sí** _tal vez_ $x^2$ %%oculto%%\n\n\n#etiqueta 🌙 ñandú\u{a0}fin\n";

#[test]
fn lo_pegado_de_obsidian_queda_identico() {
    let app = abrir(1280, |a| {
        nota(a, "Pegada", None);
    });
    copiar(DE_OBSIDIAN);
    tocar(&app, TITULO);
    app.tecla(Key::Return);
    con_control(&app, "v");
    // Cerrar justo después.
    app.ventana.invoke_cerrando();
    let id = una(&app, "Pegada").id;
    assert_eq!(app.ctx.base(|a| a.elemento(id).unwrap().texto), DE_OBSIDIAN);
    app.guardar("notas-obsidian");

    // Volver a abrirla no lo cambia.
    app.ctx.ir(Seccion::Home, None);
    app.ctx.ir(Seccion::Notas, None);
    app.pasar(Duration::from_secs(1));
    assert_eq!(una(&app, "Pegada").texto, DE_OBSIDIAN);
}

#[test]
fn una_nota_larga_se_guarda_entera() {
    let app = abrir(1280, |a| {
        nota(a, "Larga", None);
    });
    let larga: String = (0..3000)
        .map(|i| format!("## Título {i}\n- [ ] casilla **{i}** con algo más de texto\n"))
        .collect();
    copiar(&larga);
    tocar(&app, TITULO);
    app.tecla(Key::Return);
    con_control(&app, "v");
    let antes = std::time::Instant::now();
    for _ in 0..10 {
        escribir(&app, "x");
    }
    println!("10 letras en 6000 líneas: {:?}", antes.elapsed());
    app.ventana.invoke_cerrando();
    let id = una(&app, "Larga").id;
    let texto = app.ctx.base(|a| a.elemento(id).unwrap().texto);
    assert_eq!(texto, format!("{larga}xxxxxxxxxx"));
}

#[test]
fn se_busca_con_ctrl_k() {
    let app = abrir(1280, |a| {
        let ahora = reloj::ahora();
        nota(a, "Uno", None);
        let dos = nota(a, "Dos", None);
        a.guardar_texto(dos, "el café de siempre", &ahora).unwrap();
    });
    tocar(&app, TITULO);
    con_control(&app, "k");
    escribir(&app, "CAFE");
    app.pasar(Duration::from_millis(200));
    let halladas = datos(&app).get_halladas();
    assert_eq!(halladas.row_count(), 1);
    assert_eq!(halladas.row_data(0).unwrap().nombre, "Dos");
    app.guardar("notas-buscando");
    app.tecla(Key::Escape);
    assert!(!datos(&app).get_buscando());
    // Se dejó de escribir ahí.
    escribir(&app, "nada");
    assert_eq!(datos(&app).get_busca(), "");

    con_control(&app, "k");
    escribir(&app, "nohay");
    app.pasar(Duration::from_millis(200));
    assert!(datos(&app).get_buscando());
    assert_eq!(datos(&app).get_halladas().row_count(), 0);
    app.guardar("notas-sin-hallar");
    app.tecla(Key::Escape);
    con_control(&app, "k");
    // Enter no espera a que se busque.
    escribir(&app, "cafe");
    app.tecla(Key::Return);
    assert_eq!(datos(&app).get_titulo(), "Dos");
    assert_eq!(datos(&app).get_busca(), "");
}

#[test]
fn el_icono_la_vuelve_tarea_y_de_vuelta() {
    let app = abrir(1280, |a| {
        let id = nota(a, "Mudanza", None);
        let texto = "- [ ] cajas\n- [x] camión";
        a.guardar_texto(id, texto, &reloj::ahora()).unwrap();
        a.crear_proyecto("Casa nueva", &reloj::ahora()).unwrap();
    });
    let id = una(&app, "Mudanza").id;
    tocar(&app, PRENDE);
    assert!(datos(&app).get_volviendo());
    // El mismo ícono la cierra, y también Escape o tocar fuera.
    tocar(&app, PRENDE);
    assert!(!datos(&app).get_volviendo());
    tocar(&app, PRENDE);
    app.tecla(Key::Escape);
    assert!(!datos(&app).get_volviendo());
    tocar(&app, PRENDE);
    tocar(&app, (600.0, 700.0));
    assert!(!datos(&app).get_volviendo());

    // Con proyecto y fricción.
    tocar(&app, PRENDE);
    tocar(&app, (919.0, 181.0));
    assert_eq!(
        app.ventana.global::<DatosSelector>().get_campo(),
        "proyecto"
    );
    app.guardar("notas-volver-proyecto");
    tocar(&app, (950.0, 225.0));
    assert!(datos(&app).get_volviendo());
    app.guardar("notas-volver-elegido");
    tocar(&app, (1126.0, 233.0));
    let tarea = una(&app, "Mudanza");
    assert!(!tarea.es_nota && tarea.proyecto.is_some());
    assert_eq!(aviso(&app), "Ya es una tarea, sin fecha");
    let suyas = |a, b| vec![("cajas".to_owned(), a), ("camión".to_owned(), b)];
    assert_eq!(subtareas(&app, id), suyas(Estado::Pendiente, Estado::Hecha));

    // La casilla del texto y la subtarea cambian juntas.
    tocar(&app, (569.0, 215.0));
    assert_eq!(subtareas(&app, id), suyas(Estado::Hecha, Estado::Hecha));
    assert_eq!(una(&app, "Mudanza").texto, "- [x] cajas\n- [x] camión");

    // Al apagarlo no se pierde nada.
    tocar(&app, PRENDE);
    let nota = una(&app, "Mudanza");
    assert!(nota.es_nota && nota.proyecto.is_some());
    assert_eq!(aviso(&app), "Ahora es solo una nota");
    deshacer(&app);
    assert!(!una(&app, "Mudanza").es_nota);
    assert_eq!(subtareas(&app, id).len(), 2);
}

#[test]
fn la_carpeta_se_elige_en_la_nota() {
    let app = abrir(1280, |a| {
        carpeta(a, "Casa", None);
        nota(a, "Suelta", None);
    });
    let pastilla = (600.0, 166.0);
    tocar(&app, pastilla);
    assert!(datos(&app).get_menu_carpeta());
    app.guardar("notas-menu-carpeta");
    tocar(&app, pastilla);
    assert!(!datos(&app).get_menu_carpeta());
    tocar(&app, pastilla);
    tocar(&app, (650.0, 205.0));
    assert_eq!(datos(&app).get_carpeta(), "Casa");
    assert!(una(&app, "Suelta").carpeta.is_some());

    tocar(&app, pastilla);
    tocar(&app, (650.0, 273.0));
    escribir(&app, "Trabajo");
    app.tecla(Key::Return);
    assert_eq!(datos(&app).get_carpeta(), "Trabajo");
    assert_eq!(lista(&app), ["Casa/", "Trabajo/", "Suelta"]);
}

#[test]
fn borrar_deja_la_hoja_vacia_y_se_deshace() {
    let app = abrir(1280, |a| {
        nota(a, "Una", None);
        nota(a, "Otra", None);
    });
    tocar(&app, (1147.0, 123.0));
    assert_eq!(lista(&app), ["Otra"]);
    assert_eq!(datos(&app).get_abierta(), "");
    assert_eq!(aviso(&app), "Se borró");
    app.guardar("notas-sin-abierta");
    escribir(&app, "nada");
    deshacer(&app);
    assert_eq!(lista(&app), ["Una", "Otra"]);
    assert_eq!(una(&app, "Una").texto, "");
}

#[test]
fn angosta_alterna_la_lista_y_la_nota() {
    let app = abrir(640, |a| {
        nota(a, "Uno", None);
        nota(a, "Dos", None);
    });
    // La flecha lleva a la lista; tocar una, a la nota.
    assert!(!datos(&app).get_viendo_lista());
    tocar(&app, (115.0, 123.0));
    assert!(datos(&app).get_viendo_lista());
    tocar(&app, (200.0, 179.0));
    assert!(!datos(&app).get_viendo_lista());
    assert_eq!(datos(&app).get_titulo(), "Dos");
    con_control(&app, "k");
    assert!(datos(&app).get_viendo_lista());
    escribir(&app, "uno");
    app.tecla(Key::Return);
    assert!(!datos(&app).get_viendo_lista());
    assert_eq!(datos(&app).get_titulo(), "Uno");
    tocar(&app, (600.0, 39.0));
    escribir(&app, "Nueva");
    assert!(una(&app, "Nueva").es_nota);
}

#[test]
fn el_indice_lleva_a_cada_titulo() {
    let app = abrir(1280, |a| {
        let ahora = reloj::ahora();
        let id = nota(a, "Con títulos", None);
        let relleno = "una línea\n".repeat(30);
        let texto = format!("# **Uno**\n{relleno}## Dos\n{relleno}### `Tres`\n{relleno}");
        a.guardar_texto(id, &texto, &ahora).unwrap();
        let corta = nota(a, "Con dos", None);
        a.guardar_texto(corta, "# Uno\n## Dos", &ahora).unwrap();
        a.crear_tarea("Tarea", Detalles::default(), &ahora).unwrap();
    });
    let indice = datos(&app).get_indice();
    let nombres: Vec<_> = indice.iter().map(|t| t.nombre.to_string()).collect();
    assert_eq!(nombres, ["Uno", "Dos", "Tres"]);
    let hoja = app.ventana.global::<crate::Editores>().get_hojas();
    let primera = || hoja.row_data(FICHA).unwrap().letras.row_data(0).unwrap().y;
    let antes = primera();
    let position = LogicalPosition::new(1237.0, 451.0);
    app.evento(WindowEvent::PointerMoved { position });
    app.guardar("notas-indice");
    tocar(&app, (1237.0, 477.0));
    app.pasar(Duration::from_millis(600));
    app.guardar("notas-en-titulo");
    assert!(primera() > antes);
    tocar(&app, (330.0, 179.0));
    assert_eq!(indice.row_count(), 0);
}

/// `cargo test -p moon medir_muchas -- --ignored --nocapture`
#[test]
#[ignore = "mide, no comprueba"]
fn medir_muchas_notas() {
    let app = abrir(1280, |a| {
        let casa = carpeta(a, "Casa", None);
        let texto = "Una línea de una nota cualquiera, con **algo** de texto.\n".repeat(80);
        for i in 0..2000 {
            let id = nota(a, &format!("Nota {i}"), (i % 2 == 0).then_some(casa));
            a.guardar_texto(id, &texto, &reloj::ahora()).unwrap();
        }
    });
    let medir = |que: &str, accion: &dyn Fn()| {
        let antes = std::time::Instant::now();
        for _ in 0..5 {
            accion();
        }
        println!("{que}: {:?}", antes.elapsed() / 5);
    };
    medir("refrescar todo", &|| app.ctx.refrescar());
    medir("buscar", &|| {
        datos(&app).set_busca("cualquiera".into());
        datos(&app).invoke_buscar();
        app.pasar(Duration::from_millis(200));
    });
    datos(&app).set_busca("".into());
    datos(&app).invoke_buscar();
    tocar(&app, TITULO);
    medir("una letra del título", &|| escribir(&app, "a"));
    app.tecla(Key::Return);
    medir("una letra del texto", &|| escribir(&app, "a"));
    medir("guardar", &|| {
        escribir(&app, "a");
        app.ventana.invoke_cerrando();
    });
}
