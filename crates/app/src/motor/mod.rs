//! Con qué se dibuja. La tarjeta gráfica mueve ventanas y vidrio a la velocidad
//! de la pantalla; el procesador, no. Si la tarjeta no sirve o deja de
//! responder, Moon sigue con el procesador: todo funciona igual, menos fluido.
//!
//! Slint no puede cambiar de motor una vez abierto, así que para eso Moon guarda,
//! se cierra y se abre sola otra vez.
//!
//! Junto a la base de datos:
//! - `sin-tarjeta.txt`: si existe, siempre con el procesador.
//! - `motor.txt`: qué motor quedó en los últimos arranques y a qué ritmo dibujó.

mod medida;
mod tarjeta;

use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    process::Command,
};

use sistema::inicio::ESCONDIDA;

pub use medida::{anotar, medir};

use crate::rutas;

const TARJETA: &str = "skia-opengl";
const PROCESADOR: &str = "skia-software";

/// Con esto arranca la que reemplaza a una que se quedó sin tarjeta.
const SIN_TARJETA: &str = "--sin-tarjeta";
const FORZAR: &str = "sin-tarjeta.txt";
/// Existe desde que se elige la tarjeta hasta que dibuja su primer cuadro.
const PROBANDO: &str = "motor-probando";

#[derive(Clone, Debug, PartialEq)]
struct Elegido {
    con_tarjeta: bool,
    /// La tarjeta, o por qué no.
    detalle: String,
}

thread_local! {
    static ELEGIDO: RefCell<Option<Elegido>> = const { RefCell::new(None) };
    static FALLO: Cell<bool> = const { Cell::new(false) };
}

fn archivo(nombre: &str) -> Option<PathBuf> {
    Some(rutas::base_de_datos().ok()?.with_file_name(nombre))
}

/// El nombre que le da Slint. Va antes de crear cualquier ventana.
pub fn elegir() -> String {
    // Al desarrollar, para comparar uno con otro.
    #[cfg(debug_assertions)]
    if let Ok(motor) = std::env::var("MOON_MOTOR") {
        let con_tarjeta = motor == TARJETA;
        let detalle = "pedido con MOON_MOTOR".into();
        ELEGIDO.set(Some(Elegido {
            con_tarjeta,
            detalle,
        }));
        return motor;
    }
    let hay = |nombre| archivo(nombre).is_some_and(|ruta| ruta.exists());
    let elegido = decidir(
        hay(FORZAR),
        std::env::args().any(|argumento| argumento == SIN_TARJETA),
        hay(PROBANDO),
        tarjeta::que_sirva,
    );
    if let Some(ruta) = archivo(PROBANDO) {
        // Al procesador le toca una sola vez: la próxima se vuelve a intentar.
        let _ = if elegido.con_tarjeta {
            fs::write(ruta, "")
        } else {
            fs::remove_file(ruta)
        };
    }
    let motor = if elegido.con_tarjeta {
        TARJETA
    } else {
        PROCESADOR
    };
    ELEGIDO.set(Some(elegido));
    motor.into()
}

fn decidir(
    forzado: bool,
    fallo: bool,
    no_llego: bool,
    tarjeta: impl FnOnce() -> Option<String>,
) -> Elegido {
    let no = |por_que: &str| Elegido {
        con_tarjeta: false,
        detalle: por_que.into(),
    };
    if forzado {
        no("por sin-tarjeta.txt")
    } else if fallo {
        no("la tarjeta dejó de responder")
    } else if no_llego {
        no("la vez anterior la tarjeta no llegó a dibujar")
    } else if let Some(detalle) = tarjeta() {
        Elegido {
            con_tarjeta: true,
            detalle,
        }
    } else {
        no("no hay una tarjeta que sirva")
    }
}

/// Ya se dibujó: la tarjeta sirve.
fn dibujo() {
    if let Some(ruta) = archivo(PROBANDO) {
        let _ = fs::remove_file(ruta);
    }
}

pub fn con_tarjeta() -> bool {
    ELEGIDO.with_borrow(|elegido| elegido.as_ref().is_some_and(|e| e.con_tarjeta))
}

/// La tarjeta dejó de responder: se sale del ciclo y `main` abre otra.
pub fn fallar() {
    FALLO.set(true);
    let _ = slint::quit_event_loop();
}

pub fn fallo() -> bool {
    FALLO.get()
}

/// Abre otra Moon con el procesador, si esta falló con la tarjeta. Va cuando ya
/// se guardó todo y se soltó la base. Devuelve si la abrió.
pub fn reemplazar(a_la_vista: bool) -> bool {
    if !con_tarjeta() {
        return false;
    }
    let Ok(programa) = std::env::current_exe() else {
        return false;
    };
    let mut otra = Command::new(programa);
    otra.arg(SIN_TARJETA);
    if !a_la_vista {
        otra.arg(ESCONDIDA);
    }
    otra.spawn().is_ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn si() -> Option<String> {
        Some("Intel".into())
    }

    #[test]
    fn usa_la_tarjeta_solo_si_sirve() {
        assert!(decidir(false, false, false, si).con_tarjeta);
        assert!(!decidir(false, false, false, || None).con_tarjeta);
    }

    #[test]
    fn el_archivo_la_falla_y_un_arranque_a_medias_mandan_al_procesador() {
        for (forzado, fallo, no_llego) in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            let elegido = decidir(forzado, fallo, no_llego, || panic!("no debía preguntar"));
            assert!(!elegido.con_tarjeta);
            assert!(!elegido.detalle.is_empty());
        }
    }
}
