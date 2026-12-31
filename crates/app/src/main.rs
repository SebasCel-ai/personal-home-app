#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bloqueo;
#[cfg(debug_assertions)]
mod captura;
mod contexto;
#[cfg(debug_assertions)]
mod cuadros;
mod formato;
mod lateral;
mod marco;
mod modelos;
mod motor;
mod movimiento;
mod pantallas;
mod papeles;
#[cfg(test)]
mod pruebas;
mod reloj;
mod residente;
mod rutas;
mod trama;

use std::{
    error::Error,
    time::{Duration, Instant},
};

use nucleo::Almacen;
use sistema::{inicio::ESCONDIDA, unica::Unica};
use slint::{ComponentHandle, Timer, TimerMode};

use contexto::Contexto;
use residente::AlCerrar;

slint::include_modules!();

/// Cada cuánto se relee todo, para notar el cambio de día.
const PULSO: Duration = Duration::from_secs(30);

fn main() -> Result<(), slint::PlatformError> {
    let mut a_la_vista = true;
    let termino = correr(&mut a_la_vista);
    // Aquí ya se soltó la base y el turno de ser la única.
    if (termino.is_err() || motor::fallo()) && motor::reemplazar(a_la_vista) {
        return Ok(());
    }
    termino
}

fn correr(a_la_vista: &mut bool) -> Result<(), slint::PlatformError> {
    let empezo = Instant::now();
    let escondida = std::env::args().any(|argumento| argumento == ESCONDIDA);
    *a_la_vista = !escondida;
    let al_cerrar = match (en_captura(), navegador_de_prueba()) {
        (false, _) => AlCerrar::Esconder,
        (true, true) => AlCerrar::EsconderEnPrueba,
        (true, false) => AlCerrar::Salir,
    };
    let mut unica = None;
    if al_cerrar != AlCerrar::Salir
        && let Ok(base) = rutas::base_de_datos()
        && let Ok(tomada) = Unica::tomar(&base, !escondida)
    {
        if tomada.is_none() {
            // Ya hay una Moon con estos datos, y ya se mostró.
            return Ok(());
        }
        unica = tomada;
    }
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
    residente::conectar(&ctx, &ventana, al_cerrar);
    // En una captura no: podría tapar el navegador de la persona.
    if !en_captura() || navegador_de_prueba() {
        bloqueo::conectar(&ctx, &ventana);
    }
    ctx.refrescar();
    if se_instala() {
        residente::iniciar_con_windows(&ctx);
    }
    if let Some(unica) = &mut unica {
        let _ = unica.atender(|| slint::invoke_from_event_loop(residente::abrir).is_ok());
    }
    if escondida {
        // Lo que terminó con el equipo apagado no se avisa ahora.
        ctx.cambiar(Almacen::avanzar_pomodoro);
        ctx.poner_a_la_vista(false);
    }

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
    let c = ctx.clone();
    pulso.start(TimerMode::Repeated, PULSO, move || {
        c.refrescar();
        motor::anotar();
    });
    marco::mostrar(&ventana, !escondida)?;
    motor::medir(&ventana, empezo);
    // Sigue aunque no haya ninguna ventana a la vista. Si falla el dibujo, igual
    // hay que guardar.
    let termino = slint::run_event_loop_until_quit();
    *a_la_vista = ventana.window().is_visible();
    motor::anotar();
    ventana.invoke_cerrando();
    residente::terminar();
    ctx.cerrar();
    termino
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

/// Es la Moon de la persona, no una compilada para desarrollar ni una de prueba.
fn se_instala() -> bool {
    let hay = |nombre| std::env::var_os(nombre).is_some();
    // Cargo pone la segunda en lo que corre.
    !cfg!(debug_assertions) && !hay("MOON_DB") && !hay("CARGO_MANIFEST_DIR")
}

fn abrir_datos() -> Result<Almacen, Box<dyn Error>> {
    Ok(Almacen::abrir(&rutas::base_de_datos()?)?)
}
