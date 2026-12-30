#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bloqueo;
#[cfg(debug_assertions)]
mod captura;
mod contexto;
mod formato;
mod lateral;
mod marco;
mod modelos;
mod movimiento;
mod pantallas;
mod papeles;
#[cfg(test)]
mod pruebas;
mod reloj;
mod rutas;

use std::{error::Error, time::Duration};

use nucleo::Almacen;
use slint::{CloseRequestResponse, ComponentHandle, Timer, TimerMode};

use contexto::Contexto;

slint::include_modules!();

/// Cada cuánto se relee todo, para notar el cambio de día.
const PULSO: Duration = Duration::from_secs(30);

fn main() -> Result<(), slint::PlatformError> {
    if en_captura() {
        #[cfg(debug_assertions)]
        captura::esconder()?;
    } else {
        bloqueo::preparar()?;
    }
    let almacen = match abrir_datos() {
        Ok(almacen) => almacen,
        // Nadie vería la ventana para cerrarla.
        Err(error) if en_captura() => return Err(error.to_string().into()),
        Err(error) => {
            let ventana = VentanaFallo::new()?;
            ventana.set_mensaje(error.to_string().into());
            return ventana.run();
        }
    };

    let ventana = VentanaPrincipal::new()?;
    let ctx = Contexto::nuevo(almacen, &ventana);
    lateral::conectar(&ctx, &ventana);
    pantallas::conectar(&ctx, &ventana);
    let c = ctx.clone();
    ventana.window().on_close_requested(move || {
        if c.puede_cerrar() {
            CloseRequestResponse::HideWindow
        } else {
            CloseRequestResponse::KeepWindowShown
        }
    });
    // En una captura no: podría tapar el navegador de la persona. También
    // atiende el cierre, para ocultar su ventana.
    if !en_captura() || navegador_de_prueba() {
        bloqueo::conectar(&ctx, &ventana);
    }
    ctx.refrescar();

    #[cfg(debug_assertions)]
    let _tapa = match bloqueo::para_captura(&ctx)? {
        Some(tapa) => {
            tapa.show()?;
            captura::preparar(&tapa);
            Some(tapa)
        }
        None => {
            captura::preparar(&ventana);
            None
        }
    };

    let pulso = Timer::default();
    pulso.start(TimerMode::Repeated, PULSO, move || ctx.refrescar());
    marco::mostrar(&ventana)?;
    slint::run_event_loop()?;
    ventana.invoke_cerrando();
    Ok(())
}

/// La app está guardando una imagen de sí misma, sin mostrarse.
fn en_captura() -> bool {
    #[cfg(debug_assertions)]
    return captura::pedida();
    #[cfg(not(debug_assertions))]
    false
}

/// Al desarrollar, el bloqueo mira solo un navegador abierto para probarlo.
fn navegador_de_prueba() -> bool {
    cfg!(debug_assertions) && std::env::var_os("MOON_NAVEGADOR_PID").is_some()
}

fn abrir_datos() -> Result<Almacen, Box<dyn Error>> {
    Ok(Almacen::abrir(&rutas::base_de_datos()?)?)
}
