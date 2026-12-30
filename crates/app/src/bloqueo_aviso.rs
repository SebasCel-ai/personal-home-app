//! El aviso de que no se pudo leer la barra de un navegador, encima de él.
//! Moon suele estar escondida: ahí nadie lo vería.

use std::{
    cell::{Cell, OnceCell},
    rc::Rc,
    time::{Duration, Instant},
};

use guardian::{Area, Ventana};
use slint::{ComponentHandle, Timer, TimerMode, winit_030::WinitWindowAccessor};

use super::{LEJOS, SIN_ACTIVAR, mostrar_ya_visible, numero};
use crate::AvisoBloqueo;

const DURA: Duration = Duration::from_secs(6);
/// Una barra que falla a ratos no debe avisar cada vez.
const CADA: Duration = Duration::from_secs(30 * 60);
/// Entre el borde de la ventana y el aviso.
const ARRIBA: f32 = 4.0;

#[derive(Default)]
pub struct Aviso {
    ventana: OnceCell<AvisoBloqueo>,
    /// Existe un momento después de crearla.
    colocable: Cell<Option<Ventana>>,
    sobre: Cell<Option<Ventana>>,
    ultimo: Cell<Option<Instant>>,
    reloj: Timer,
}

impl Aviso {
    /// El navegador que no se pudo leer, o ninguno.
    pub fn actualizar(self: &Rc<Self>, sin_barra: Option<Ventana>) {
        if self.sobre.get().is_some_and(|v| Some(v) != sin_barra) {
            self.ocultar();
        }
        let ahora = Instant::now();
        if let Some(navegador) = sin_barra
            && toca(self.ultimo.get(), ahora)
        {
            self.ultimo.set(Some(ahora));
            self.sobre.set(Some(navegador));
            if self.ventana.get().is_none() && self.crear().is_err() {
                self.sobre.take();
            }
            self.mostrar();
        }
    }

    pub fn ocultar(&self) {
        self.sobre.take();
        self.reloj.stop();
        if let (Some(suya), Some(ventana)) = (self.colocable.get(), self.ventana.get()) {
            suya.ocultar();
            let _ = ventana.hide();
        }
    }

    fn mostrar(self: &Rc<Self>) {
        let (Some(ventana), Some(suya), Some(navegador)) =
            (self.ventana.get(), self.colocable.get(), self.sobre.get())
        else {
            return;
        };
        let medida = (ventana.get_ancho(), ventana.get_alto());
        suya.cubrir(
            navegador,
            lugar(navegador.cliente(), medida, navegador.dpi()),
        );
        mostrar_ya_visible(ventana);
        suya.ser_aviso();
        let aviso = Rc::downgrade(self);
        self.reloj.start(TimerMode::SingleShot, DURA, move || {
            if let Some(aviso) = aviso.upgrade() {
                aviso.ocultar();
            }
        });
    }

    /// Nace lejos y sin activarse, como las tapas.
    fn crear(self: &Rc<Self>) -> Result<(), slint::PlatformError> {
        let ventana = AvisoBloqueo::new()?;
        ventana.window().set_position(LEJOS);
        SIN_ACTIVAR.set(SIN_ACTIVAR.get() + 1);
        if let Err(error) = ventana.show() {
            SIN_ACTIVAR.set(SIN_ACTIVAR.get() - 1);
            return Err(error);
        }
        let (aviso, debil) = (Rc::downgrade(self), ventana.as_weak());
        let _ = self.ventana.set(ventana);
        let _ = slint::spawn_local(async move {
            let Some(ventana) = debil.upgrade() else {
                return SIN_ACTIVAR.set(SIN_ACTIVAR.get() - 1);
            };
            let lista = ventana.window().winit_window().await.is_ok();
            SIN_ACTIVAR.set(SIN_ACTIVAR.get() - 1);
            let suya = numero(ventana.window()).filter(|_| lista);
            if let (Some(aviso), Some(suya)) = (aviso.upgrade(), suya) {
                suya.ser_aviso();
                aviso.colocable.set(Some(suya));
                if aviso.sobre.get().is_some() {
                    aviso.mostrar();
                } else {
                    aviso.ocultar();
                }
            }
        });
        Ok(())
    }
}

fn toca(ultimo: Option<Instant>, ahora: Instant) -> bool {
    ultimo.is_none_or(|ultimo| ahora.saturating_duration_since(ultimo) >= CADA)
}

/// Arriba y al centro: queda sobre las pestañas, no sobre la página.
fn lugar(cliente: Area, (ancho, alto): (f32, f32), dpi: u32) -> Area {
    let escalar = |medida: f32| (medida * dpi as f32 / 96.0).round() as i32;
    let ancho = escalar(ancho).min(cliente.ancho());
    let izquierda = cliente.izquierda + (cliente.ancho() - ancho) / 2;
    let arriba = cliente.arriba + escalar(ARRIBA);
    Area {
        izquierda,
        arriba,
        derecha: izquierda + ancho,
        abajo: arriba + escalar(alto),
    }
}

#[cfg(test)]
mod pruebas {
    use slint::PhysicalSize;

    use super::*;
    use crate::pruebas::Mesa;

    #[test]
    fn avisa_como_mucho_cada_media_hora() {
        let t = Instant::now();
        assert!(toca(None, t));
        assert!(!toca(Some(t), t + Duration::from_secs(29 * 60)));
        assert!(toca(Some(t), t + Duration::from_secs(30 * 60)));
    }

    #[test]
    fn cabe_en_un_renglon() {
        let mesa = Mesa::nueva();
        let ventana = AvisoBloqueo::new().unwrap();
        ventana.show().unwrap();
        let (ancho, alto) = (ventana.get_ancho(), ventana.get_alto());
        assert!((300.0..600.0).contains(&ancho), "{ancho}");
        mesa.abrir(PhysicalSize::new(ancho.ceil() as u32, alto as u32));
        mesa.guardar("aviso-bloqueo");
    }

    #[test]
    fn queda_arriba_al_centro_con_la_escala_de_ese_monitor() {
        let cliente = Area {
            izquierda: -1000,
            arriba: 100,
            derecha: 0,
            abajo: 900,
        };
        let suyo = lugar(cliente, (400.0, 28.0), 120);
        assert_eq!((suyo.izquierda, suyo.derecha), (-750, -250));
        assert_eq!((suyo.arriba, suyo.abajo), (105, 140));
        // En una ventana angosta no se sale de ella.
        let angosta = Area {
            derecha: -700,
            ..cliente
        };
        assert_eq!(lugar(angosta, (400.0, 28.0), 120).ancho(), 300);
    }
}
