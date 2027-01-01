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

/// La cabecera del pie de subtareas, plegado, a 1280.
const PIE: (f32, f32) = (640.0, 795.0);
const AMPLIAR: (f32, f32) = (1169.0, 123.0);

/// La mitad de la primera fila del árbol, a 1280.
const FILA: (f32, f32) = (330.0, 148.0);
const TITULO: (f32, f32) = (700.0, 123.0);
const PRENDE: (f32, f32) = (1211.0, 123.0);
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
        QueFilaNotas::Proyecto => format!("{}*", f.nombre),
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
    tocar(&app, (946.0, 181.0));
    assert_eq!(
        app.ventana.global::<DatosSelector>().get_campo(),
        "proyecto"
    );
    app.guardar("notas-volver-proyecto");
    tocar(&app, (977.0, 225.0));
    assert!(datos(&app).get_volviendo());
    app.guardar("notas-volver-elegido");
    tocar(&app, (1153.0, 233.0));
    let tarea = una(&app, "Mudanza");
    assert!(!tarea.es_nota && tarea.proyecto.is_some());
    assert_eq!(aviso(&app), "Ya es una tarea con 2 subtareas, sin fecha");
    let suyas = |a, b| vec![("cajas".to_owned(), a), ("camión".to_owned(), b)];
    assert_eq!(subtareas(&app, id), suyas(Estado::Pendiente, Estado::Hecha));

    // La casilla del texto y la subtarea cambian juntas.
    tocar(&app, (542.0, 215.0));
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
    // «+ Carpeta» va después de la fecha; la elegida, de primera.
    let pastilla = (711.0, 166.0);
    tocar(&app, pastilla);
    assert!(datos(&app).get_menu_carpeta());
    app.guardar("notas-menu-carpeta");
    tocar(&app, pastilla);
    assert!(!datos(&app).get_menu_carpeta());
    tocar(&app, pastilla);
    tocar(&app, (750.0, 205.0));
    assert_eq!(datos(&app).get_carpeta(), "Casa");
    assert!(una(&app, "Suelta").carpeta.is_some());

    tocar(&app, (575.0, 166.0));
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
    tocar(&app, (1113.0, 123.0));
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

#[test]
fn las_notas_de_un_proyecto_salen_juntas() {
    let app = abrir(1280, |a| {
        let ahora = reloj::ahora();
        nota(a, "Regalos", None);
        let (moon, _) = a.crear_proyecto("Moon", &ahora).unwrap();
        a.crear_nota("Ideas", None, Some(moon), &ahora).unwrap();
        let casa = carpeta(a, "Casa", None);
        a.crear_nota("Pintar", Some(casa), Some(moon), &ahora)
            .unwrap();
    });
    // Debajo de las carpetas. La que tiene carpeta sigue en ella.
    assert_eq!(lista(&app), ["Casa/", "Moon*", "Regalos"]);
    let moon = (330.0, 182.0);
    tocar(&app, moon);
    assert_eq!(lista(&app), ["Casa/", "Moon*", "Ideas", "Regalos"]);
    app.guardar("notas-proyecto");

    // Su botón crea una que ya es del proyecto.
    tocar(&app, (460.0, moon.1));
    escribir(&app, "Plan");
    assert_eq!(lista(&app), ["Casa/", "Moon*", "Ideas", "Plan", "Regalos"]);
    assert!(una(&app, "Plan").proyecto.is_some());

    // Una suelta se arrastra al proyecto y vuelve a salir.
    let regalos = (330.0, 279.0);
    arrastrar(&app, regalos, moon);
    assert_eq!(aviso(&app), "Quedó en Moon");
    assert_eq!(lista(&app), ["Casa/", "Moon*", "Regalos", "Ideas", "Plan"]);
    arrastrar(&app, (330.0, 215.0), (330.0, 700.0));
    assert_eq!(aviso(&app), "Quedó fuera de Moon");
    assert!(una(&app, "Regalos").proyecto.is_none());
    deshacer(&app);
    assert!(una(&app, "Regalos").proyecto.is_some());

    // De la carpeta pasa a verse en su proyecto.
    tocar(&app, FILA);
    assert_eq!(lista(&app)[1], "Pintar");
    arrastrar(&app, (330.0, 181.0), (330.0, 400.0));
    assert_eq!(aviso(&app), "Quedó en Moon");
    let pintar = una(&app, "Pintar");
    assert!(pintar.carpeta.is_none() && pintar.proyecto.is_some());
    deshacer(&app);
    assert!(una(&app, "Pintar").carpeta.is_some());

    // Con doble clic se ve el proyecto. La nota que nace ahí se ve en la lista.
    app.pasar(Duration::from_secs(1));
    let y = 148.0 + 34.0 + 32.0;
    let position = LogicalPosition::new(FILA.0, y);
    let button = PointerEventButton::Left;
    for _ in 0..2 {
        let ventana = app.ventana.window();
        ventana.dispatch_event(WindowEvent::PointerPressed { position, button });
        ventana.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    app.pasar(Duration::from_millis(400));
    assert_eq!(app.seccion(), Seccion::Proyectos);
    app.ventana
        .global::<crate::DatosProyectos>()
        .invoke_crear_nota();
    app.pasar(Duration::from_millis(400));
    escribir(&app, "Desde el proyecto");
    assert_eq!(app.seccion(), Seccion::Notas);
    let ver = lista(&app);
    assert!(ver.contains(&"Desde el proyecto".to_owned()), "{ver:?}");
    let ultima = una(&app, "Desde el proyecto");
    assert!(ultima.es_nota && ultima.proyecto.is_some());
}

/// Lo que se ve donde están los botones de una fila, con el ratón encima.
#[test]
fn un_nombre_largo_no_tapa_los_botones() {
    let largo = "Investigación de mercado y competencia para el lanzamiento ".repeat(2);
    let ver = |ancho: u32, nombre: String, cual: &'static str| {
        let nombre = nombre.as_str();
        let app = abrir(ancho, |a| {
            let ahora = reloj::ahora();
            nota(a, "Primera", None);
            let una = carpeta(a, nombre, None);
            let dos = carpeta(a, nombre, Some(una));
            nota(a, nombre, Some(dos));
            let (p, _) = a.crear_proyecto(nombre, &ahora).unwrap();
            a.crear_nota(nombre, None, Some(p), &ahora).unwrap();
        });
        datos(&app).set_viendo_lista(true);
        tocar(&app, (330.0, 148.0));
        tocar(&app, (330.0, 182.0));
        // A 1280 la lista termina en 481; a 640, en 609.
        let fin = if ancho == 1280 { 481 } else { 609 };
        let mut botones = Vec::new();
        for (fila, cuantos) in [(148, 3), (182, 2), (248, 1)] {
            let position = LogicalPosition::new(330.0, fila as f32);
            app.evento(WindowEvent::PointerMoved { position });
            app.guardar(&format!("notas-largo-{cual}-{ancho}-{fila}"));
            let imagen = app.dibujar();
            for y in fila - 15..fila + 15 {
                let hasta = y * ancho as usize + fin - 4;
                botones.extend_from_slice(&imagen[hasta - cuantos * 24..hasta]);
            }
        }
        botones
    };
    for ancho in [1280, 640] {
        // Cada ventana necesita su hilo.
        let largo = largo.clone();
        let largo = std::thread::spawn(move || ver(ancho, largo, "largo"));
        let corto = std::thread::spawn(move || ver(ancho, "Uno".into(), "corto"));
        assert!(largo.join().unwrap() == corto.join().unwrap(), "{ancho}");
    }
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

const CON_CASILLAS: &str =
    "- [ ] platos\n  - [ ] envolver\n- [x] ollas\n\n## Sala\n\n- [ ] cajas\n\nHablar con Leo.";

fn mudanza(almacen: &mut Almacen) -> Id {
    let id = nota(almacen, "Mudanza", None);
    let ahora = reloj::ahora();
    almacen.guardar_texto(id, CON_CASILLAS, &ahora).unwrap();
    id
}

/// "0x ollas", y su subtítulo si empieza ahí.
fn de_abajo(app: &App) -> Vec<String> {
    let fila = |s: crate::SubtareaNotas| {
        let marca = if s.hecha { "x" } else { "-" };
        let dice = format!("{}{marca} {} {}", s.nivel, s.titulo, s.subtitulo);
        dice.trim_end().to_owned()
    };
    datos(app).get_subtareas().iter().map(fila).collect()
}

/// Desplaza lo que hay en ese punto hasta el final.
fn al_final(app: &App, (x, y): (f32, f32)) {
    app.evento(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(x, y),
        delta_x: 0.0,
        delta_y: -5000.0,
    });
}

#[test]
fn las_subtareas_salen_abajo_y_son_las_casillas() {
    let app = abrir(1280, |a| {
        mudanza(a);
        nota(a, "Otra", None);
    });
    assert!(!datos(&app).get_lleva_subtareas());
    tocar(&app, PRENDE);
    // Entrar acepta.
    app.tecla(Key::Return);
    assert_eq!(aviso(&app), "Ya es una tarea con 4 subtareas, sin fecha");
    app.guardar("notas-pie-plegado");
    // Entra plegado, y se recuerda abierto en cada nota.
    assert!(!datos(&app).get_pie_abierto());
    tocar(&app, PIE);
    app.pasar(Duration::from_millis(400));
    assert!(datos(&app).get_pie_abierto());
    app.guardar("notas-pie-abierto");
    let todas = ["0- platos", "1- envolver", "0x ollas", "0- cajas Sala"];
    assert_eq!(de_abajo(&app), todas);
    assert_eq!(datos(&app).get_cuenta(), "1/4");
    assert_eq!(una(&app, "Mudanza").texto, CON_CASILLAS);

    // Marcar en el texto se ve abajo sin esperar, y termina lo de adentro.
    let position = LogicalPosition::new(542.0, 215.0);
    let button = PointerEventButton::Left;
    let ventana = app.ventana.window();
    ventana.dispatch_event(WindowEvent::PointerPressed { position, button });
    ventana.dispatch_event(WindowEvent::PointerReleased { position, button });
    app.pasar(Duration::from_millis(20));
    assert_eq!(de_abajo(&app)[..2], ["0x platos", "1x envolver"]);
    assert_eq!(aviso(&app), "También quedó hecha 1 subtarea");
    deshacer(&app);
    assert_eq!(de_abajo(&app)[..2], ["0- platos", "1- envolver"]);
    assert_eq!(una(&app, "Mudanza").texto, CON_CASILLAS);

    // Desmarcar también arrastra, y se deshace de una vez.
    app.pasar(Duration::from_secs(7));
    let en_texto = (542.0, 215.0);
    tocar(&app, en_texto);
    tocar(&app, en_texto);
    assert_eq!(de_abajo(&app)[..2], ["0- platos", "1- envolver"]);
    assert_eq!(aviso(&app), "También quedó pendiente 1 subtarea");
    deshacer(&app);
    assert_eq!(de_abajo(&app)[..2], ["0x platos", "1x envolver"]);

    // Y marcar abajo cambia el texto.
    app.pasar(Duration::from_secs(7));
    let marca = (578.0, 640.0);
    tocar(&app, marca);
    assert_eq!(de_abajo(&app)[..2], ["0x platos", "1- envolver"]);
    tocar(&app, marca);
    assert_eq!(de_abajo(&app)[1], "1x envolver");
    let texto = una(&app, "Mudanza").texto;
    assert!(texto.starts_with("- [x] platos\n  - [x] envolver\n"));

    // Se agregan varias seguidas, y lo escrito a medias no se pierde.
    let campo = (640.0, 788.0);
    tocar(&app, campo);
    escribir(&app, "vasos");
    app.tecla(Key::Return);
    escribir(&app, "jarras");
    app.tecla(Key::Return);
    app.guardar("notas-subtareas-nuevas");
    escribir(&app, "copas");
    app.ventana.invoke_cerrando();
    assert_eq!(de_abajo(&app)[4..], ["0- vasos", "0- jarras", "0- copas"]);
    let texto = una(&app, "Mudanza").texto;
    let final_ = "- [ ] cajas\n- [ ] vasos\n- [ ] jarras\n- [ ] copas\n\nHablar con Leo.";
    assert!(texto.ends_with(final_), "{texto}");
    escribir(&app, "tazas");
    // Cambiar de nota también la guarda; Escape no.
    tocar(&app, (330.0, 179.0));
    assert_eq!(datos(&app).get_titulo(), "Otra");
    assert!(!datos(&app).get_lleva_subtareas());
    tocar(&app, (330.0, 147.0));
    assert!(datos(&app).get_pie_abierto());
    assert_eq!(de_abajo(&app).last().unwrap(), "0- tazas");
    al_final(&app, campo);
    tocar(&app, campo);
    escribir(&app, "nada");
    assert_eq!(datos(&app).get_subtarea_nueva(), "nada");
    app.tecla(Key::Escape);
    assert_eq!(datos(&app).get_subtarea_nueva(), "");

    // La ficha de una, su nota, y de ahí a la tarea.
    tocar(&app, (640.0, 748.0));
    let ficha = app.ventana.global::<crate::DatosFicha>();
    assert!(ficha.get_abierta() && ficha.get_titulo() == "tazas");
    ficha.invoke_abrir_nota();
    app.pasar(Duration::from_millis(400));
    assert_eq!(datos(&app).get_titulo(), "tazas");
    assert_eq!(datos(&app).get_madre(), "Mudanza");
    app.guardar("notas-de-subtarea");
    datos(&app).invoke_abrir_madre();
    assert_eq!(datos(&app).get_titulo(), "Mudanza");
    assert!(!datos(&app).get_menu_carpeta());

    // Solo como nota, la lista se va y el texto queda.
    let texto = una(&app, "Mudanza").texto;
    tocar(&app, PRENDE);
    assert!(!datos(&app).get_lleva_subtareas());
    assert_eq!(una(&app, "Mudanza").texto, texto);
}

#[test]
fn con_mucho_texto_las_subtareas_van_despues_y_la_nueva_se_ve() {
    let app = abrir(640, |a| {
        let id = nota(a, "Larga", None);
        let ahora = reloj::ahora();
        let texto = "una línea\n".repeat(60) + "- [ ] primera";
        a.guardar_texto(id, &texto, &ahora).unwrap();
        a.volver_tarea(id, Detalles::default(), &ahora).unwrap();
    });
    tocar(&app, (200.0, 147.0));
    // Plegado o abierto, lo último del texto queda por encima.
    al_final(&app, (300.0, 500.0));
    let al_fondo = datos(&app).get_desplazo();
    app.guardar("notas-larga-plegada-media");
    tocar(&app, (300.0, 795.0));
    app.pasar(Duration::from_millis(400));
    app.guardar("notas-larga-abierta-media");
    assert!(datos(&app).get_pie_abierto());
    assert!(datos(&app).get_desplazo() < al_fondo);
    let campo = (400.0, 788.0);
    app.guardar("notas-larga-media");
    tocar(&app, campo);
    for i in 0..4 {
        escribir(&app, &format!("nueva {i}"));
        app.tecla(Key::Return);
    }
    assert_eq!(de_abajo(&app).len(), 5);
    app.guardar("notas-larga-nuevas-media");
    // El campo sigue en el mismo sitio, a la vista.
    app.tecla(Key::Escape);
    tocar(&app, campo);
    escribir(&app, "otra más");
    app.tecla(Key::Return);
    assert_eq!(de_abajo(&app).last().unwrap(), "0- otra más");
}

/// `MOON_CAPTURAS=… cargo test -p moon ver_notas -- --ignored`
#[test]
#[ignore = "guarda capturas, no comprueba"]
fn ver_notas() {
    let ver = |(ancho, escala)| {
        let app = abrir(ancho, |a| {
            let ahora = reloj::ahora();
            let (moon, _) = a.crear_proyecto("Moon", &ahora).unwrap();
            let id = mudanza(a);
            a.volver_tarea(id, Detalles::default(), &ahora).unwrap();
            a.poner_proyecto(id, Some(moon), &ahora).unwrap();
            let casa = carpeta(a, "Casa", None);
            nota(a, "Pintar", Some(casa));
            a.crear_nota("Ideas para la app", None, Some(moon), &ahora)
                .unwrap();
            nota(a, "Regalos", None);
        });
        datos(&app).invoke_abrir(una(&app, "Mudanza").id.to_string().into());
        app.pasar(Duration::from_millis(600));
        if escala != 1.0 {
            // Sin dibujar antes de que tenga su tamaño.
            let scale_factor = escala;
            let escala = WindowEvent::ScaleFactorChanged { scale_factor };
            app.ventana.window().dispatch_event(escala);
            (*app).abrir(slint::PhysicalSize::new(1920, 1020));
            app.pasar(Duration::from_millis(400));
        }
        app.guardar(&format!("ver-tarea-{ancho}"));
        datos(&app).set_viendo_lista(true);
        app.pasar(Duration::from_millis(400));
        app.guardar(&format!("ver-lista-{ancho}"));
    };
    for tamano in [(1280, 1.0), (640, 1.0), (1536, 1.25)] {
        std::thread::spawn(move || ver(tamano)).join().unwrap();
    }
}

#[test]
fn un_titulo_largo_se_corta_al_dejar_de_escribir() {
    let largo = "Investigación de mercado y competencia para el lanzamiento";
    let app = abrir(640, |a| {
        nota(a, largo, None);
    });
    tocar(&app, (200.0, 147.0));
    let titulo = || {
        let position = LogicalPosition::new(300.0, 700.0);
        app.evento(WindowEvent::PointerMoved { position });
        app.pasar(Duration::from_millis(400));
        let imagen = app.dibujar();
        let filas = 104..140;
        filas
            .flat_map(|y| imagen[y * 640 + 100..y * 640 + 520].to_vec())
            .collect::<Vec<_>>()
    };
    let antes = titulo();
    app.guardar("notas-titulo-cortado-media");
    tocar(&app, (200.0, 122.0));
    app.tecla(Key::End);
    let escribiendo = titulo();
    assert!(antes != escribiendo);
    app.tecla(Key::Escape);
    assert!(antes == titulo());
    assert_eq!(datos(&app).get_titulo(), largo);
}

#[test]
fn de_una_subtarea_se_llega_a_su_tarea_aunque_su_carpeta_este_cerrada() {
    let app = abrir(1280, |a| {
        let ahora = reloj::ahora();
        let casa = carpeta(a, "Casa", None);
        let id = mudanza(a);
        a.poner_carpeta(id, Some(casa), &ahora).unwrap();
        a.volver_tarea(id, Detalles::default(), &ahora).unwrap();
        nota(a, "Otra", None);
    });
    let hija = una(&app, "envolver").id.to_string();
    datos(&app).invoke_abrir(una(&app, "Otra").id.to_string().into());
    app.pasar(Duration::from_millis(400));
    if lista(&app).len() > 2 {
        tocar(&app, (330.0, 148.0));
    }
    assert_eq!(lista(&app).len(), 2);
    datos(&app).invoke_abrir(hija.into());
    assert_eq!(datos(&app).get_madre(), "platos");
    datos(&app).invoke_abrir_madre();
    datos(&app).invoke_abrir_madre();
    assert_eq!(datos(&app).get_titulo(), "Mudanza");
    assert_eq!(lista(&app).len(), 3);
}

const PARCHES: &str = "- [ ] Cursor\n- [ ] Unir\n- [x] Vidrio\n- [ ] Pie\n- [ ] Ampliar\n- [ ] Volver\n- [ ] Colores\n- [ ] Botones\n- [ ] Ajustes\n\nLo que vi al usarla un día entero.\n\nEl cursor salta al abrir.";

/// Dos notas de Moon que son tareas, y Parches dentro de la otra. Devuelve sus
/// id: la de arriba y Parches.
fn con_nota_dentro(almacen: &mut Almacen) -> (Id, Id) {
    let ahora = reloj::ahora();
    let (moon, _) = almacen.crear_proyecto("Moon", &ahora).unwrap();
    let mut nueva = |titulo, texto| {
        let id = nota(almacen, titulo, None);
        almacen.guardar_texto(id, texto, &ahora).unwrap();
        let detalles = Detalles {
            proyecto: Some(moon),
            ..Detalles::default()
        };
        almacen.volver_tarea(id, detalles, &ahora).unwrap();
        id
    };
    let version = nueva("v0.1.X Moon App", "Lo que sale en enero.\n\n- [ ] Publicar");
    let parches = nueva("Parches", PARCHES);
    almacen.meter(parches, version, &ahora).unwrap();
    (version, parches)
}

#[test]
fn una_nota_dentro_de_otra_tarea_sigue_en_la_lista() {
    let app = abrir(1280, |a| {
        nota(a, "Regalos", None);
        con_nota_dentro(a);
    });
    let id = una(&app, "Parches").id;
    tocar(&app, FILA);
    let todas = ["Moon*", "v0.1.X Moon App", "Parches", "Regalos"];
    assert_eq!(lista(&app), todas);

    // Se halla por una frase de sus párrafos, se abre y se escribe.
    con_control(&app, "k");
    escribir(&app, "usarla un dia");
    app.tecla(Key::Return);
    assert_eq!(datos(&app).get_abierta(), id.to_string());
    assert_eq!(datos(&app).get_madre(), "v0.1.X Moon App");
    assert_eq!(una(&app, "Parches").texto, PARCHES);
    datos(&app).set_pide(crate::PideNotas::Texto);
    app.pasar(Duration::from_millis(400));
    con_control(&app, "a");
    app.tecla(Key::RightArrow);
    escribir(&app, " Listo.");
    app.ventana.invoke_cerrando();
    let texto = una(&app, "Parches").texto;
    assert_eq!(texto, format!("{PARCHES} Listo."));

    // Se arrastra a una carpeta como cualquiera, y sigue siendo parte de la otra.
    let casa = app
        .ctx
        .cambiar(|a, ahora| a.crear_carpeta("Casa", None, ahora));
    let casa = casa.unwrap().0.to_string();
    datos(&app).invoke_mover(id.to_string().into(), casa.into());
    assert_eq!(aviso(&app), "Quedó en Casa");
    assert!(una(&app, "Parches").padre.is_some());
}

#[test]
fn una_casilla_entra_en_la_lista_cuando_se_le_escribe() {
    let app = abrir(1280, |a| {
        let id = mudanza(a);
        a.volver_tarea(id, Detalles::default(), &reloj::ahora())
            .unwrap();
        nota(a, "Otra", None);
    });
    let otra = una(&app, "Otra").id.to_string();
    let abrir = |id: &str| {
        datos(&app).invoke_abrir(id.into());
        app.pasar(Duration::from_millis(400));
    };
    let ollas = una(&app, "ollas").id.to_string();
    // Mientras se lee sale, como cualquier tarea.
    abrir(&ollas);
    assert_eq!(lista(&app), ["Mudanza", "ollas", "Otra"]);
    abrir(&otra);
    assert_eq!(lista(&app), ["Mudanza", "Otra"]);
    abrir(&ollas);
    datos(&app).set_pide(crate::PideNotas::Texto);
    app.pasar(Duration::from_millis(400));
    escribir(&app, "Las grandes.");
    abrir(&otra);
    assert_eq!(lista(&app), ["Mudanza", "ollas", "Otra"]);
}

#[test]
fn el_pie_con_muchas_no_pasa_de_su_tope_y_abre_la_nota_de_una() {
    let app = abrir(1280, |a| {
        let ahora = reloj::ahora();
        let id = nota(a, "Larga", None);
        let casillas: String = (0..30).map(|i| format!("- [ ] paso {i}\n")).collect();
        a.guardar_texto(id, &casillas, &ahora).unwrap();
        a.volver_tarea(id, Detalles::default(), &ahora).unwrap();
        let todas = a.elementos().unwrap();
        let paso = todas.iter().find(|e| e.titulo == "paso 0").unwrap().id;
        a.guardar_texto(paso, "Lo que hay que mirar.", &ahora)
            .unwrap();
    });
    tocar(&app, FILA);
    assert_eq!(datos(&app).get_titulo(), "Larga");
    tocar(&app, PIE);
    app.pasar(Duration::from_millis(400));
    app.guardar("notas-pie-lleno");
    // La que tiene nota propia es la única que la ofrece.
    let con_nota: Vec<bool> = datos(&app)
        .get_subtareas()
        .iter()
        .map(|s| s.con_nota)
        .collect();
    assert!(con_nota[0] && !con_nota[1..].contains(&true));
    let suya = datos(&app).get_subtareas().iter().next().unwrap().id;
    datos(&app).invoke_abrir_nota_de(suya);
    assert_eq!(datos(&app).get_titulo(), "paso 0");
    assert!(una(&app, "paso 0").en_notas);
}

/// Una nota larga, con el cursor y lo elegido en medio.
fn con_larga(ancho: u32) -> App {
    let app = abrir(ancho, |a| {
        let id = nota(a, "Larga", None);
        let linea = "Una línea que se corta en otra parte cuando la hoja es más ancha, y así \
                     cambia cuánto mide todo lo que hay encima de donde se está leyendo hoy.\n";
        a.guardar_texto(id, &linea.repeat(60), &reloj::ahora())
            .unwrap();
        nota(a, "Otra", None);
    });
    tocar(&app, (300.0, 147.0));
    datos(&app).invoke_abrir(una(&app, "Larga").id.to_string().into());
    app.pasar(Duration::from_millis(400));
    app
}

#[test]
fn ampliar_y_volver_conserva_el_cursor_lo_elegido_y_el_lugar() {
    for ancho in [1280, 640] {
        // Solo cabe una ventana en cada hilo.
        std::thread::spawn(move || ampliar_y_volver(ancho))
            .join()
            .unwrap();
    }
}

fn ampliar_y_volver(ancho: u32) {
    {
        let app = con_larga(ancho);
        let x = if ancho == 640 { 300.0 } else { 700.0 };
        let position = LogicalPosition::new(x, 500.0);
        app.evento(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: -900.0,
        });
        tocar(&app, (x, 500.0));
        let mayus = slint::SharedString::from(Key::Shift);
        app.evento(WindowEvent::KeyPressed {
            text: mayus.clone(),
        });
        for _ in 0..5 {
            app.tecla(Key::RightArrow);
        }
        app.evento(WindowEvent::KeyReleased { text: mayus });
        let antes = datos(&app).get_desplazo();
        assert!(antes < -800.0);
        let elegido = || {
            app.ventana
                .global::<crate::Editores>()
                .invoke_seleccionado(FICHA as i32)
        };
        let letras = elegido();
        assert_eq!(letras.chars().count(), 5);

        // Con su botón y de vuelta con Escape, sin salir del texto.
        let boton = if ancho == 640 {
            (535.0, 123.0)
        } else {
            AMPLIAR
        };
        tocar(&app, boton);
        app.pasar(Duration::from_millis(400));
        assert!(datos(&app).get_ampliada(), "{ancho}");
        app.guardar(&format!("notas-ampliada-{ancho}"));
        assert_eq!(elegido(), letras);
        app.tecla(Key::Escape);
        app.pasar(Duration::from_millis(400));
        assert!(!datos(&app).get_ampliada());
        assert_eq!(datos(&app).get_desplazo(), antes);
        assert_eq!(elegido(), letras);
        escribir(&app, "XYZ");
        app.ventana.invoke_cerrando();
        assert!(una(&app, "Larga").texto.contains("XYZ"));

        // Con lo de otra parte se vuelve a la lista.
        datos(&app).invoke_alternar_ampliada();
        app.ctx.ir(Seccion::Home, None);
        app.ctx.ir(Seccion::Notas, None);
        assert!(!datos(&app).get_ampliada());
        datos(&app).invoke_alternar_ampliada();
        app.pasar(Duration::from_millis(400));
        con_control(&app, "k");
        assert!(!datos(&app).get_ampliada());
        escribir(&app, "otra");
        app.tecla(Key::Return);
        assert_eq!(datos(&app).get_titulo(), "Otra");
    }
}

#[test]
fn dentro_de_otra_se_ven_su_tarea_su_carpeta_y_su_proyecto() {
    let app = abrir(640, |a| {
        let (_, parches) = con_nota_dentro(a);
        let casa = carpeta(a, "Versiones de Moon", None);
        a.poner_carpeta(parches, Some(casa), &reloj::ahora())
            .unwrap();
    });
    app.ctx.ir(Seccion::Notas, Some(una(&app, "Parches").id));
    app.pasar(Duration::from_millis(400));
    app.guardar("notas-pastillas-640");
    assert_eq!(datos(&app).get_carpeta(), "Versiones de Moon");
    assert_eq!(datos(&app).get_madre(), "v0.1.X Moon App");
}

/// La primera y la última línea de la mitad de abajo de la ventana que cambian
/// con el aviso, sin contar su sombra.
fn donde_sale(sin: &[slint::Rgb8Pixel], app: &App, ancho: usize) -> (usize, usize) {
    let con = app.dibujar();
    let brillo = |p: &slint::Rgb8Pixel| i32::from(p.r) + i32::from(p.g) + i32::from(p.b);
    let mut lineas = sin
        .iter()
        .zip(&con)
        .enumerate()
        .filter(|(_, (a, b))| (brillo(a) - brillo(b)).abs() > 100)
        .map(|(i, _)| i / ancho)
        .filter(|linea| *linea > 844 / 2);
    let primera = lineas.next().expect("no salió el aviso");
    (primera, lineas.next_back().unwrap_or(primera))
}

fn el_aviso_no_tapa_el_pie(ancho: u32) {
    let mut id = None;
    let app = abrir(ancho, |a| {
        let ahora = reloj::ahora();
        let tarea = a.crear_tarea("Versión", Detalles::default(), &ahora);
        let tarea = tarea.unwrap().0;
        a.guardar_texto(tarea, "- [ ] Uno\n- [ ] Dos\n- [ ] Tres", &ahora)
            .unwrap();
        id = Some(tarea);
    });
    app.ctx.ir(Seccion::Notas, id);
    let quieta = || {
        app.pasar(Duration::from_secs(12));
        assert_eq!(app.aviso(), None);
        app.dibujar()
    };
    let avisar = || {
        // Con acción dura más.
        app.ctx.avisar_ver("Listo", || {});
        app.pasar(Duration::from_millis(1000));
    };
    // El pie termina 29 antes del fondo.
    let encima = |sin: &[slint::Rgb8Pixel], alto: f32| {
        assert_eq!(datos(&app).get_alto_pie(), alto);
        let pie = 844 - 29 - alto as usize;
        let (primera, ultima) = donde_sale(sin, &app, ancho as usize);
        assert!(
            ultima < pie && primera > pie - 70,
            "{primera}-{ultima}, {pie}"
        );
    };
    let plegado = quieta();
    avisar();
    encima(&plegado, 40.0);
    app.guardar(&format!("notas-aviso-plegado-{ancho}"));

    // Si se abre o se pliega con el aviso a la vista, el aviso va con él.
    let x = 300.0_f32.max(ancho as f32 / 2.0);
    let alternar = |y| {
        tocar(&app, (x, y));
        app.pasar(Duration::from_millis(900));
    };
    alternar(PIE.1);
    let alto = datos(&app).get_alto_pie();
    assert!(alto > 150.0);
    let abierto = quieta();
    let cabecera = 844.0 - 29.0 - alto + 20.0;
    alternar(cabecera);
    quieta();
    avisar();
    alternar(PIE.1);
    encima(&abierto, alto);
    app.guardar(&format!("notas-aviso-abierto-{ancho}"));
    quieta();
    avisar();
    alternar(cabecera);
    encima(&plegado, 40.0);

    // En otra pantalla sale donde siempre.
    app.ctx.ir(Seccion::Ajustes, None);
    let ajustes = quieta();
    avisar();
    let (primera, _) = donde_sale(&ajustes, &app, ancho as usize);
    assert!(primera > 844 - 26 - 60, "{primera}");
}

#[test]
fn el_aviso_sale_encima_del_pie() {
    el_aviso_no_tapa_el_pie(1280);
}

#[test]
fn el_aviso_sale_encima_del_pie_a_media_pantalla() {
    el_aviso_no_tapa_el_pie(640);
}
