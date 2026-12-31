//! Rutinas con ratón y teclado, en la ventana completa.

use std::time::Duration;

use chrono::{Datelike, Days, NaiveDate, NaiveTime, Weekday};
use nucleo::{Almacen, DiasSemana, Id, Momento, Repeticion, Rutina, rutinas::EstadoDia};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize,
    platform::{Key, PointerEventButton, WindowEvent},
};

use super::proximos;
use crate::{DatosAviso, DatosLateral, DatosRutinas, Seccion, pruebas::App, reloj};

type Punto = (f32, f32);

/// El botón ＋ a 1280.
const MAS: Punto = (1240.0, 39.0);
/// Donde no hay nada.
const NADA: Punto = (600.0, 780.0);
// El menú de crear a 1280.
const TODOS: Punto = (954.0, 190.0);
const ENTRE_SEMANA: Punto = (1061.0, 190.0);
const DE_POR_MEDIO: Punto = (1176.0, 190.0);
const CIERTOS_DIAS: Punto = (930.0, 226.0);
const OTRA: Punto = (990.0, 226.0);
/// El + de la primera línea con «Día de por medio».
const DESPUES: Punto = (1223.0, 269.0);
/// El primer día de la semana; los otros van cada 49,33.
const DIA_NUEVO: Punto = (922.0, 275.0);
/// Con los días a la vista. Sin ellos, 52 más arriba.
const A_UNA_HORA: Punto = (1036.0, 359.0);
const CREAR: Punto = (1180.0, 472.0);

fn bajar((x, y): Punto, cuanto: f32) -> Punto {
    (x, y + cuanto)
}

fn tocar(app: &App, (x, y): Punto) {
    app.tocar(x, y);
}

fn escribir(app: &App, texto: &str) {
    for letra in texto.chars() {
        app.tecla(letra);
    }
}

fn datos(app: &App) -> DatosRutinas<'_> {
    app.ventana.global::<DatosRutinas>()
}

fn hoy() -> NaiveDate {
    reloj::ahora().dia
}

fn hace(dias: u64) -> Momento {
    let ahora = reloj::ahora();
    Momento {
        dia: ahora.dia - Days::new(dias),
        utc: ahora.utc - chrono::TimeDelta::days(dias as i64),
        ..ahora
    }
}

fn a_las(hora: u32, minuto: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(hora, minuto, 0)
}

fn rutinas(app: &App) -> Vec<Rutina> {
    app.ctx.leer(|almacen, _| almacen.rutinas()).unwrap()
}

fn suya(app: &App, id: Id) -> Rutina {
    rutinas(app).into_iter().find(|r| r.id == id).unwrap()
}

/// Los nombres, de arriba abajo.
fn nombres(app: &App) -> Vec<String> {
    let mut filas: Vec<_> = datos(app).get_filas().iter().collect();
    filas.sort_by_key(|fila| fila.lugar);
    filas.into_iter().map(|fila| fila.nombre.into()).collect()
}

/// El centro de ese día en la fila de ese puesto, a 1280. El 13 es hoy.
fn punto(puesto: usize, dia: usize) -> Punto {
    (524.0 + 46.0 * dia as f32, 177.0 + 63.0 * puesto as f32)
}

/// El nombre de la fila de ese puesto.
fn nombre(puesto: usize) -> Punto {
    (290.0, 169.0 + 63.0 * puesto as f32)
}

/// Leer desde hace 41 días y Correr desde hace 20, todos los días.
fn con_rutinas(ancho: u32) -> (App, Id, Id) {
    let mut ids = None;
    let app = App::abrir(ancho, |almacen: &mut Almacen| {
        let mut crear = |nombre, dias| {
            let creada = almacen.crear_rutina(nombre, DiasSemana::TODOS, None, &hace(dias));
            creada.unwrap().0
        };
        ids = Some((crear("Leer", 41), crear("Correr", 20)));
    });
    app.ctx.ir(Seccion::Rutinas, None);
    app.pasar(Duration::from_millis(400));
    let (leer, correr) = ids.unwrap();
    (app, leer, correr)
}

#[test]
fn un_dia_se_marca_se_corrige_y_se_deshace() {
    let (app, leer, _) = con_rutinas(1280);
    tocar(&app, punto(0, 13));
    assert!(suya(&app, leer).hecha(hoy()));
    // Lo de hoy no se avisa: se corrige con otro toque.
    assert_eq!(app.aviso(), None);
    tocar(&app, punto(0, 13));
    assert!(!suya(&app, leer).hecha(hoy()));

    let antier = hoy() - Days::new(2);
    tocar(&app, punto(0, 11));
    assert!(suya(&app, leer).hecha(antier));
    let (dice, accion) = app.aviso().unwrap();
    assert!(dice.starts_with("Leer, ") && dice.ends_with(": hecha"));
    assert_eq!(accion, "Deshacer");
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert!(!suya(&app, leer).hecha(antier));

    // Con el teclado: anteriores, el nombre y el primer día.
    tocar(&app, punto(0, 0));
    assert!(suya(&app, leer).hecha(hoy() - Days::new(13)));
}

#[test]
fn la_cuenta_es_del_mes_que_se_ve() {
    let (app, leer, _) = con_rutinas(1280);
    let cuenta = |app: &App| datos(app).get_filas().row_data(0).unwrap().cuenta;
    let numero = hoy().day();
    let tocaban = numero.min(42);
    assert_eq!(cuenta(&app), format!("0 de {tocaban}"));
    tocar(&app, punto(0, 13));
    assert_eq!(cuenta(&app), format!("1 de {tocaban}"));

    // Atrás de 14 en 14, hasta el primer día con rutinas.
    tocar(&app, (277.0, 118.0));
    let ultimo = hoy() - Days::new(14);
    let numero = |app: &App| datos(app).get_dias().row_data(13).unwrap().numero;
    assert_eq!(numero(&app), ultimo.day().to_string());
    assert!(datos(&app).get_hay_siguientes());
    tocar(&app, punto(0, 13));
    assert!(suya(&app, leer).hecha(ultimo));
    tocar(&app, (277.0, 118.0));
    assert_eq!(datos(&app).get_anteriores(), 13);
    // Ya no hay más atrás.
    tocar(&app, (277.0, 118.0));
    assert_eq!(datos(&app).get_anteriores(), 13);
    // Correr no existía: sus días no se pueden tocar.
    let marcas = datos(&app).get_marcas();
    assert!((14..28).all(|i| !marcas.row_data(i).unwrap().toca));
    for _ in 0..3 {
        tocar(&app, (305.0, 118.0));
    }
    assert_eq!(numero(&app), hoy().day().to_string());
    assert!(!datos(&app).get_hay_siguientes());
}

#[test]
fn a_media_pantalla_se_ven_siete_dias() {
    let (app, leer, _) = con_rutinas(640);
    tocar(&app, (256.0, 173.0));
    assert!(suya(&app, leer).hecha(hoy() - Days::new(6)));
    tocar(&app, (113.0, 114.0));
    tocar(&app, (508.0, 173.0));
    assert!(suya(&app, leer).hecha(hoy() - Days::new(7)));
    // El menú y la edición caben.
    tocar(&app, (148.0, 165.0));
    app.guardar("rutinas-editar-640");
    tocar(&app, (593.0, 218.0));
    assert_eq!(rutinas(&app).len(), 1);
    tocar(&app, (600.0, 39.0));
    app.guardar("rutinas-nueva-640");
    assert!(datos(&app).get_creando());
}

#[test]
fn se_crea_una_con_el_teclado() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    assert_eq!(datos(&app).get_comun(), 0);
    assert!(!datos(&app).get_se_puede_crear());
    // Sin nombre, Entrar no hace nada.
    app.tecla(Key::Return);
    assert!(datos(&app).get_creando());
    escribir(&app, "leer");
    assert_eq!(
        datos(&app).get_frase(),
        "Ya tienes una rutina con ese nombre."
    );
    app.tecla(Key::Return);
    assert_eq!(rutinas(&app).len(), 2);
    escribir(&app, " más");
    assert_eq!(
        datos(&app).get_frase(),
        proximos(DiasSemana::TODOS.into(), hoy())
    );
    app.tecla(Key::Return);
    assert!(!datos(&app).get_creando());
    let nueva = rutinas(&app).pop().unwrap();
    assert_eq!(
        (nueva.nombre.as_str(), nueva.repite, nueva.hora),
        ("leer más", DiasSemana::TODOS.into(), None)
    );
    let aviso = ("leer más ya está en tus rutinas".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(aviso));
    assert_eq!(nombres(&app), ["Leer", "Correr", "leer más"]);
    // Solo cuenta desde hoy.
    let ayer = hoy() - Days::new(1);
    assert_eq!(nueva.estado(ayer, hoy()), EstadoDia::NoToca);
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(rutinas(&app).len(), 2);
}

#[test]
fn se_crea_una_con_dias_y_hora() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    escribir(&app, "Gimnasio");
    tocar(&app, CIERTOS_DIAS);
    // Empieza con solo el de hoy. Quedan lunes, miércoles y viernes.
    let de_hoy = hoy().weekday().num_days_from_monday();
    for dia in 0..7 {
        if (dia == de_hoy) != [0, 2, 4].contains(&dia) {
            tocar(&app, (DIA_NUEVO.0 + 49.33 * dia as f32, DIA_NUEVO.1));
        }
    }
    tocar(&app, A_UNA_HORA);
    assert!(!datos(&app).get_se_puede_crear());
    // Minutos sin hora no es una hora.
    app.tecla(Key::RightArrow);
    escribir(&app, "30");
    assert!(datos(&app).get_hay_error());
    app.tecla(Key::Backspace);
    app.tecla(Key::LeftArrow);
    escribir(&app, "1800");
    assert!(!datos(&app).get_hay_error());
    app.guardar("rutinas-nueva");
    tocar(&app, CREAR);
    let nueva = rutinas(&app).pop().unwrap();
    let dias = DiasSemana::de(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]);
    assert_eq!((nueva.repite, nueva.hora), (dias.into(), a_las(18, 0)));
    // Con hora va arriba.
    assert_eq!(nombres(&app), ["Gimnasio", "Leer", "Correr"]);
}

#[test]
fn los_atajos_y_la_hora_cualquiera() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    let botones = [ENTRE_SEMANA, DE_POR_MEDIO, CIERTOS_DIAS, OTRA, TODOS];
    for (boton, comun) in botones.into_iter().zip([1, 2, 3, 4, 0]) {
        tocar(&app, boton);
        assert_eq!(datos(&app).get_comun(), comun);
    }
    tocar(&app, bajar(A_UNA_HORA, -52.0));
    assert!(datos(&app).get_con_hora());
    // Con flechas.
    app.tecla(Key::DownArrow);
    assert_eq!(datos(&app).get_hora(), "23");
    tocar(&app, (944.0, 307.0));
    assert!(!datos(&app).get_con_hora());
}

#[test]
fn el_menu_se_cierra_sin_crear_nada() {
    let (app, ..) = con_rutinas(1280);
    let creando = |app: &App| datos(app).get_creando();
    // El mismo botón, Escape, Cancelar o tocar fuera.
    for cierra in [MAS, NADA, (1076.0, 420.0)] {
        tocar(&app, MAS);
        assert!(creando(&app));
        tocar(&app, cierra);
        assert!(!creando(&app), "{cierra:?}");
    }
    tocar(&app, MAS);
    app.tecla(Key::Escape);
    assert!(!creando(&app));
    // Con un nombre escrito, tocar fuera no lo pierde.
    tocar(&app, MAS);
    escribir(&app, "Nadar");
    tocar(&app, NADA);
    assert!(creando(&app));
    assert_eq!(datos(&app).get_nombre_nuevo(), "Nadar");
    // Vacío, el toque llega a lo de abajo.
    tocar(&app, MAS);
    tocar(&app, MAS);
    assert_eq!(datos(&app).get_nombre_nuevo(), "");
    tocar(&app, punto(0, 0));
    assert!(!creando(&app));
    assert_eq!(rutinas(&app).len(), 2);
    assert_eq!(rutinas(&app)[0].hechas.len(), 1);
}

#[test]
fn se_cambia_el_nombre_y_vacio_conserva_el_que_tenia() {
    let (app, leer, _) = con_rutinas(1280);
    tocar(&app, nombre(0));
    app.guardar("rutinas-editar");
    assert_eq!(datos(&app).get_abierta(), leer.to_string());
    tocar(&app, (420.0, 230.0));
    for _ in 0..4 {
        app.tecla(Key::Backspace);
    }
    // Un rato vacío no trae de vuelta el de antes.
    app.pasar(Duration::from_secs(3));
    assert_eq!(datos(&app).get_nombre(), "");
    assert_eq!(app.aviso(), None);
    assert_eq!(suya(&app, leer).nombre, "Leer");
    escribir(&app, "Libro");
    app.tecla(Key::Return);
    assert_eq!(datos(&app).get_abierta(), "");
    assert_eq!(suya(&app, leer).nombre, "Libro");
    assert_eq!(nombres(&app), ["Libro", "Correr"]);
}

#[test]
fn cambiar_los_dias_vale_desde_hoy() {
    let (app, leer, _) = con_rutinas(1280);
    tocar(&app, nombre(0));
    // El botón del día de hoy de la semana.
    let de_hoy = hoy().weekday().num_days_from_monday() as f32;
    let ayer = hoy() - Days::new(1);
    tocar(&app, (462.0 + 31.0 * de_hoy, 230.0));
    let rutina = suya(&app, leer);
    assert!(!rutina.toca(hoy()) && rutina.toca(hoy() - Days::new(7)) && rutina.toca(ayer));
    assert!(!datos(&app).get_marcas().row_data(13).unwrap().toca);
    // En el lateral de hoy ya no sale.
    let lateral = app.ventana.global::<DatosLateral>().get_rutinas();
    assert_eq!(lateral.row_count(), 1);
    for dia in 0..7 {
        if dia as f32 != de_hoy {
            tocar(&app, (462.0 + 31.0 * dia as f32, 230.0));
        }
    }
    // El último no se puede quitar.
    assert_eq!(app.aviso().unwrap().0, "Deja al menos un día");
    assert!(!proximos(suya(&app, leer).repite, hoy()).is_empty());
    // El pasado sigue igual.
    assert!((1..14).all(|i| suya(&app, leer).toca(hoy() - Days::new(i))));
}

#[test]
fn la_hora_se_pone_se_cambia_y_se_quita() {
    let (app, _, correr) = con_rutinas(1280);
    tocar(&app, nombre(1));
    let mas_hora = (706.0, 293.0);
    tocar(&app, mas_hora);
    app.guardar("rutinas-hora");
    // Sin escribir nada no pasa nada.
    tocar(&app, NADA);
    assert!(!datos(&app).get_con_hora());
    assert_eq!(app.aviso(), None);

    tocar(&app, mas_hora);
    escribir(&app, "630");
    // Todavía no se mueve de lugar.
    assert_eq!(nombres(&app), ["Leer", "Correr"]);
    app.tecla(Key::Return);
    assert_eq!(suya(&app, correr).hora, a_las(6, 30));
    assert_eq!(nombres(&app), ["Correr", "Leer"]);
    assert_eq!(datos(&app).get_editada(), 0);
    let fila = |app: &App| datos(app).get_filas().row_data(1).unwrap();
    assert_eq!(fila(&app).lado, "06:30");

    // Subió con su edición. Las flechas cambian la parte elegida.
    let hora = (695.0, 230.0);
    tocar(&app, hora);
    app.tecla(Key::UpArrow);
    app.tecla(Key::Escape);
    assert_eq!(datos(&app).get_hora(), "06");
    assert_ne!(datos(&app).get_abierta(), "");
    tocar(&app, hora);
    app.tecla(Key::UpArrow);
    tocar(&app, NADA);
    assert_eq!(suya(&app, correr).hora, a_las(7, 30));

    // Solo minutos: se avisa y queda la de antes.
    tocar(&app, hora);
    app.tecla(Key::Backspace);
    tocar(&app, NADA);
    assert_eq!(
        app.aviso().unwrap().0,
        "Esa hora no existe. Prueba con 14:00"
    );
    assert_eq!(suya(&app, correr).hora, a_las(7, 30));

    // Quitarla la baja otra vez.
    tocar(&app, (748.0, 230.0));
    assert_eq!(suya(&app, correr).hora, None);
    assert!(!datos(&app).get_con_hora());
    assert_eq!(nombres(&app), ["Leer", "Correr"]);
}

#[test]
fn salir_con_la_hora_a_medias_la_guarda() {
    let (app, leer, _) = con_rutinas(1280);
    tocar(&app, nombre(0));
    tocar(&app, (706.0, 230.0));
    escribir(&app, "21");
    tocar(&app, (110.0, 83.0));
    assert_eq!(app.seccion(), Seccion::Home);
    assert_eq!(suya(&app, leer).hora, a_las(21, 0));
}

#[test]
fn borrar_se_deshace_y_vuelve_abierta() {
    let (app, leer, _) = con_rutinas(1280);
    tocar(&app, nombre(0));
    tocar(&app, (1223.0, 230.0));
    assert_eq!(nombres(&app), ["Correr"]);
    let aviso = ("Se borró la rutina".into(), "Deshacer".into());
    assert_eq!(app.aviso(), Some(aviso));
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(nombres(&app), ["Leer", "Correr"]);
    assert_eq!(datos(&app).get_abierta(), leer.to_string());
    assert_eq!(datos(&app).get_nombre(), "Leer");
}

#[test]
fn desde_el_lateral_se_abre_y_escape_la_cierra() {
    let (app, _, correr) = con_rutinas(1280);
    app.ctx.ir(Seccion::Tareas, None);
    app.pasar(Duration::from_millis(400));
    // La segunda del lateral.
    app.tocar(50.0, 433.0);
    assert_eq!(app.seccion(), Seccion::Rutinas);
    assert_eq!(datos(&app).get_abierta(), correr.to_string());
    // En esta pantalla el lateral no las muestra.
    app.tocar(188.0, 353.0);
    assert!(!rutinas(&app).iter().any(|r| r.hecha(hoy())));
    app.tecla(Key::Escape);
    assert_eq!(datos(&app).get_abierta(), "");
    // Tocar su nombre la abre y la cierra.
    tocar(&app, nombre(1));
    assert_eq!(datos(&app).get_abierta(), correr.to_string());
    tocar(&app, nombre(1));
    assert_eq!(datos(&app).get_abierta(), "");
}

fn cada_dos(inicio: NaiveDate) -> Repeticion {
    Repeticion::Dias { cada: 2, inicio }
}

#[test]
fn se_crea_una_de_dia_de_por_medio_desde_manana() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    escribir(&app, "Correr más");
    tocar(&app, DE_POR_MEDIO);
    assert_eq!(datos(&app).get_frase(), proximos(cada_dos(hoy()), hoy()));
    tocar(&app, DESPUES);
    let manana = hoy() + Days::new(1);
    assert_eq!(datos(&app).get_frase(), proximos(cada_dos(manana), hoy()));
    tocar(&app, bajar(CREAR, -6.0));
    assert_eq!(rutinas(&app).pop().unwrap().repite, cada_dos(manana));
    // Hoy no toca: no está en el lateral ni tiene círculo.
    let lateral = app.ventana.global::<DatosLateral>().get_rutinas();
    assert_eq!(lateral.row_count(), 2);
    let marcas = datos(&app).get_marcas();
    assert!(!marcas.row_data(2 * 14 + 13).unwrap().toca);
}

#[test]
fn otra_espera_a_que_se_elija_y_las_de_la_semana_llevan_su_cuenta() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    escribir(&app, "Nadar");
    tocar(&app, OTRA);
    assert!(!datos(&app).get_se_puede_crear() && !datos(&app).get_hay_error());
    app.tecla(Key::Return);
    assert!(datos(&app).get_creando());
    // Veces por semana: 3, y una más.
    tocar(&app, (965.0, 306.0));
    assert!(datos(&app).get_se_puede_crear());
    tocar(&app, (1223.0, 349.0));
    app.tecla(Key::Return);
    let nadar = || rutinas(&app).pop().unwrap();
    assert_eq!(nadar().repite, Repeticion::Veces(4));
    let lateral = || app.ventana.global::<DatosLateral>().get_rutinas();
    assert_eq!(lateral().row_data(2).unwrap().hora, "0/4");
    tocar(&app, punto(2, 13));
    assert_eq!(lateral().row_data(2).unwrap().hora, "1/4");
    let fila = datos(&app).get_filas().row_data(2).unwrap();
    assert_eq!(fila.lado, "1/4 por semana");
}

#[test]
fn dejar_el_boton_apretado_sigue_sumando() {
    let (app, ..) = con_rutinas(1280);
    tocar(&app, MAS);
    escribir(&app, "Nadar");
    tocar(&app, OTRA);
    tocar(&app, (1072.0, 306.0));
    let dia = || datos(&app).get_pasos().row_data(0).unwrap().valor;
    let antes: u32 = dia().parse().unwrap();
    let position = LogicalPosition::new(1223.0, 393.0);
    let button = PointerEventButton::Left;
    app.evento(WindowEvent::PointerMoved { position });
    app.evento(WindowEvent::PointerPressed { position, button });
    app.pasar(Duration::from_secs(2));
    let apretado: u32 = dia().parse().unwrap();
    assert!((apretado + 31 - antes) % 31 >= 3, "{antes} {apretado}");
    app.evento(WindowEvent::PointerReleased { position, button });
    let suelto = dia();
    app.pasar(Duration::from_secs(1));
    assert_eq!(dia(), suelto);
}

#[test]
fn al_editarla_cada_toque_vale_desde_hoy() {
    let (app, leer, _) = con_rutinas(1280);
    let datos = datos(&app);
    tocar(&app, nombre(0));
    tocar(&app, (776.0, 229.0));
    assert!(datos.get_eligiendo());
    tocar(&app, (736.0, 290.0));
    let rutina = suya(&app, leer);
    assert_eq!(rutina.repite, cada_dos(hoy()));
    assert_eq!(datos.get_como(), "Día de por medio");
    assert!((1..14).all(|i| rutina.toca(hoy() - Days::new(i))));
    assert!(!rutina.toca(hoy() + Days::new(1)));
    // «Otra…» muestra más, y nada cambia hasta elegir.
    tocar(&app, (559.0, 326.0));
    assert_eq!(suya(&app, leer).repite, cada_dos(hoy()));
    // Tocar fuera solo cierra el menú, aunque debajo haya un día.
    tocar(&app, punto(0, 3));
    assert!(!datos.get_eligiendo());
    assert!(suya(&app, leer).hechas.is_empty());
    // Escape, de a una cosa.
    tocar(&app, (507.0, 229.0));
    assert!(datos.get_eligiendo());
    app.tecla(Key::Escape);
    assert!(!datos.get_eligiendo());
    assert_eq!(datos.get_abierta(), leer.to_string());
    app.tecla(Key::Escape);
    assert_eq!(datos.get_abierta(), "");
}

/// Con la ventana lo más pequeña posible.
#[test]
fn el_menu_largo_se_desplaza_si_no_cabe() {
    let (app, ..) = con_rutinas(640);
    (*app).abrir(PhysicalSize::new(640, 480));
    let datos = datos(&app);
    datos.invoke_nueva();
    app.pasar(Duration::from_millis(400));
    escribir(&app, "Nadar");
    datos.invoke_elegir_comun(4);
    datos.invoke_elegir_otra(1);
    app.pasar(Duration::from_millis(400));
    let rueda = |delta_y| WindowEvent::PointerScrolled {
        position: LogicalPosition::new(430.0, 200.0),
        delta_x: 0.0,
        delta_y,
    };
    app.evento(rueda(-500.0));
    app.guardar("menu-bajo");
    // Cambiar a algo más corto lo deja a la vista.
    datos.invoke_elegir_comun(0);
    app.pasar(Duration::from_millis(400));
    app.guardar("menu-bajo-corto");
    datos.invoke_elegir_comun(4);
    datos.invoke_elegir_otra(1);
    app.pasar(Duration::from_millis(400));
    app.evento(rueda(-500.0));
    tocar(&app, (540.0, 425.0));
    let nueva = rutinas(&app).pop().unwrap();
    assert!(matches!(nueva.repite, Repeticion::Semanas { cada: 2, .. }));
}

fn de_todas(ancho: u32) {
    let app = App::abrir(ancho, |almacen: &mut Almacen| {
        let inicio = hoy() - Days::new(20);
        let mut crear = |nombre, repite: Repeticion, hora| {
            let creada = almacen.crear_rutina(nombre, repite, hora, &hace(20));
            creada.unwrap().0
        };
        crear("Correr", cada_dos(inicio), None);
        let dias = DiasSemana::LUNES_A_VIERNES;
        let cada = 2;
        crear(
            "Mercado",
            Repeticion::Semanas { dias, cada, inicio },
            a_las(9, 0),
        );
        crear("Pagar arriendo", Repeticion::Mes(hoy().day()), None);
        let nadar = crear("Nadar", Repeticion::Veces(3), None);
        for atras in [0, 8, 10] {
            let dia = hoy() - Days::new(atras);
            let ahora = &reloj::ahora();
            almacen.marcar_rutina(nadar, dia, true, ahora).unwrap();
        }
    });
    app.ctx.ir(Seccion::Rutinas, None);
    app.pasar(Duration::from_millis(400));
    app.guardar(&format!("tabla-{ancho}"));
    let lista = rutinas(&app);
    let marcas = datos(&app).get_marcas();
    let filas = datos(&app).get_filas();
    for (i, fila) in filas.iter().enumerate() {
        let rutina = lista.iter().find(|r| r.nombre == fila.nombre.as_str());
        for dia in 0..14 {
            let marca = marcas.row_data(i * 14 + dia).unwrap();
            let fecha = hoy() - Days::new(13 - dia as u64);
            // Un círculo vacío de otro día es siempre un fallo.
            let vacio = marca.toca && !marca.hecha && !marca.libre && dia != 13;
            let falla = rutina.unwrap().estado(fecha, hoy()) == EstadoDia::SinHacer;
            assert_eq!(vacio, falla, "{} {fecha}", fila.nombre);
        }
    }
    app.ctx.ir(Seccion::Home, None);
    app.pasar(Duration::from_millis(400));
    app.guardar(&format!("tabla-{ancho}-home"));
}

#[test]
fn los_dias_que_no_tocan_no_son_fallos() {
    de_todas(1280);
}

#[test]
fn a_media_pantalla_tampoco() {
    de_todas(640);
}

/// A 125 %, en una ventana de 1280 × 844.
#[test]
fn con_la_pantalla_ampliada_se_crea_y_se_edita() {
    let (app, leer, _) = con_rutinas(1280);
    // Sin dibujar antes de que tenga su tamaño.
    let escala = WindowEvent::ScaleFactorChanged { scale_factor: 1.25 };
    app.ventana.window().dispatch_event(escala);
    (*app).abrir(PhysicalSize::new(1600, 1055));
    tocar(&app, MAS);
    escribir(&app, "Correr más");
    tocar(&app, OTRA);
    tocar(&app, (1072.0, 306.0));
    app.guardar("menu-125");
    app.tecla(Key::Return);
    let nueva = rutinas(&app).pop().unwrap();
    assert_eq!(nueva.repite, Repeticion::Mes(hoy().day()));
    tocar(&app, nombre(0));
    tocar(&app, (776.0, 229.0));
    tocar(&app, (736.0, 290.0));
    app.guardar("editar-125");
    assert_eq!(suya(&app, leer).repite, cada_dos(hoy()));
}
