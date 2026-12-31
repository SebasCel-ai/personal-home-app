//! Mide el editor con una nota larga, sin mostrar la ventana.
//!
//! `cargo run --release -p editor --example medir -- [líneas] [ancho]`
//!
//! `cuentas` es lo que tarda la tecla en cambiar y acomodar la nota; `dibujo`,
//! lo que tarda la ventana entera. Todo en milisegundos.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use slint::{
    ComponentHandle, LogicalSize, SharedString, Timer,
    platform::{Key, WindowEvent},
};

mod comun;

slint::slint! {
    #[edition = "1.19"]
    export { VentanaPrueba, AccionEditor, ClicEditor, Editores, FiguraEditor, HojaEditor, LetrasEditor, MarcaEditor, RectanguloEditor, TemaEditor, TonoEditor } from "ui/prueba.slint";
}

editor::puente!(VentanaPrueba);

const VECES: usize = 60;

type Tarea = (&'static str, usize, Vec<Key>, SharedString);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut argumentos = std::env::args().skip(1);
    let lineas: usize = argumentos.next().map_or(Ok(2000), |n| n.parse())?;
    let ancho: f32 = argumentos.next().map_or(Ok(640.0), |n| n.parse())?;
    let base = concat!(
        include_str!("../tests/textos/mezcla.md"),
        "\n",
        include_str!("../tests/textos/event-loop.md"),
        "\n"
    );
    let nota: Vec<&str> = base.lines().cycle().take(lineas).collect();
    let nota = nota.join("\n");

    comun::esconder()?;
    let ventana = VentanaPrueba::new()?;
    comun::registrar_fuentes()?;
    ventana.set_ancho(ancho);
    ventana
        .window()
        .set_size(LogicalSize::new(ancho + 40.0, 844.0));
    let hojas = conectar_editor(&ventana, 1);
    hojas.medidas(0, true, ancho, (0.0, 0.0), (0.0, 800.0));
    let inicio = Instant::now();
    hojas.abrir(0, &nota);
    println!("{lineas} líneas, {} KB, {ancho} px", nota.len() / 1024);
    println!("abrir: {:.1}", ms(inicio.elapsed()));
    hojas.ir_a(0, lineas / 2);
    ventana.invoke_enfocar();

    let tareas: Vec<Tarea> = vec![
        ("escribir una letra", VECES, vec![], "ñ".into()),
        ("Enter", VECES, vec![], Key::Return.into()),
        ("bajar una línea", VECES, vec![], Key::DownArrow.into()),
        ("bajar una página", 20, vec![], Key::PageDown.into()),
        ("elegir todo", 1, vec![Key::Control], "a".into()),
        ("ir al final", 1, vec![Key::Control], Key::End.into()),
    ];
    let pendientes: Vec<(usize, usize)> = tareas
        .iter()
        .enumerate()
        .flat_map(|(i, tarea)| (0..tarea.1).map(move |vez| (i, vez)))
        .collect();
    let tiempos = Rc::new(RefCell::new(vec![(Vec::new(), Vec::new()); tareas.len()]));

    let reloj = Timer::default();
    let v = ventana.as_weak();
    let mut siguiente = 0;
    let (lista, t) = (tareas.clone(), tiempos.clone());
    // Una tecla por vuelta, para que Slint alcance a desplazar la hoja.
    reloj.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(5),
        move || {
            let Some(ventana) = v.upgrade() else {
                return;
            };
            let Some((tarea, _)) = pendientes.get(siguiente).copied() else {
                slint::quit_event_loop().expect("sin ciclo de eventos");
                return;
            };
            siguiente += 1;
            let (_, _, modificadores, texto) = &lista[tarea];
            let enviar = |text: SharedString, baja: bool| {
                ventana.window().dispatch_event(if baja {
                    WindowEvent::KeyPressed { text }
                } else {
                    WindowEvent::KeyReleased { text }
                });
            };
            for tecla in modificadores {
                enviar((*tecla).into(), true);
            }
            let inicio = Instant::now();
            enviar(texto.clone(), true);
            let cuentas = inicio.elapsed();
            ventana.window().take_snapshot().expect("sin dibujo");
            let dibujo = inicio.elapsed() - cuentas;
            enviar(texto.clone(), false);
            for tecla in modificadores {
                enviar((*tecla).into(), false);
            }
            let suyos = &mut t.borrow_mut()[tarea];
            suyos.0.push(cuentas);
            suyos.1.push(dibujo);
        },
    );
    ventana.run()?;

    for ((nombre, ..), (cuentas, dibujo)) in tareas.iter().zip(tiempos.borrow_mut().iter_mut()) {
        println!(
            "{nombre}: cuentas {}, dibujo {}",
            resumen(cuentas),
            resumen(dibujo)
        );
    }
    Ok(())
}

fn resumen(tiempos: &mut [Duration]) -> String {
    tiempos.sort();
    match tiempos {
        [] => "sin datos".into(),
        [solo] => format!("{:.1}", ms(*solo)),
        [.., peor] => {
            let peor = ms(*peor);
            format!("{:.1} (peor {peor:.1})", ms(tiempos[tiempos.len() / 2]))
        }
    }
}

fn ms(tiempo: Duration) -> f64 {
    tiempo.as_secs_f64() * 1000.0
}
