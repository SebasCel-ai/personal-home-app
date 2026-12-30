//! Mide el editor con una nota larga en una ventana real.
//!
//! `cargo run --release -p editor --example medir -- [líneas]`
//!
//! Cada número va desde que llega la tecla hasta que el cuadro está dibujado.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use slint::{
    ComponentHandle, RenderingState, SharedString, Timer,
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
    let lineas = match std::env::args().nth(1) {
        Some(lineas) => lineas.parse()?,
        None => 2000,
    };
    let base = concat!(
        include_str!("../tests/textos/mezcla.md"),
        "\n",
        include_str!("../tests/textos/event-loop.md"),
        "\n"
    );
    let nota: Vec<&str> = base.lines().cycle().take(lineas).collect();
    let nota = nota.join("\n");

    let ventana = VentanaPrueba::new()?;
    comun::registrar_fuentes()?;
    let hojas = conectar_editor(&ventana, 1);
    hojas.medidas(0, true, 640.0, (0.0, 0.0), (0.0, 800.0));
    let inicio = Instant::now();
    hojas.abrir(0, &nota);
    println!("{lineas} líneas, {} KB", nota.len() / 1024);
    println!("abrir: {:.1} ms", ms(inicio.elapsed()));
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
    let tiempos = Rc::new(RefCell::new(vec![Vec::new(); tareas.len()]));
    let actual: Rc<Cell<Option<(usize, Instant)>>> = Rc::default();

    let (t, a) = (tiempos.clone(), actual.clone());
    ventana.window().set_rendering_notifier(move |estado, _| {
        if matches!(estado, RenderingState::AfterRendering)
            && let Some((tarea, inicio)) = a.take()
        {
            t.borrow_mut()[tarea].push(inicio.elapsed());
        }
    })?;

    let reloj = Timer::default();
    let v = ventana.as_weak();
    let mut siguiente = 0;
    let lista = tareas.clone();
    reloj.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            let Some(ventana) = v.upgrade() else {
                return;
            };
            // El cuadro anterior todavía no se dibuja.
            if actual.get().is_some() {
                return;
            }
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
            actual.set(Some((tarea, Instant::now())));
            enviar(texto.clone(), true);
            enviar(texto.clone(), false);
            for tecla in modificadores {
                enviar((*tecla).into(), false);
            }
            ventana.window().request_redraw();
        },
    );
    ventana.run()?;

    for ((nombre, ..), tiempos) in tareas.iter().zip(tiempos.borrow_mut().iter_mut()) {
        tiempos.sort();
        let Some(peor) = tiempos.last() else {
            println!("{nombre}: sin datos");
            continue;
        };
        println!(
            "{nombre}: mitad {:.1} ms, peor {:.1} ms ({} veces)",
            ms(tiempos[tiempos.len() / 2]),
            ms(*peor),
            tiempos.len()
        );
    }
    Ok(())
}

fn ms(tiempo: Duration) -> f64 {
    tiempo.as_secs_f64() * 1000.0
}
