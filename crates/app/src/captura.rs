//! Solo al desarrollar: guarda una imagen de la ventana y cierra la app, para
//! compararla con las capturas del diseño. La ventana no se ve, no toma el foco
//! ni sale en la barra de tareas.
//!
//! - `MOON_CAPTURA`: el PNG que se va a escribir. Vacía, la app sigue escondida
//!   después de los toques, para probar el bloqueo.
//! - `MOON_TAMANO`: `1280x844` si no se dice.
//! - `MOON_TOCAR`: dónde tocar antes, como `110,119;600,300`. Una sola
//!   coordenada con `!` al final, como `110,119!`, deja el ratón ahí sin tocar.

use std::{error::Error, fs::File, io::BufWriter, time::Duration};

use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Rgba8Pixel, SharedPixelBuffer, Timer,
    platform::{PointerEventButton, WindowEvent},
    winit_030::winit::{dpi::PhysicalPosition, platform::windows::WindowAttributesExtWindows},
};

use crate::cuadros;

/// Entre un toque y otro caben la animación más larga y un poco más.
const CUADRO: Duration = Duration::from_millis(50);
const CUADROS: u32 = 10;

/// Más allá de cualquier monitor.
const LEJOS: PhysicalPosition<i32> = PhysicalPosition::new(-32000, -32000);

pub fn pedida() -> bool {
    std::env::var_os("MOON_CAPTURA").is_some() || cuadros::pedidos()
}

/// Reemplaza a `bloqueo::preparar`. Va antes de crear cualquier ventana.
pub fn esconder() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .renderer_name(crate::motor::elegir())
        .with_winit_window_attributes_hook(|atributos| {
            atributos
                .with_active(false)
                .with_skip_taskbar(true)
                .with_position(LEJOS)
        })
        .select()
}

pub fn preparar<V: ComponentHandle + 'static>(ventana: &V) {
    let par = |texto: &str, entre: char| -> Option<(f32, f32)> {
        let (uno, otro) = texto.split_once(entre)?;
        Some((uno.trim().parse().ok()?, otro.trim().parse().ok()?))
    };
    let tamano = std::env::var("MOON_TAMANO").unwrap_or_default();
    let (ancho, alto) = par(&tamano, 'x').unwrap_or((1280.0, 844.0));
    let toques = std::env::var("MOON_TOCAR").unwrap_or_default();
    let mut toques: Vec<(f32, f32, bool)> = toques
        .split(';')
        .filter_map(|toque| {
            let (x, y) = par(toque.trim_end_matches('!'), ',')?;
            Some((x, y, !toque.ends_with('!')))
        })
        .collect();
    toques.reverse();
    if cuadros::pedidos() {
        ventana.window().set_size(LogicalSize::new(ancho, alto));
        return cuadros::preparar(ventana, toques);
    }
    let Ok(ruta) = std::env::var("MOON_CAPTURA") else {
        return;
    };
    if ruta.is_empty() && toques.is_empty() {
        return;
    }

    ventana.window().set_size(LogicalSize::new(ancho, alto));
    seguir(ventana.as_weak(), toques, ruta, CUADROS);
}

/// Un toque a la vez, con `faltan` cuadros antes; al acabarlos, la foto.
fn seguir<V: ComponentHandle + 'static>(
    ventana: slint::Weak<V>,
    mut toques: Vec<(f32, f32, bool)>,
    ruta: String,
    faltan: u32,
) {
    Timer::single_shot(CUADRO, move || {
        let Some(abierta) = ventana.upgrade() else {
            return;
        };
        if faltan > 0 {
            if faltan == CUADROS {
                let activa = WindowEvent::WindowActiveChanged(true);
                abierta.window().dispatch_event(activa);
            }
            // Windows no pide dibujar lo que no se ve, y sin dibujar no avanzan
            // las animaciones.
            let _ = abierta.window().take_snapshot();
            return seguir(ventana, toques, ruta, faltan - 1);
        }
        if let Some((x, y, apretar)) = toques.pop() {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            let w = abierta.window();
            w.dispatch_event(WindowEvent::PointerMoved { position });
            if apretar {
                w.dispatch_event(WindowEvent::PointerPressed { position, button });
                w.dispatch_event(WindowEvent::PointerReleased { position, button });
            }
            return seguir(ventana, toques, ruta, CUADROS);
        }
        if ruta.is_empty() {
            return;
        }
        if let Err(error) = guardar(&abierta, &ruta) {
            eprintln!("No se pudo guardar la captura: {error}");
        }
        let _ = slint::quit_event_loop();
    });
}

fn guardar(ventana: &impl ComponentHandle, ruta: &str) -> Result<(), Box<dyn Error>> {
    escribir(&ventana.window().take_snapshot()?, ruta)
}

pub fn escribir(imagen: &SharedPixelBuffer<Rgba8Pixel>, ruta: &str) -> Result<(), Box<dyn Error>> {
    let archivo = BufWriter::new(File::create(ruta)?);
    let mut png = png::Encoder::new(archivo, imagen.width(), imagen.height());
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(imagen.as_bytes())?;
    Ok(())
}
