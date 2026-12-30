//! El editor solo, para probarlo a mano.
//!
//! `cargo run -p editor --example prueba -- [nota.md]`
//!
//! Lee la nota y nunca la guarda. Los enlaces no se abren: se muestran abajo.
//!
//! `--captura imagen.png [línea] [ancho]` guarda cómo se ve y se cierra, sin mostrarse. `línea`
//! es la del cursor (`-` para ninguna) o una selección, como `3,0,8,12`. Con ancho
//! 1280 o 640 la hoja queda donde está en las capturas del diseño.
//! `SLINT_SCALE_FACTOR=1` da el mismo tamaño que ellas.

use std::num::NonZeroIsize;

use slint::{
    ComponentHandle,
    winit_030::winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle},
};

mod comun;

slint::slint! {
    #[edition = "1.19"]
    export { VentanaPrueba, AccionEditor, ClicEditor, Editores, FiguraEditor, HojaEditor, LetrasEditor, MarcaEditor, RectanguloEditor, TemaEditor, TonoEditor } from "ui/prueba.slint";
}

editor::puente!(VentanaPrueba);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut argumentos: Vec<String> = std::env::args().skip(1).collect();
    let captura = argumentos
        .iter()
        .position(|a| a == "--captura")
        .map(|i| argumentos.split_off(i));
    let texto = match argumentos.first() {
        Some(ruta) => std::fs::read_to_string(ruta)?,
        None => include_str!("../tests/textos/event-loop.md").to_owned(),
    };
    if captura.is_some() {
        esconder()?;
    }
    let ventana = VentanaPrueba::new()?;
    comun::registrar_fuentes()?;
    let hojas = conectar_editor(&ventana, 1);
    hojas.abrir(0, &texto);

    let decir = {
        let ventana = ventana.as_weak();
        move |aviso: String| {
            if let Some(ventana) = ventana.upgrade() {
                ventana.set_aviso(aviso.into());
            }
        }
    };
    let (h, d) = (hojas.clone(), decir.clone());
    hojas.al_cambiar(move |cual| {
        println!("{:?}", h.texto(cual));
        let casillas = h.casillas(cual);
        let hechas = casillas.iter().filter(|c| c.hecha).count();
        d(format!("Casillas: {hechas} de {}", casillas.len()));
    });
    let d = decir.clone();
    hojas.al_abrir_enlace(move |enlace| d(format!("Enlace: {enlace}")));
    hojas.al_copiar_codigo(move || decir("Código copiado".into()));

    match captura {
        Some(opciones) => capturar(&ventana, &hojas, &opciones)?,
        None => {
            ventana.invoke_enfocar();
            ventana.run()?;
        }
    }
    Ok(())
}

/// La ventana nunca llega a la pantalla: cuelga de `HWND_MESSAGE`.
fn esconder() -> Result<(), slint::PlatformError> {
    let padre = NonZeroIsize::new(-3).expect("no es cero");
    let padre = RawWindowHandle::Win32(Win32WindowHandle::new(padre));
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(move |atributos| {
            // SAFETY: Windows acepta HWND_MESSAGE como padre y existe siempre.
            unsafe { atributos.with_active(false).with_parent_window(Some(padre)) }
        })
        .select()
}

fn capturar(
    ventana: &VentanaPrueba,
    hojas: &editor::Hojas,
    opciones: &[String],
) -> Result<(), Box<dyn std::error::Error>> {
    let ruta = opciones.get(1).ok_or("falta la ruta de la imagen")?.clone();
    ventana.set_en_captura(true);
    if let Some(donde) = opciones.get(2).filter(|d| *d != "-") {
        ventana.invoke_enfocar();
        let n = donde
            .split(',')
            .map(str::parse)
            .collect::<Result<Vec<usize>, _>>()?;
        match n[..] {
            [linea] => hojas.ir_a(0, linea),
            [a, b, c, d] => hojas.seleccionar(0, (a, b), (c, d)),
            _ => return Err("la línea es un número o cuatro".into()),
        }
    }
    if let Some(ancho) = opciones.get(3) {
        let (x, hoja, ancho) = match ancho.as_str() {
            "640" => (111.0, 482.0, 640.0),
            _ => (561.0, 640.0, 1280.0),
        };
        ventana.set_hoja_x(x);
        ventana.set_hoja_y(202.0);
        ventana.set_ancho(hoja);
        ventana
            .window()
            .set_size(slint::LogicalSize::new(ancho, 844.0));
    }
    let (v, reloj) = (ventana.as_weak(), slint::Timer::default());
    reloj.start(
        slint::TimerMode::SingleShot,
        std::time::Duration::from_millis(400),
        move || {
            if let Some(v) = v.upgrade() {
                match v.window().take_snapshot() {
                    Ok(imagen) => guardar(&ruta, &imagen).expect("no se pudo guardar"),
                    Err(error) => eprintln!("sin captura: {error}"),
                }
            }
            slint::quit_event_loop().expect("sin ciclo de eventos");
        },
    );
    ventana.run()?;
    Ok(())
}

fn guardar(
    ruta: &str,
    imagen: &slint::SharedPixelBuffer<slint::Rgba8Pixel>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut png = png::Encoder::new(
        std::fs::File::create(ruta)?,
        imagen.width(),
        imagen.height(),
    );
    png.set_color(png::ColorType::Rgba);
    png.write_header()?.write_image_data(imagen.as_bytes())?;
    Ok(())
}
