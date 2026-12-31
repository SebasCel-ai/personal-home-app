//! Solo al desarrollar: cómo se ve y cuánto tarda cada cuadro de una animación,
//! sin mostrar la ventana. Se usa con `cargo run --profile medir -p moon`, que
//! compila como lo que se entrega.
//!
//! - `MOON_CUADROS`: el archivo donde se anota cuándo empezó cada cuadro y cuánto
//!   tardó, en ms. Las líneas con `#` dicen cuándo se tocó.
//! - `MOON_TIRA`: la carpeta donde se guarda una imagen por cada momento después
//!   del último toque. Los momentos, en ms, van en `MOON_MOMENTOS`.
//!
//! `MOON_TOCAR` y `MOON_TAMANO` valen como en `captura.rs`.

use std::{
    cell::RefCell,
    fmt::Write,
    rc::Rc,
    time::{Duration, Instant},
};

use slint::{
    ComponentHandle, LogicalPosition, Timer,
    platform::{PointerEventButton, WindowEvent},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::WM_PAINT,
    },
};

use crate::{bloqueo, movimiento};

/// Entre un toque y otro caben la animación más larga y un poco más.
const ESPERA: Duration = Duration::from_millis(900);
const ID: usize = 0x4375_6164;

thread_local! {
    static NOTAS: RefCell<String> = const { RefCell::new(String::new()) };
}

fn ruta(cual: &str) -> Option<String> {
    std::env::var(cual).ok()
}

pub fn pedidos() -> bool {
    ruta("MOON_CUADROS").is_some() || ruta("MOON_TIRA").is_some()
}

pub fn preparar<V: ComponentHandle + 'static>(ventana: &V, toques: Vec<(f32, f32, bool)>) {
    let inicio = Instant::now();
    let v = ventana.as_weak();
    Timer::single_shot(Duration::from_millis(400), move || {
        let Some(ventana) = v.upgrade() else { return };
        if ruta("MOON_CUADROS").is_some()
            && let Some(suya) = bloqueo::numero(ventana.window())
        {
            let ventana = HWND(suya.0 as _);
            let desde = Box::into_raw(Box::new(inicio)) as usize;
            // Vive lo que la app.
            let _ = unsafe { SetWindowSubclass(ventana, Some(contar), ID, desde) };
        }
        let activa = WindowEvent::WindowActiveChanged(true);
        ventana.window().dispatch_event(activa);
        movimiento::conservar();
        seguir(v, toques, inicio);
    });
}

fn milis(desde: Instant) -> f64 {
    desde.elapsed().as_secs_f64() * 1000.0
}

fn anotar(texto: std::fmt::Arguments) {
    NOTAS.with_borrow_mut(|notas| {
        let _ = writeln!(notas, "{texto}");
    });
}

/// Slint dibuja y presenta mientras atiende `WM_PAINT`.
unsafe extern "system" fn contar(
    ventana: HWND,
    mensaje: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    desde: usize,
) -> LRESULT {
    let desde = unsafe { *(desde as *const Instant) };
    let antes = milis(desde);
    let resultado = unsafe { DefSubclassProc(ventana, mensaje, w, l) };
    if mensaje == WM_PAINT {
        anotar(format_args!("{antes:.2} {:.2}", milis(desde) - antes));
    }
    resultado
}

fn seguir<V: ComponentHandle + 'static>(
    ventana: slint::Weak<V>,
    mut toques: Vec<(f32, f32, bool)>,
    inicio: Instant,
) {
    let Some(abierta) = ventana.upgrade() else {
        return;
    };
    let ultimo = toques.len() <= 1;
    if let Some((x, y, apretar)) = toques.pop() {
        anotar(format_args!("# {:.2} {x},{y}", milis(inicio)));
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        let w = abierta.window();
        w.dispatch_event(WindowEvent::PointerMoved { position });
        if apretar {
            w.dispatch_event(WindowEvent::PointerPressed { position, button });
            w.dispatch_event(WindowEvent::PointerReleased { position, button });
        }
    }
    if ultimo && let Some(carpeta) = ruta("MOON_TIRA") {
        return fotos(ventana, carpeta);
    }
    Timer::single_shot(ESPERA, move || {
        if !ultimo {
            return seguir(ventana, toques, inicio);
        }
        if let Some(ruta) = ruta("MOON_CUADROS")
            && let Err(error) = NOTAS.with_borrow(|notas| std::fs::write(ruta, notas))
        {
            eprintln!("No se pudieron guardar los tiempos: {error}");
        }
        let _ = slint::quit_event_loop();
    });
}

fn fotos<V: ComponentHandle + 'static>(ventana: slint::Weak<V>, carpeta: String) {
    let momentos = ruta("MOON_MOMENTOS").unwrap_or("0,50,100,200,350,500".into());
    let momentos: Vec<u64> = momentos.split(',').filter_map(|m| m.parse().ok()).collect();
    let faltan = Rc::new(RefCell::new(momentos.len()));
    let vistas = Rc::new(RefCell::new(Vec::new()));
    for momento in momentos {
        let (ventana, faltan, vistas) = (ventana.clone(), faltan.clone(), vistas.clone());
        let carpeta = carpeta.clone();
        Timer::single_shot(Duration::from_millis(momento), move || {
            let Some(ventana) = ventana.upgrade() else {
                return;
            };
            if let Ok(foto) = ventana.window().take_snapshot() {
                vistas.borrow_mut().push((momento, foto));
            }
            *faltan.borrow_mut() -= 1;
            // Escribirlas tarda: se deja para el final.
            if *faltan.borrow() == 0 {
                for (momento, foto) in vistas.borrow().iter() {
                    let ruta = format!("{carpeta}/{momento:04}.png");
                    if let Err(error) = crate::captura::escribir(foto, &ruta) {
                        eprintln!("No se pudo guardar {ruta}: {error}");
                    }
                }
                let _ = slint::quit_event_loop();
            }
        });
    }
}
