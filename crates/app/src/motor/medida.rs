//! A qué ritmo dibuja la ventana de verdad, y si la tarjeta sigue ahí.

use std::{
    cell::RefCell,
    fs,
    time::{Duration, Instant},
};

use chrono::Local;
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GetForegroundWindow, PBT_APMRESUMEAUTOMATIC, WM_DISPLAYCHANGE, WM_KEYDOWN,
            WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_PAINT, WM_POWERBROADCAST,
        },
    },
};

use crate::{DatosFicha, DatosPomodoro, Navegacion, VentanaPrincipal, bloqueo};

use super::{ELEGIDO, archivo, con_tarjeta, dibujo, tarjeta};

const REGISTRO: &str = "motor.txt";
/// Cuántos arranques se conservan.
const RENGLONES: usize = 10;
/// Con más que esto entre dos cuadros, nada se estaba moviendo.
const QUIETA: Duration = Duration::from_millis(100);
/// Décimas de milisegundo: hasta `QUIETA`.
const CAJAS: usize = 1000;
/// Cuántos de los cuadros más largos se explican.
const PEORES: usize = 5;
const ID: usize = 0x6D65_6469;

/// Un cuadro largo: cuánto tardó en llegar, cuánto de eso fue dibujar, y qué pasaba.
#[derive(Clone)]
struct Largo {
    paso: Duration,
    dibujar: Duration,
    donde: String,
}

struct Medida {
    ventana: slint::Weak<VentanaPrincipal>,
    empezo: Instant,
    fecha: String,
    primero: Option<Duration>,
    ultimo: Option<Instant>,
    /// Cuántas veces tardó cada décima entre un cuadro y el siguiente.
    entre: Vec<u32>,
    /// Al presentar el último, algo seguía animándose con la ventana al frente. Si
    /// no, el siguiente llega cuando algo pase: esa espera no dice nada.
    sigue: bool,
    /// Lo último que hizo la persona, y cuándo.
    hizo: Option<(&'static str, Instant)>,
    peores: Vec<Largo>,
    /// Volvió de suspender o cambió la pantalla: hay que ver si responde.
    revisar: bool,
    /// Lo último que se escribió.
    escrito: String,
}

thread_local! {
    static MEDIDA: RefCell<Option<Medida>> = const { RefCell::new(None) };
}

/// Mide la ventana principal. `empezo` es cuando arrancó Moon.
pub fn medir(ventana: &VentanaPrincipal, empezo: Instant) {
    let ventana = ventana.clone_strong();
    // Windows entrega la ventana un momento después.
    let _ = slint::spawn_local(async move {
        if ventana.window().winit_window().await.is_ok()
            && let Some(suya) = bloqueo::numero(ventana.window())
        {
            let fecha = Local::now().format("%Y-%m-%d %H:%M").to_string();
            instalar(HWND(suya.0 as _), ventana.as_weak(), empezo, fecha);
            #[cfg(debug_assertions)]
            perder(&ventana);
        }
    });
}

/// Al desarrollar, `MOON_PERDER` dice a los cuántos ms la tarjeta deja de servir.
#[cfg(debug_assertions)]
fn perder(ventana: &VentanaPrincipal) {
    let cuando = std::env::var("MOON_PERDER")
        .ok()
        .and_then(|ms| ms.parse().ok());
    let Some(cuando) = cuando.filter(|_| con_tarjeta()) else {
        return;
    };
    let ventana = ventana.as_weak();
    slint::Timer::single_shot(Duration::from_millis(cuando), move || {
        tarjeta::quitar();
        if let Some(ventana) = ventana.upgrade() {
            ventana.window().request_redraw();
        }
    });
}

fn instalar(ventana: HWND, suya: slint::Weak<VentanaPrincipal>, empezo: Instant, fecha: String) {
    MEDIDA.set(Some(Medida {
        ventana: suya,
        empezo,
        fecha,
        primero: None,
        ultimo: None,
        entre: vec![0; CAJAS],
        sigue: false,
        hizo: None,
        peores: Vec::new(),
        revisar: false,
        escrito: String::new(),
    }));
    let _ = unsafe { SetWindowSubclass(ventana, Some(atender), ID, 0) };
}

/// Slint dibuja y presenta mientras atiende `WM_PAINT`.
unsafe extern "system" fn atender(
    ventana: HWND,
    mensaje: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let vuelve = mensaje == WM_POWERBROADCAST && w.0 as u32 == PBT_APMRESUMEAUTOMATIC;
    if mensaje == WM_DISPLAYCHANGE || vuelve {
        con(|medida| medida.revisar = true);
    }
    let hizo = match mensaje {
        WM_LBUTTONDOWN => Some("apretar"),
        WM_LBUTTONUP => Some("tocar"),
        WM_KEYDOWN => Some("teclear"),
        WM_MOUSEWHEEL => Some("rodar"),
        _ => None,
    };
    let antes = Instant::now();
    if let Some(hizo) = hizo {
        con(|medida| medida.hizo = Some((hizo, antes)));
    }
    let resultado = unsafe { DefSubclassProc(ventana, mensaje, w, l) };
    if mensaje == WM_PAINT {
        let al_frente = unsafe { GetForegroundWindow() } == ventana;
        // Al desarrollar se mide sin mostrarla.
        #[cfg(debug_assertions)]
        let al_frente = al_frente || crate::captura::pedida();
        let mut primero = false;
        let mut revisar = false;
        con(|medida| {
            let ahora = Instant::now();
            medida.explicar(ahora, ahora - antes);
            primero = medida.cuadro(ahora);
            medida.sigue = al_frente && medida.se_anima();
            revisar = std::mem::take(&mut medida.revisar);
        });
        if primero {
            dibujo();
            anotar();
        }
        if revisar && con_tarjeta() && !tarjeta::responde() {
            super::fallar();
        }
    }
    resultado
}

fn con(hacer: impl FnOnce(&mut Medida)) {
    MEDIDA.with(|medida| {
        if let Ok(mut medida) = medida.try_borrow_mut()
            && let Some(medida) = medida.as_mut()
        {
            hacer(medida);
        }
    });
}

impl Medida {
    fn se_anima(&self) -> bool {
        let ventana = self.ventana.upgrade();
        ventana.is_some_and(|v| v.window().has_active_animations())
    }

    /// Si este es de los más largos, guarda dónde fue y qué se acababa de hacer.
    fn explicar(&mut self, ahora: Instant, dibujar: Duration) {
        let Some(paso) = self.ultimo.map(|antes| ahora - antes) else {
            return;
        };
        let lleno = self.peores.len() == PEORES;
        if !self.sigue || paso >= QUIETA || lleno && self.peores[PEORES - 1].paso >= paso {
            return;
        }
        let Some(ventana) = self.ventana.upgrade() else {
            return;
        };
        let mut donde = format!("{:?}", ventana.global::<Navegacion>().get_seccion());
        if ventana.global::<DatosPomodoro>().get_abierto() {
            donde += " con el pomodoro";
        }
        if ventana.global::<DatosFicha>().get_presente() {
            donde += " con la ficha";
        }
        if let Some((hizo, cuando)) = self.hizo {
            donde += &format!(", {} ms después de {hizo}", (ahora - cuando).as_millis());
        }
        self.peores.push(Largo {
            paso,
            dibujar,
            donde,
        });
        self.peores.sort_by_key(|a| std::cmp::Reverse(a.paso));
        self.peores.truncate(PEORES);
    }

    /// Un cuadro recién presentado. Devuelve si es el primero.
    fn cuadro(&mut self, ahora: Instant) -> bool {
        if let Some(antes) = self.ultimo.replace(ahora) {
            let paso = ahora - antes;
            if paso < QUIETA && self.sigue {
                let caja = (paso.as_micros() / 100) as usize;
                self.entre[caja.min(CAJAS - 1)] += 1;
            }
        }
        if self.primero.is_some() {
            return false;
        }
        self.primero = Some(ahora - self.empezo);
        true
    }

    /// Los milisegundos que no pasa esta parte de los cuadros.
    fn parte(&self, cuanto: f64) -> f64 {
        let total: u32 = self.entre.iter().sum();
        let meta = (f64::from(total) * cuanto).ceil().max(1.0) as u32;
        let mut van = 0;
        let caja = self.entre.iter().position(|cuantos| {
            van += cuantos;
            van >= meta
        });
        caja.unwrap_or(0) as f64 / 10.0
    }

    fn renglon(&self, motor: &str) -> String {
        let primero = self.primero.unwrap_or_default().as_millis();
        let mut texto = format!("{} | {motor} | primer cuadro {primero} ms", self.fecha);
        let total: u32 = self.entre.iter().sum();
        if total > 0 {
            texto += &format!(
                " | {total} cuadros en movimiento; entre uno y otro, la mitad en {:.1} ms o menos, 95 % en {:.1}, el peor {:.1}",
                self.parte(0.5),
                self.parte(0.95),
                self.parte(1.0),
            );
        }
        if !self.peores.is_empty() {
            let ms = |cuanto: Duration| cuanto.as_secs_f64() * 1000.0;
            let uno = |l: &Largo| {
                format!(
                    "{:.0} ms ({:.0} dibujando) en {}",
                    ms(l.paso),
                    ms(l.dibujar),
                    l.donde
                )
            };
            let peores: Vec<_> = self.peores.iter().map(uno).collect();
            texto += &format!(" | los más largos: {}", peores.join("; "));
        }
        texto
    }
}

/// Deja en `motor.txt` lo medido hasta ahora. No escribe si nada cambió.
pub fn anotar() {
    let motor = ELEGIDO.with_borrow(|elegido| {
        elegido.as_ref().map(|e| {
            let cual = if e.con_tarjeta {
                "tarjeta"
            } else {
                "procesador"
            };
            format!("{cual}: {}", e.detalle)
        })
    });
    let (Some(motor), Some(ruta)) = (motor, archivo(REGISTRO)) else {
        return;
    };
    con(|medida| {
        let renglon = medida.renglon(&motor);
        if medida.primero.is_none() || renglon == medida.escrito {
            return;
        }
        let antes = fs::read_to_string(&ruta).unwrap_or_default();
        if fs::write(ruta, juntar(&antes, &medida.escrito, &renglon)).is_ok() {
            medida.escrito = renglon;
        }
    });
}

/// Cambia el renglón de este arranque, o lo agrega, y olvida los más viejos.
fn juntar(antes: &str, viejo: &str, nuevo: &str) -> String {
    let mut renglones: Vec<_> = antes
        .lines()
        .filter(|renglon| viejo.is_empty() || *renglon != viejo)
        .collect();
    renglones.push(nuevo);
    let sobran = renglones.len().saturating_sub(RENGLONES);
    renglones[sobran..].join("\n") + "\n"
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn medida(empezo: Instant) -> Medida {
        Medida {
            ventana: slint::Weak::default(),
            empezo,
            fecha: "2026-12-30 21:00".into(),
            primero: None,
            ultimo: None,
            entre: vec![0; CAJAS],
            sigue: true,
            hizo: None,
            peores: Vec::new(),
            revisar: false,
            escrito: String::new(),
        }
    }

    #[test]
    fn cuenta_el_ritmo_y_no_los_ratos_quieta() {
        let empezo = Instant::now();
        let mut medida = medida(empezo);
        let mut ahora = empezo + Duration::from_millis(300);
        assert!(medida.cuadro(ahora));
        for _ in 0..19 {
            ahora += Duration::from_millis(7);
            assert!(!medida.cuadro(ahora));
        }
        ahora += Duration::from_secs(5);
        medida.cuadro(ahora);
        ahora += Duration::from_millis(40);
        medida.cuadro(ahora);
        assert_eq!(
            medida.renglon("tarjeta: Intel"),
            "2026-12-30 21:00 | tarjeta: Intel | primer cuadro 300 ms | 20 cuadros en movimiento; \
             entre uno y otro, la mitad en 7.0 ms o menos, 95 % en 7.0, el peor 40.0"
        );
    }

    #[test]
    fn no_cuenta_lo_que_se_espera_sin_nada_moviendose() {
        let empezo = Instant::now();
        let mut medida = medida(empezo);
        medida.sigue = false;
        medida.cuadro(empezo);
        // La luna del pomodoro cambia cada tanto, a propósito.
        medida.cuadro(empezo + Duration::from_millis(44));
        assert_eq!(medida.entre.iter().sum::<u32>(), 0);
        medida.sigue = true;
        medida.cuadro(empezo + Duration::from_millis(51));
        assert_eq!(medida.parte(1.0), 7.0);
    }

    #[test]
    fn el_registro_cambia_su_renglon_y_guarda_solo_los_ultimos() {
        assert_eq!(juntar("", "", "a"), "a\n");
        assert_eq!(juntar("x\na\n", "a", "a2"), "x\na2\n");
        let muchos: String = (0..30).map(|i| format!("{i}\n")).collect();
        let quedan = juntar(&muchos, "", "nuevo");
        assert_eq!(quedan.lines().count(), RENGLONES);
        assert!(quedan.ends_with("29\nnuevo\n"));
    }
}
