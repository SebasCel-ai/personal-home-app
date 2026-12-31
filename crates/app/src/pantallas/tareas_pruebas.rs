//! Tareas con ratón y teclado, en la ventana completa.

use nucleo::{Almacen, Detalles, Elemento, Estado, Fecha, Friccion, Id};
use slint::{
    ComponentHandle, Model, PhysicalSize,
    platform::{Key, WindowEvent},
};

use crate::{
    DatosFicha, DatosNueva, DatosSelector, DatosTareas, PropuestaTarea, Seccion, VentanaPrincipal,
    pruebas::App, reloj,
};

/// Dónde está el botón ＋ a 1280.
const MAS: (f32, f32) = (1240.0, 36.0);

pub fn elementos(app: &App) -> Vec<Elemento> {
    app.ctx.leer(|almacen, _| almacen.elementos()).unwrap()
}

fn abierta(ventana: &VentanaPrincipal) -> bool {
    ventana.global::<DatosNueva>().get_abierta()
}

fn campo(ventana: &VentanaPrincipal) -> String {
    ventana.global::<DatosSelector>().get_campo().into()
}

pub fn escribir(app: &App, texto: &str) {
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

pub fn dia(mas: i64) -> chrono::NaiveDate {
    reloj::ahora().dia + chrono::TimeDelta::days(mas)
}

pub fn crear(almacen: &mut Almacen, nombre: &str, fecha: Fecha) -> Id {
    let detalles = Detalles {
        fecha,
        ..Detalles::default()
    };
    let ahora = reloj::ahora();
    almacen.crear_tarea(nombre, detalles, &ahora).unwrap().0
}

/// Una tarea de hoy con dos subtareas; la segunda queda después.
fn con_ficha(ancho: u32) -> (App, Id) {
    let mut id = None;
    let app = App::abrir(ancho, |almacen| {
        let ahora = reloj::ahora();
        let madre = crear(almacen, "Mudanza", Fecha::Entrega(dia(0)));
        let texto = "## Antes\n- [ ] Cajas\n- [ ] Camión\n\nCon calma.";
        almacen.guardar_texto(madre, texto, &ahora).unwrap();
        let camion = almacen.elementos().unwrap();
        let camion = camion.iter().find(|e| e.titulo == "Camión").unwrap().id;
        let fecha = Fecha::Entrega(dia(3));
        almacen.poner_fecha(camion, fecha, &ahora).unwrap();
        id = Some(madre);
    });
    let id = id.unwrap();
    abrir(&app, id);
    (app, id)
}

fn abrir(app: &App, id: Id) {
    let datos = app.ventana.global::<DatosTareas>();
    datos.invoke_abrir(id.to_string().into());
    app.pasar(std::time::Duration::from_millis(400));
}

pub fn leer(app: &App, id: Id) -> Elemento {
    app.ctx.leer(|almacen, _| almacen.elemento(id)).unwrap()
}

pub fn por_titulo(app: &App, titulo: &str) -> Elemento {
    let todos = elementos(app);
    todos.into_iter().find(|e| e.titulo == titulo).unwrap()
}

#[test]
fn la_ficha_se_abre_sobre_cualquier_pantalla_y_escape_la_cierra() {
    let (app, id) = con_ficha(1280);
    let datos = app.ventana.global::<DatosFicha>();
    let tareas = app.ventana.global::<DatosTareas>();
    assert_eq!(app.seccion(), Seccion::Home);
    assert!(datos.get_presente() && datos.get_abierta());
    assert_eq!(tareas.get_abierta(), id.to_string());
    assert_eq!(datos.get_titulo(), "Mudanza");
    assert_eq!(datos.get_cuenta(), "0/2");
    let subtareas: Vec<_> = datos.get_subtareas().iter().collect();
    assert_eq!(subtareas[0].subtitulo, "Antes");
    assert!(subtareas[1].subtitulo.is_empty() && subtareas[1].pasada);
    app.guardar("ficha");
    app.tecla(Key::Escape);
    assert!(!datos.get_abierta() && !datos.get_presente());
    assert_eq!(tareas.get_abierta(), "");
    // Cambiar de pantalla también la cierra.
    abrir(&app, id);
    app.ctx.ir(Seccion::Notas, None);
    assert!(!datos.get_abierta());
}

#[test]
fn el_titulo_se_escribe_sin_perder_los_espacios() {
    let (app, id) = con_ficha(1280);
    app.tocar(1000.0, 85.0);
    app.tecla(Key::End);
    escribir(&app, " de casa");
    assert_eq!(leer(&app, id).titulo, "Mudanza de casa");
    escribir(&app, " ");
    let datos = app.ventana.global::<DatosFicha>();
    assert_eq!(datos.get_titulo(), "Mudanza de casa ");
}

#[test]
fn alargar_la_tarea_quita_el_choque_y_se_deshace() {
    let (app, id) = con_ficha(1280);
    let datos = app.ventana.global::<DatosFicha>();
    let dice = "“Camión” queda después de esta tarea.";
    assert_eq!(datos.get_choca(), dice);
    app.tocar(1170.0, 221.0);
    assert_eq!(datos.get_choca(), "");
    assert_eq!(leer(&app, id).fecha, Fecha::rango(dia(0), dia(3)));
    assert_eq!(app.aviso().unwrap().1, "Deshacer");
    let aviso = app.ventana.global::<crate::DatosAviso>();
    aviso.invoke_tocar_accion();
    assert_eq!(datos.get_choca(), dice);
}

#[test]
fn las_subtareas_se_marcan_se_abren_y_se_agregan() {
    let (app, id) = con_ficha(1280);
    let datos = app.ventana.global::<DatosFicha>();
    let cajas = por_titulo(&app, "Cajas").id;
    datos.invoke_marcar_subtarea(cajas.to_string().into());
    assert_eq!(datos.get_cuenta(), "1/2");
    assert!(leer(&app, id).texto.contains("[x] Cajas"));

    datos.invoke_agregar_subtarea("Llaves".into());
    assert_eq!(datos.get_cuenta(), "1/3");

    // Terminar la tarea termina las que faltan, y lo dice.
    datos.invoke_marcar();
    let dice = "También quedaron hechas 2 subtareas".to_owned();
    assert_eq!(app.aviso(), Some((dice, "Deshacer".into())));
    // Desmarcarla las desmarca todas, también la que ya estaba.
    datos.invoke_marcar();
    assert_eq!(datos.get_cuenta(), "0/3");
    let dice = "También quedaron pendientes 3 subtareas".to_owned();
    assert_eq!(app.aviso(), Some((dice, "Deshacer".into())));
    let aviso = app.ventana.global::<crate::DatosAviso>();
    aviso.invoke_tocar_accion();
    assert_eq!(datos.get_cuenta(), "3/3");

    abrir(&app, cajas);
    assert_eq!(datos.get_madre(), "Mudanza · Antes");
    app.guardar("ficha-subtarea");
    // Vaciar su título no lo pierde.
    datos.invoke_titular("".into());
    assert_eq!(leer(&app, cajas).titulo, "Cajas");
    datos.invoke_elegir_opcion("sacar".into());
    assert_eq!(leer(&app, cajas).padre, None);
    assert_eq!(datos.get_madre(), "");
}

/// Las tareas del parche: Parches tiene las suyas y la versión no tiene fecha.
pub fn con_parches(ancho: u32) -> App {
    App::abrir(ancho, |almacen| {
        let ahora = reloj::ahora();
        crear(almacen, "Moon v0.1.0", Fecha::Sin);
        let parches = crear(almacen, "Parches", Fecha::Entrega(dia(0)));
        let texto = "Lo que falta.\n\n- [ ] Unir\n- [x] Cursor";
        almacen.guardar_texto(parches, texto, &ahora).unwrap();
        crear(almacen, "Barrer", Fecha::Entrega(dia(0)));
        let borrador = crear(almacen, "Borrador v0", Fecha::Sin);
        let cambio = almacen.cambiar_estado(borrador, Estado::Hecha, &ahora);
        cambio.unwrap();
    })
}

fn opciones(app: &App) -> Vec<String> {
    let datos = app.ventana.global::<DatosSelector>();
    let opciones = datos.get_opciones();
    opciones.iter().map(|o| o.nombre.into()).collect()
}

#[test]
fn desde_la_ficha_se_une_con_una_que_no_se_ve_y_se_separa() {
    let app = con_parches(1280);
    let (parches, version) = (
        por_titulo(&app, "Parches").id,
        por_titulo(&app, "Moon v0.1.0").id,
    );
    abrir(&app, parches);
    let datos = app.ventana.global::<DatosFicha>();
    let selector = app.ventana.global::<DatosSelector>();
    let pieza = || datos.get_piezas().iter().last().unwrap();
    assert_eq!(pieza().texto, "+ Parte de");
    selector.invoke_abrir("ficha".into(), "madre".into());
    app.pasar(std::time::Duration::from_millis(400));
    // Ni ella, ni las suyas, ni las hechas.
    assert_eq!(opciones(&app), ["Barrer", "Moon v0.1.0"]);
    app.guardar("une-parte-de");
    // El cursor ya está en la búsqueda.
    escribir(&app, "V0.1");
    assert_eq!(opciones(&app), ["Moon v0.1.0"]);
    app.guardar("une-parte-de-busca");
    app.tecla(Key::Return);
    assert_eq!(campo(&app.ventana), "");
    assert_eq!(leer(&app, parches).padre, Some(version));
    assert_eq!(pieza().texto, "De Moon v0.1.0");
    assert_eq!(datos.get_cuenta(), "1/2");
    let dice = "“Parches” quedó dentro de “Moon v0.1.0”".to_owned();
    assert_eq!(app.aviso(), Some((dice, "Deshacer".into())));
    app.guardar("une-subtarea");

    // La versión muestra los tres niveles.
    abrir(&app, version);
    let filas: Vec<_> = datos.get_subtareas().iter().collect();
    let filas: Vec<_> = filas.iter().map(|f| (f.nivel, f.titulo.as_str())).collect();
    assert_eq!(filas, [(0, "Parches"), (1, "Unir"), (1, "Cursor")]);
    assert_eq!(datos.get_cuenta(), "1/3");
    app.guardar("une-tres-niveles");
    // La del último nivel ya no lleva otras.
    abrir(&app, por_titulo(&app, "Unir").id);
    assert!(!datos.get_lleva_subtareas());

    abrir(&app, parches);
    selector.invoke_abrir("ficha".into(), "madre".into());
    assert_eq!(opciones(&app), ["Barrer", "Ninguna"]);
    selector.invoke_elegir("".into());
    assert_eq!(leer(&app, parches).padre, None);
    assert_eq!(app.aviso().unwrap().1, "Deshacer");
    let aviso = app.ventana.global::<crate::DatosAviso>();
    aviso.invoke_tocar_accion();
    assert_eq!(leer(&app, parches).padre, Some(version));
}

#[test]
fn desde_la_ficha_se_mete_una_que_ya_existe_o_se_dice_por_que_no() {
    se_mete(1280, 802.0);
}

#[test]
fn tambien_a_media_pantalla() {
    se_mete(640, 162.0);
}

fn se_mete(ancho: u32, izquierda: f32) {
    let app = con_parches(ancho);
    let parches = por_titulo(&app, "Parches").id;
    let version = por_titulo(&app, "Moon v0.1.0").id;
    abrir(&app, version);
    // «Unir tarea», a la derecha de «+ Subtarea».
    let datos = app.ventana.global::<DatosSelector>();
    app.guardar(&format!("une-ficha-{ancho}"));
    app.tocar(izquierda + 410.0, 205.0);
    assert_eq!(campo(&app.ventana), "hija");
    app.pasar(std::time::Duration::from_millis(400));
    app.guardar(&format!("une-hija-{ancho}"));
    escribir(&app, "parch");
    app.tecla(Key::DownArrow);
    app.tecla(Key::Return);
    assert_eq!(leer(&app, parches).padre, Some(version));

    // Con la versión dentro de otra serían cuatro.
    abrir(&app, por_titulo(&app, "Barrer").id);
    datos.invoke_abrir("union".into(), "hija".into());
    datos.invoke_elegir(version.to_string().into());
    assert_eq!(leer(&app, version).padre, None);
    let dice = app.aviso().unwrap().0;
    assert!(dice.contains("serían cuatro niveles"), "{dice}");
    datos.invoke_abrir("union".into(), "hija".into());
    datos.invoke_buscar("no existe".into());
    assert!(opciones(&app).is_empty());
    // Escape cierra el menú y la ficha sigue.
    app.tecla(Key::Escape);
    assert_eq!(campo(&app.ventana), "");
    assert!(app.ventana.global::<DatosFicha>().get_abierta());
}

#[test]
fn la_nota_se_abre_en_notas_y_la_ficha_no_la_cambia() {
    let (app, id) = con_ficha(1280);
    let antes = leer(&app, id).texto;
    let datos = app.ventana.global::<DatosFicha>();
    datos.invoke_agregar_subtarea("Llaves".into());
    let ahora = antes.replace("- [ ] Camión", "- [ ] Camión\n- [ ] Llaves");
    assert_eq!(leer(&app, id).texto, ahora);
    // «Abrir nota», al lado del título.
    app.tocar(1200.0, 85.0);
    assert_eq!(app.seccion(), Seccion::Notas);
    assert!(!datos.get_abierta());
    assert_eq!(leer(&app, id).texto, ahora);
    assert_eq!(leer(&app, id).padre, None);
    // La de una subtarea también.
    let cajas = por_titulo(&app, "Cajas").id;
    abrir(&app, cajas);
    datos.invoke_abrir_nota();
    assert_eq!(app.seccion(), Seccion::Notas);
}

#[test]
fn de_la_nota_se_vuelve_a_la_misma_ficha_con_lo_de_atras() {
    let (app, id) = con_ficha(1280);
    let datos = app.ventana.global::<DatosFicha>();
    let notas = app.ventana.global::<crate::DatosNotas>();
    let tareas = app.ventana.global::<DatosTareas>();
    for i in 0..20 {
        datos.invoke_agregar_subtarea(format!("Paso {i}").into());
    }
    let proyecto = app.ctx.cambiar(|a, ahora| {
        let (proyecto, _) = a.crear_proyecto("Casa", ahora)?;
        a.poner_proyecto(id, Some(proyecto), ahora)?;
        Ok(proyecto)
    });
    let proyecto = proyecto.unwrap();
    let otra = app
        .ctx
        .cambiar(|a, ahora| a.crear_nota("Otra", None, None, ahora))
        .unwrap()
        .0;
    let origenes = [
        (Seccion::Tareas, None),
        (Seccion::Proyectos, Some(proyecto)),
        (Seccion::Notas, Some(otra)),
        (Seccion::Home, None),
    ];
    for (seccion, detras) in origenes {
        app.ctx.ir(seccion, detras);
        abrir(&app, id);
        app.pasar(std::time::Duration::from_millis(400));
        datos.set_desplazo(-120.0);
        app.pasar(std::time::Duration::from_millis(50));
        datos.invoke_abrir_nota();
        app.pasar(std::time::Duration::from_millis(400));
        assert_eq!(app.seccion(), Seccion::Notas);
        assert_eq!(notas.get_abierta(), id.to_string());
        assert_eq!(notas.get_de_ficha(), id.to_string());
        app.guardar("notas-volver-a-la-ficha");
        // La pastilla «Volver a la ficha» es la primera.
        app.tocar(600.0, 166.0);
        app.pasar(std::time::Duration::from_millis(400));
        assert_eq!(app.seccion(), seccion);
        assert!(datos.get_abierta());
        assert_eq!(tareas.get_abierta(), id.to_string());
        assert_eq!(datos.get_desplazo(), -120.0);
        match seccion {
            Seccion::Proyectos => {
                let proyectos = app.ventana.global::<crate::DatosProyectos>();
                assert_eq!(proyectos.get_abierto(), proyecto.to_string());
            }
            Seccion::Notas => assert_eq!(notas.get_abierta(), otra.to_string()),
            _ => {}
        }
        assert_eq!(notas.get_de_ficha(), "");
    }
    // Irse a otra parte la olvida.
    datos.invoke_abrir_nota();
    app.ctx.ir(Seccion::Home, None);
    app.ctx.ir(Seccion::Notas, None);
    assert_eq!(notas.get_de_ficha(), "");
}

#[test]
fn borrar_una_subtarea_vuelve_a_su_tarea() {
    let (app, id) = con_ficha(1280);
    let datos = app.ventana.global::<DatosFicha>();
    let tareas = app.ventana.global::<DatosTareas>();
    abrir(&app, por_titulo(&app, "Cajas").id);
    datos.invoke_elegir_opcion("borrar".into());
    assert_eq!(tareas.get_abierta(), id.to_string());
    assert_eq!(app.aviso(), Some(("Se borró".into(), "Deshacer".into())));
    datos.invoke_elegir_opcion("borrar".into());
    assert_eq!(tareas.get_abierta(), "");
    assert!(elementos(&app).is_empty());
}

#[test]
fn empezar_la_toma_y_va_a_home() {
    let (app, id) = con_ficha(640);
    app.ctx.ir(Seccion::Tareas, Some(id));
    let datos = app.ventana.global::<DatosFicha>();
    assert!(datos.get_abierta());
    app.pasar(std::time::Duration::from_millis(400));
    app.tocar(560.0, 795.0);
    assert_eq!(app.seccion(), Seccion::Home);
    assert_eq!(leer(&app, id).estado, Estado::Proceso);
    assert!(!datos.get_abierta());
}

/// Las capturas para comparar con el diseño. Necesita `MOON_CAPTURAS` y, en
/// `MOON_DB`, una copia de los datos de ejemplo.
pub fn con_ejemplo(ancho: u32) -> Option<App> {
    std::env::var_os("MOON_CAPTURAS")?;
    let datos = std::env::var_os("MOON_DB")?;
    let copia = std::env::temp_dir().join(format!("moon-{:?}.db", std::thread::current().id()));
    std::fs::copy(datos, &copia).unwrap();
    let app = App::abrir(ancho, |almacen| *almacen = Almacen::abrir(&copia).unwrap());
    app.ctx.ir(Seccion::Tareas, None);
    // Que se midan las tarjetas y acabe el latido.
    app.pasar(std::time::Duration::from_secs(5));
    Some(app)
}

#[test]
fn capturas_de_la_ficha() {
    for (ancho, nombre) in [(1280, "d-ficha"), (640, "d-ficha-media")] {
        let captura = std::thread::spawn(move || {
            let Some(app) = con_ejemplo(ancho) else {
                return;
            };
            abrir(&app, por_titulo(&app, "MVP de Moon").id);
            app.guardar(nombre);
            app.tocar(ancho as f32 - 450.0, 128.0);
            app.guardar(&format!("{nombre}-estado"));
            app.tecla(Key::Escape);
            app.tocar(ancho as f32 - 69.0, 43.0);
            app.guardar(&format!("{nombre}-mas"));
            app.tecla(Key::Escape);
            abrir(&app, por_titulo(&app, "Bloqueo").id);
            app.guardar(&format!("{nombre}-sub"));
        });
        captura.join().unwrap();
    }
}

/// `MOON_CAPTURAS=… cargo test -p moon ver_unir -- --ignored`
#[test]
#[ignore = "guarda capturas, no comprueba"]
fn ver_unir() {
    for ancho in [1280, 640] {
        let captura = std::thread::spawn(move || ver_unir_a(ancho));
        captura.join().unwrap();
    }
}

fn ver_unir_a(ancho: u32) {
    let app = con_parches(ancho);
    // Sin dibujar antes de que tenga su tamaño.
    let escala = WindowEvent::ScaleFactorChanged { scale_factor: 1.25 };
    app.ventana.window().dispatch_event(escala);
    (*app).abrir(PhysicalSize::new(ancho * 5 / 4, 1055));
    let foto = |nombre: &str| {
        app.pasar(std::time::Duration::from_secs(5));
        app.guardar(&format!("unir-{nombre}-{ancho}"));
    };
    let tareas = app.ventana.global::<DatosTareas>();
    let selector = app.ventana.global::<DatosSelector>();
    app.ctx.ir(Seccion::Tareas, None);
    foto("tablero");
    tareas.invoke_alternar_sin_fecha();
    foto("tablero-sin-fecha");

    let parches = por_titulo(&app, "Parches").id;
    let version = por_titulo(&app, "Moon v0.1.0").id;
    abrir(&app, parches);
    foto("ficha");
    selector.invoke_abrir("ficha".into(), "madre".into());
    foto("parte-de");
    selector.invoke_elegir(version.to_string().into());
    abrir(&app, version);
    foto("tres-niveles");
    // El menú sale de su botón: hay que tocarlo.
    app.tocar(ancho as f32 - 64.0, 313.0);
    foto("unir-tarea");
    app.tecla(Key::Escape);
    app.ctx.ir(Seccion::Home, Some(version));
    foto("home");
}
