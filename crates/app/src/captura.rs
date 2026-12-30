//! Solo al desarrollar: guarda una imagen de la ventana y cierra la app, para
//! compararla con las capturas del diseño aunque la pantalla esté apagada.
//!
//! - `MOON_CAPTURA`: el PNG que se va a escribir.
//! - `MOON_TAMANO`: `1280x844` si no se dice.
//! - `MOON_TOCAR`: dónde tocar antes, como `110,119;600,300`. Una sola
//!   coordenada con `!` al final, como `110,119!`, deja el ratón ahí sin tocar.

use std::{error::Error, fs::File, io::BufWriter, time::Duration};

use slint::{
    ComponentHandle, LogicalPosition, LogicalSize, Timer,
    platform::{PointerEventButton, WindowEvent},
};

use crate::VentanaPrincipal;

/// Lo que dura la animación más larga, y un poco más.
const ESPERA: Duration = Duration::from_millis(500);

pub fn preparar(ventana: &VentanaPrincipal) {
    let Ok(ruta) = std::env::var("MOON_CAPTURA") else {
        return;
    };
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

    ventana.window().set_size(LogicalSize::new(ancho, alto));
    seguir(ventana.as_weak(), toques, ruta);
}

/// Un toque a la vez; al acabarlos, la foto.
fn seguir(ventana: slint::Weak<VentanaPrincipal>, mut toques: Vec<(f32, f32, bool)>, ruta: String) {
    Timer::single_shot(ESPERA, move || {
        let Some(abierta) = ventana.upgrade() else {
            return;
        };
        if let Some((x, y, apretar)) = toques.pop() {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            let w = abierta.window();
            w.dispatch_event(WindowEvent::PointerMoved { position });
            if apretar {
                w.dispatch_event(WindowEvent::PointerPressed { position, button });
                w.dispatch_event(WindowEvent::PointerReleased { position, button });
            }
            return seguir(ventana, toques, ruta);
        }
        if let Err(error) = guardar(&abierta, &ruta) {
            eprintln!("No se pudo guardar la captura: {error}");
        }
        let _ = slint::quit_event_loop();
    });
}

fn guardar(ventana: &VentanaPrincipal, ruta: &str) -> Result<(), Box<dyn Error>> {
    let imagen = ventana.window().take_snapshot()?;
    let archivo = BufWriter::new(File::create(ruta)?);
    let mut png = png::Encoder::new(archivo, imagen.width(), imagen.height());
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(imagen.as_bytes())?;
    Ok(())
}
