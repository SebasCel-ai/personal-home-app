//! El lateral: las rutinas que tocan hoy, con sus últimas seis semanas, y si se
//! dejó abierto o en íconos.

use std::{cell::Cell, rc::Rc, time::Duration};

use chrono::{Days, NaiveDate};
use nucleo::{Rutina, rutinas::EstadoDia};
use slint::{
    ComponentHandle, ModelRc, Timer, TimerMode, VecModel,
    platform::{WindowEvent, WindowEventDispatchResult},
    winit_030::winit::{
        event::{ElementState, WindowEvent as Evento},
        keyboard::Key,
    },
};

use crate::{
    DatosLateral, DatosPomodoro, RutinaLateral, VentanaPrincipal, contexto::Contexto, formato,
    modelos::igualar, pantallas::rutinas_frase::al_lado,
};

const DIAS: u64 = 42;
/// Guardar espera a que el lateral termine de moverse, para no trabarlo.
const GUARDA: Duration = Duration::from_millis(700);

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let datos = ventana.global::<DatosLateral>();
    let filas = Rc::new(VecModel::default());
    datos.set_rutinas(ModelRc::from(filas.clone()));

    ctx.al_refrescar(move |_, almacen, ahora| {
        let hoy = ahora.dia;
        let rutinas = almacen.rutinas()?;
        let suyas = rutinas.iter().filter(|r| r.toca(hoy));
        igualar(&filas, suyas.map(|r| fila(r, hoy)));
        Ok(())
    });

    let c = ctx.clone();
    datos.on_marcar(move |id, hecha| {
        if let Ok(id) = id.parse() {
            c.cambiar(|almacen, ahora| almacen.marcar_rutina(id, ahora.dia, hecha, ahora));
        }
    });
    let c = ctx.clone();
    datos.on_empezar(move |id| {
        if let Ok(id) = id.parse() {
            c.tomar(id);
        }
    });
    recordar(ctx, &datos);
}

/// Si se dejó en íconos. Lo que se guarda es lo último que se eligió.
fn recordar(ctx: &Contexto, datos: &DatosLateral) {
    datos.set_cerrado(
        ctx.leer(|almacen, _| almacen.lateral_cerrado())
            .unwrap_or_default(),
    );
    let falta = Rc::new(Cell::new(None));
    let guardar = {
        let (ctx, falta) = (ctx.clone(), falta.clone());
        move || {
            if let Some(cerrado) = falta.take() {
                ctx.cambiar(|almacen, ahora| almacen.guardar_lateral(cerrado, ahora));
            }
        }
    };
    ctx.al_cerrar(guardar.clone());
    let espera = Timer::default();
    datos.on_guardar(move |cerrado| {
        falta.set(Some(cerrado));
        espera.start(TimerMode::SingleShot, GUARDA, guardar.clone());
    });
}

/// Si es Ctrl+B. Mantenerla no cuenta otra vez.
pub fn es_atajo(evento: &Evento) -> bool {
    let Evento::KeyboardInput {
        event,
        is_synthetic: false,
        ..
    } = evento
    else {
        return false;
    };
    // Con Ctrl, Windows entrega la B como este carácter.
    event.state == ElementState::Pressed
        && !event.repeat
        && event.text.as_deref() == Some("\u{2}")
        && matches!(&event.logical_key, Key::Character(letra) if letra.eq_ignore_ascii_case("b"))
}

/// Abre o cierra el lateral, salvo que quien tiene el teclado use la B: en una
/// nota es negrita.
pub fn atajo(ventana: &VentanaPrincipal) {
    let pulsada = WindowEvent::KeyPressed { text: "b".into() };
    let quien = ventana.window().dispatch_event_with_result(pulsada);
    if matches!(quien, Ok(WindowEventDispatchResult::Rejected))
        && !ventana.global::<DatosPomodoro>().get_abierto()
    {
        ventana.global::<DatosLateral>().invoke_alternar();
    }
}

fn fila(rutina: &Rutina, hoy: NaiveDate) -> RutinaLateral {
    let primero = hoy - Days::new(DIAS - 1);
    let dias: Vec<_> = primero
        .iter_days()
        .take(DIAS as usize)
        .map(|dia| rutina.estado(dia, hoy))
        .collect();
    let puntos = |cual: EstadoDia, radio: f32| {
        let suyos = dias
            .iter()
            .enumerate()
            .filter(|(_, estado)| **estado == cual);
        formato::puntos(suyos.map(|(i, _)| centro(i)), radio)
    };
    let hecha = rutina.hecha(hoy);
    let (x, y) = centro(DIAS as usize - 1);
    RutinaLateral {
        id: rutina.id.to_string().into(),
        nombre: rutina.nombre.as_str().into(),
        inicial: rutina.nombre.chars().take(1).collect::<String>().into(),
        hora: al_lado(rutina, hoy).into(),
        hecha,
        empezable: !hecha && rutina.hora.is_none() && !rutina.en_proceso(hoy),
        libres: puntos(EstadoDia::NoToca, 1.2).into(),
        faltas: puntos(EstadoDia::SinHacer, 3.5).into(),
        hechas: puntos(EstadoDia::Hecha, 3.5).into(),
        // Dos círculos en sentidos opuestos dejan el aro hueco.
        aro: if hecha {
            Default::default()
        } else {
            let (fuera, dentro) = (3.8, 2.4);
            let hueco = format!(
                "M{} {y}a{dentro} {dentro} 0 1 1 {} 0a{dentro} {dentro} 0 1 1 -{} 0z",
                x - dentro,
                dentro * 2.0,
                dentro * 2.0,
            );
            (formato::puntos([(x, y)], fuera) + &hueco).into()
        },
    }
}

/// Tres filas de dos semanas, con un respiro entre una y otra.
fn centro(i: usize) -> (f32, f32) {
    let (columna, fila) = (i % 14, i / 14);
    let respiro = if columna > 6 { 4 } else { 0 };
    ((columna * 12 + respiro + 4) as f32, (fila * 13 + 4) as f32)
}
