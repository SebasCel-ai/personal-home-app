//! Moon sigue activa sin su ventana, para que el bloqueo y el pomodoro no se
//! detengan. La X la esconde; el ícono junto al reloj la trae y la cierra.

use std::{cell::RefCell, path::Path};

use nucleo::ajustes::UnaVez;
use sistema::{
    bandeja::{Bandeja, Suceso},
    inicio::Inicio,
};
use slint::{CloseRequestResponse, ComponentHandle, Weak, winit_030::WinitWindowAccessor};

use crate::{VentanaPrincipal, bloqueo, contexto::Contexto};

struct Residente {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    bandeja: Option<Bandeja>,
    al_cerrar: AlCerrar,
}

/// Lo que hace la X.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlCerrar {
    Esconder,
    /// También se esconde, pero sin ícono y sin pasar nunca al frente.
    EsconderEnPrueba,
    /// En una captura no hay cómo volver a mostrarla.
    Salir,
}

thread_local! {
    static ACTUAL: RefCell<Option<Residente>> = const { RefCell::new(None) };
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal, mut al_cerrar: AlCerrar) {
    let mut bandeja = None;
    if al_cerrar == AlCerrar::Esconder {
        bandeja = Bandeja::nueva(ocurrio).ok();
        // Sin el ícono no se sabría que sigue ahí ni cómo cerrarla.
        if bandeja.is_none() {
            al_cerrar = AlCerrar::Salir;
        }
    }
    ACTUAL.set(Some(Residente {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        bandeja,
        al_cerrar,
    }));
    ventana.window().on_close_requested(|| {
        if esconder() {
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindowShown
        }
    });
}

fn con<T>(hacer: impl FnOnce(&Residente) -> T) -> Option<T> {
    ACTUAL.with_borrow(|actual| actual.as_ref().map(hacer))
}

/// Windows llama en medio de otras cosas, como un menú abierto. Solo el apagado
/// no puede esperar.
fn ocurrio(suceso: Suceso) {
    let _ = match suceso {
        Suceso::Abrir => slint::invoke_from_event_loop(abrir),
        Suceso::Salir => slint::invoke_from_event_loop(salir),
        Suceso::Apagado => {
            if let Some(ctx) = con(|r| r.ctx.clone()) {
                ctx.puede_cerrar();
                ctx.refrescar();
                ctx.cerrar();
            }
            Ok(())
        }
    };
}

/// Guarda lo escrito y el tiempo medido. Falso si algo quedó sin guardar: ya se
/// dijo en la ventana.
fn guardar(ctx: &Contexto) -> bool {
    let guardado = ctx.puede_cerrar();
    if guardado {
        ctx.refrescar();
    }
    guardado
}

/// Trae la ventana, también si está escondida o minimizada.
pub fn abrir() {
    let Some((Some(ventana), ctx, al_frente)) = con(|r| {
        let al_frente = r.al_cerrar == AlCerrar::Esconder;
        (r.ventana.upgrade(), r.ctx.clone(), al_frente)
    }) else {
        return;
    };
    // Al arrancar, Windows entrega la ventana un momento después.
    let _ = slint::spawn_local(async move {
        if ventana.window().winit_window().await.is_err() || ventana.show().is_err() {
            return;
        }
        if let Some(suya) = bloqueo::numero(ventana.window()).filter(|_| al_frente) {
            suya.traer_al_frente();
        }
        ctx.mirar_ventana();
    });
}

/// La X. Devuelve si la ventana se debe esconder.
fn esconder() -> bool {
    let Some((ctx, al_cerrar)) = con(|r| (r.ctx.clone(), r.al_cerrar)) else {
        return true;
    };
    if al_cerrar == AlCerrar::Salir {
        salir();
        return false;
    }
    if !guardar(&ctx) {
        return false;
    }
    let primera = ctx.cambiar(|almacen, ahora| almacen.primera_vez(UnaVez::Escondida, ahora));
    ctx.poner_a_la_vista(false);
    if primera == Some(true) {
        avisar(
            "Moon sigue aquí",
            "El bloqueo y el pomodoro no se detienen. Para cerrarla, clic derecho en la luna junto al reloj y «Salir».",
        );
    }
    true
}

fn salir() {
    let Some(ctx) = con(|r| r.ctx.clone()) else {
        return;
    };
    if !guardar(&ctx) {
        // Lo que no se guardó se dice en la ventana.
        return abrir();
    }
    bloqueo::destapar();
    let _ = slint::quit_event_loop();
}

/// Un aviso de Windows, para cuando la ventana no se ve. Al tocarlo se abre.
pub fn avisar(titulo: &str, texto: &str) {
    #[cfg(test)]
    pruebas::AVISOS.with_borrow_mut(|avisos| avisos.push(titulo.to_owned()));
    con(|r| {
        if let Some(bandeja) = &r.bandeja {
            bandeja.avisar(titulo, texto);
        }
    });
}

/// Quita el ícono: si quedara al terminar, seguiría ahí hasta pasarle el ratón.
pub fn terminar() {
    let residente = ACTUAL.take();
    drop(residente);
}

/// Arranca con Windows, escondida. La primera vez crea la entrada; después solo
/// corrige la ruta si el programa cambió de lugar.
pub fn iniciar_con_windows(ctx: &Contexto) {
    if let Ok(programa) = std::env::current_exe() {
        registrar(ctx, &programa, |programa, nueva| {
            Inicio::default().poner(programa, nueva).is_ok()
        });
    }
}

fn registrar(ctx: &Contexto, programa: &Path, poner: impl FnOnce(&Path, bool) -> bool) {
    let nueva = ctx.leer(|almacen, _| Ok(!almacen.ya_paso(UnaVez::Inicio)?));
    if let Some(nueva) = nueva
        && poner(programa, nueva)
        && nueva
    {
        ctx.cambiar(|almacen, ahora| almacen.primera_vez(UnaVez::Inicio, ahora));
    }
}

#[cfg(test)]
#[path = "residente_pruebas.rs"]
pub mod pruebas;
