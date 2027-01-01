//! Lo que se mueve no estorba: se puede tocar lo de abajo y cambiar de idea a
//! medio camino.

use slint::platform::PointerEventButton;

use super::*;
use crate::DatosNueva;

/// Sin esperar entre apretar y soltar, como un toque de verdad.
fn tocar_ya(app: &App, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    for evento in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.ventana.window().dispatch_event(evento);
        app.pasar(Duration::from_millis(16));
    }
}

fn con_pomodoro() -> App {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    pomodoro.invoke_abrir(700.0, 240.0);
    app.pasar(Duration::from_secs(1));
    assert!(pomodoro.get_abierto());
    app
}

#[test]
fn el_pomodoro_que_se_va_deja_tocar_lo_de_abajo() {
    let app = con_pomodoro();
    // Abierto, tapa el lateral.
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Home);

    app.ventana.global::<DatosPomodoro>().invoke_cerrar();
    app.pasar(Duration::from_millis(60));
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
}

#[test]
fn el_pomodoro_se_puede_volver_a_abrir_mientras_se_va() {
    let app = con_pomodoro();
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    pomodoro.invoke_cerrar();
    app.pasar(Duration::from_millis(60));
    pomodoro.invoke_abrir(700.0, 240.0);
    app.pasar(Duration::from_secs(1));
    assert!(pomodoro.get_abierto());
    // Volvió a tapar el lateral, y responde al teclado.
    tocar_ya(&app, 110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Home);
    app.tecla(Key::Escape);
    assert!(!pomodoro.get_abierto());
}

#[test]
fn la_ventanita_se_puede_volver_a_abrir_mientras_se_va() {
    let app = App::abrir(1280, |_| {});
    let nueva = app.ventana.global::<DatosNueva>();
    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    assert!(nueva.get_abierta());

    let text = SharedString::from(Key::Escape);
    let escape = WindowEvent::KeyPressed { text };
    app.ventana.window().dispatch_event(escape);
    app.pasar(Duration::from_millis(60));
    assert!(!nueva.get_abierta());

    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    assert!(nueva.get_abierta());
    app.tecla("a");
    assert_eq!(nueva.get_nombre(), "a");
}

#[test]
fn la_luna_del_pomodoro_queda_a_la_izquierda_del_reloj() {
    let app = con_pomodoro();
    let imagen = app.dibujar();
    // Los bordes de los cuadros de la luna, en un renglón que los cruza.
    let bordes = |desde: usize, hasta: usize| {
        let renglon = &imagen[435 * 1280..436 * 1280];
        renglon[desde..hasta]
            .windows(2)
            .filter(|par| par[0].b.abs_diff(par[1].b) > 6)
            .count()
    };
    assert!(bordes(200, 400) > 4);
    assert_eq!(bordes(540, 640), 0);
}

/// Cuántos puntos cambian entre dos imágenes en una zona de la ventana.
fn cambian(una: &[Rgb8Pixel], otra: &[Rgb8Pixel], x: [usize; 2], y: [usize; 2]) -> usize {
    (y[0]..y[1])
        .flat_map(|y| (x[0]..x[1]).map(move |x| y * 1280 + x))
        .filter(|i| una[*i].b.abs_diff(otra[*i].b) > 6)
        .count()
}

#[test]
fn al_cerrarse_se_va_desde_donde_estaba_y_no_nace_otra_vez() {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    app.pasar(Duration::from_secs(1));
    let sin_nada = app.dibujar();

    tocar_ya(&app, 1236.0, 38.0);
    app.pasar(Duration::from_secs(1));
    let zona = ([900, 1200], [90, 200]);
    let abierta = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    // Al tocar fuera, todavía tapa casi todo lo que tapaba.
    tocar_ya(&app, 760.0, 700.0);
    assert!(!app.ventana.global::<DatosNueva>().get_abierta());
    let yendose = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    assert!(yendose * 2 > abierta, "{yendose} de {abierta}");
    app.pasar(Duration::from_secs(1));
    let ida = cambian(&sin_nada, &app.dibujar(), zona.0, zona.1);
    assert!(ida * 10 < abierta, "{ida} de {abierta}");
}

/// Un cuadro a la vez, como los ve quien mira.
fn cuadros(app: &App, cuantos: usize) {
    for _ in 0..cuantos {
        app.pasar(Duration::from_millis(16));
    }
}

/// Dónde está la raya que cierra el lateral, a la altura de `y`.
fn borde(app: &App, ancho: usize, y: usize) -> usize {
    let imagen = app.dibujar();
    let fila = &imagen[y * ancho..y * ancho + 300];
    fila.iter().rposition(|p| p.b > 0x10).unwrap_or(0)
}

#[test]
fn el_lateral_se_cierra_se_abre_y_se_recuerda() {
    let app = App::abrir(1280, |almacen| {
        rutina(almacen, "Leer");
    });
    app.ventana
        .global::<Navegacion>()
        .invoke_ir(Seccion::Rutinas);
    app.pasar(Duration::from_secs(1));
    let datos = app.ventana.global::<DatosLateral>();
    let guardado = || {
        app.ctx
            .leer(|almacen, _| almacen.lateral_cerrado())
            .unwrap()
    };
    assert_eq!(borde(&app, 1280, 700), 221);

    tocar_ya(&app, 30.0, 812.0);
    assert!(datos.get_cerrado());
    // Se puede navegar mientras se cierra.
    app.pasar(Duration::from_millis(48));
    let medio = borde(&app, 1280, 700);
    assert!((64..221).contains(&medio), "{medio}");
    app.pasar(Duration::from_secs(2));
    assert_eq!(borde(&app, 1280, 700), 63);
    assert!(guardado());
    app.tocar(31.0, 124.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
    assert!(datos.get_cerrado());

    app.tocar(31.0, 812.0);
    assert!(!datos.get_cerrado());
    app.pasar(Duration::from_secs(2));
    assert!(!guardado());
}

#[test]
fn el_lateral_abre_como_se_dejo() {
    let app = App::abrir(1280, |almacen| {
        almacen.guardar_lateral(true, &reloj::ahora()).unwrap();
    });
    assert!(app.ventana.global::<DatosLateral>().get_cerrado());
    app.ventana
        .global::<Navegacion>()
        .invoke_ir(Seccion::Rutinas);
    cuadros(&app, 1);
    assert_eq!(borde(&app, 1280, 700), 63);
}

#[test]
fn a_mitad_de_camino_el_lateral_vuelve_desde_donde_va() {
    let app = App::abrir(1280, |_| {});
    app.ventana
        .global::<Navegacion>()
        .invoke_ir(Seccion::Rutinas);
    app.pasar(Duration::from_secs(1));
    let datos = app.ventana.global::<DatosLateral>();
    datos.invoke_alternar();
    cuadros(&app, 7);
    let antes = borde(&app, 1280, 700);
    datos.invoke_alternar();
    cuadros(&app, 1);
    let ahora = borde(&app, 1280, 700);
    assert!((70..215).contains(&antes), "{antes}");
    assert!(antes.abs_diff(ahora) < 30, "{antes} y {ahora}");
    app.pasar(Duration::from_secs(1));
    assert_eq!(borde(&app, 1280, 700), 221);
}

#[test]
fn en_una_ventana_angosta_el_lateral_sale_encima_y_se_va() {
    let app = App::abrir(640, |almacen| {
        rutina(almacen, "Leer");
    });
    let datos = app.ventana.global::<DatosLateral>();
    let abrir = || {
        app.tocar(31.0, 812.0);
        app.pasar(Duration::from_secs(1));
        assert!(datos.get_encima() && !datos.get_cerrado());
    };
    let sin_nada = app.dibujar();
    abrir();
    app.guardar("lateral-encima");
    let punto = |x: usize, y: usize| y * 640 + x;
    let abierto = app.dibujar();
    // Lo de más allá sigue en su sitio.
    let lejos = |imagen: &[Rgb8Pixel]| imagen[punto(420, 60)..punto(640, 60)].to_vec();
    assert_eq!(lejos(&sin_nada), lejos(&abierto));
    app.tecla(Key::Escape);
    assert!(!datos.get_encima());

    abrir();
    app.tocar(600.0, 830.0);
    assert!(!datos.get_encima());

    abrir();
    app.tocar(110.0, 119.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
    assert!(!datos.get_encima());
    // Lo de la ventana ancha no cambió.
    app.pasar(Duration::from_secs(2));
    assert!(
        !app.ctx
            .leer(|almacen, _| almacen.lateral_cerrado())
            .unwrap()
    );
}

#[test]
fn ctrl_b_abre_y_cierra_el_lateral_menos_al_escribir_una_nota() {
    let app = App::abrir(1280, |_| {});
    let datos = app.ventana.global::<DatosLateral>();
    let control = |evento: fn(SharedString) -> WindowEvent| {
        app.evento(evento(Key::Control.into()));
    };
    let ctrl_b = || {
        control(|text| WindowEvent::KeyPressed { text });
        lateral::atajo(&app.ventana);
        control(|text| WindowEvent::KeyReleased { text });
    };
    // Sin nadie con el teclado también sirve.
    ctrl_b();
    assert!(datos.get_cerrado());
    ctrl_b();
    assert!(!datos.get_cerrado());

    let notas = app.ventana.global::<crate::DatosNotas>();
    app.ventana.global::<Navegacion>().invoke_ir(Seccion::Notas);
    notas.invoke_nueva_nota(SharedString::default());
    app.pasar(Duration::from_secs(1));
    notas.invoke_al_texto();
    notas.set_pide(crate::PideNotas::Texto);
    app.pasar(Duration::from_secs(1));
    ctrl_b();
    assert!(!datos.get_cerrado());
}

#[test]
fn la_ficha_nace_de_lo_que_se_toco_y_vuelve_ahi() {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    let navegacion = app.ventana.global::<Navegacion>();
    navegacion.invoke_ir(Seccion::Tareas);
    app.pasar(Duration::from_secs(1));
    let id = app
        .ctx
        .leer(|almacen, ahora| Ok(almacen.en_proceso(ahora)?[0].id));
    let id = id.unwrap().to_string();
    let sin_nada = app.dibujar();
    let ficha = app.ventana.global::<crate::DatosFicha>();
    let toque = app.ventana.global::<crate::Toque>();
    let tareas = app.ventana.global::<crate::DatosTareas>();

    // Abajo a la izquierda, sobre el negro del lateral, donde la ficha se nota.
    toque.invoke_en(8.0, 600.0, 200.0, 80.0, 12.0);
    tareas.invoke_abrir(id.as_str().into());
    cuadros(&app, 3);
    let cerca = ([20, 200], [620, 670]);
    // A la derecha de la tarjeta, que se marca mientras está abierta.
    let lejos = ([910, 1250], [30, 200]);
    let al_nacer = app.dibujar();
    let nacio = cambian(&sin_nada, &al_nacer, cerca.0, cerca.1);
    assert!(nacio > 3000, "{nacio}");
    assert_eq!(cambian(&sin_nada, &al_nacer, lejos.0, lejos.1), 0);
    app.pasar(Duration::from_secs(1));
    let abierta = app.dibujar();
    assert_eq!(cambian(&sin_nada, &abierta, cerca.0, cerca.1), 0);
    let llego = cambian(&sin_nada, &abierta, lejos.0, lejos.1);
    assert!(llego > 3000, "{llego}");

    ficha.invoke_cerrar();
    let vuelve = (0..30).map(|_| {
        cuadros(&app, 1);
        cambian(&sin_nada, &app.dibujar(), cerca.0, cerca.1)
    });
    let vuelve = vuelve.max().unwrap();
    assert!(vuelve > 3000, "{vuelve}");
    app.pasar(Duration::from_secs(1));
    assert!(!ficha.get_presente());
    assert_eq!(cambian(&sin_nada, &app.dibujar(), cerca.0, cerca.1), 0);
}

#[test]
fn una_carpeta_se_abre_fila_por_fila_y_se_cierra_sin_dejar_nada() {
    let app = App::abrir(1280, |almacen| {
        let ahora = reloj::ahora();
        let (casa, _) = almacen.crear_carpeta("Casa", None, &ahora).unwrap();
        for i in 0..4 {
            let nombre = format!("Nota {i}");
            almacen
                .crear_nota(&nombre, Some(casa), None, &ahora)
                .unwrap();
        }
    });
    app.ventana.global::<Navegacion>().invoke_ir(Seccion::Notas);
    app.pasar(Duration::from_secs(1));
    let notas = app.ventana.global::<crate::DatosNotas>();
    let filas = || notas.get_arbol().iter().collect::<Vec<_>>();
    let casa = filas()[0].id.clone();
    // Llega abierta: es la de la nota que se lee.
    notas.invoke_alternar_carpeta(casa.clone());
    app.pasar(Duration::from_secs(1));
    assert_eq!(filas().len(), 1);
    notas.invoke_alternar_carpeta(casa.clone());
    let entran: Vec<_> = filas().iter().map(|f| f.entra).collect();
    assert_eq!(entran, [0, 1, 2, 3, 4]);
    app.pasar(Duration::from_secs(1));

    // Al cerrarla, las de adentro solo se siguen dibujando un momento.
    let idas = || notas.get_arbol_ido().row_count();
    notas.invoke_alternar_carpeta(casa.clone());
    assert_eq!((filas().len(), idas()), (1, 4));
    // Se arrepiente antes de que terminen de irse.
    app.pasar(Duration::from_millis(50));
    notas.invoke_alternar_carpeta(casa);
    assert_eq!(filas().len(), 5);
    app.pasar(Duration::from_secs(1));
    assert_eq!((filas().len(), idas()), (5, 0));
}

#[test]
fn la_tarjeta_se_va_con_su_ficha_y_reaparece_al_cerrar() {
    let app = App::abrir(1280, |almacen| tareas_en_proceso(almacen, 1));
    app.ventana
        .global::<Navegacion>()
        .invoke_ir(Seccion::Tareas);
    app.pasar(Duration::from_secs(1));
    // Cuántos puntos se distinguen del fondo donde está la tarjeta.
    let escrito = || {
        let imagen = app.dibujar();
        let zona = (125..150).flat_map(|y| (610..780).map(move |x| y * 1280 + x));
        zona.filter(|i| imagen[*i].b > 0x40).count()
    };
    assert!(escrito() > 100);

    // Al lado del título no se abre nada, y la tarjeta sigue ahí.
    let ficha = app.ventana.global::<crate::DatosFicha>();
    tocar_ya(&app, 640.0, 160.0);
    cuadros(&app, 2);
    assert!(!ficha.get_presente() && escrito() > 100);

    tocar_ya(&app, 625.0, 137.0);
    app.pasar(Duration::from_secs(1));
    assert!(ficha.get_presente());
    assert_eq!(escrito(), 0);

    ficha.invoke_cerrar();
    app.pasar(Duration::from_secs(1));
    assert!(!ficha.get_presente() && escrito() > 100);
}

#[test]
fn la_marca_blanca_viaja_a_la_opcion_elegida() {
    let app = App::abrir(1280, |_| {});
    app.ventana
        .global::<Navegacion>()
        .invoke_ir(Seccion::Tareas);
    app.pasar(Duration::from_secs(1));
    // De dónde a dónde va lo blanco, por encima de las letras.
    let blanco = || {
        let imagen = app.dibujar();
        let fila = &imagen[27 * 1280 + 310..27 * 1280 + 530];
        let de = fila.iter().position(|p| p.b > 0xD0).unwrap();
        let a = fila.iter().rposition(|p| p.b > 0xD0).unwrap();
        (de, a)
    };
    let (de, a) = blanco();
    app.ventana
        .global::<crate::DatosTareas>()
        .invoke_ver("mes".into());
    cuadros(&app, 5);
    let (medio, _) = blanco();
    app.pasar(Duration::from_secs(1));
    let (fin, tope) = blanco();
    assert!(de < medio && medio < fin, "{de}, {medio}, {fin}");
    assert!(fin > a && tope > fin, "{fin} a {tope}");
}
