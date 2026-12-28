//! Usan la ventana completa, con ratón y teclado, dibujada en memoria.

use std::{cell::Cell, rc::Rc, time::Duration};

use nucleo::{Almacen, Columna, DetallesTarea, Momento};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize, VecModel,
    platform::{
        Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        update_timers_and_animations,
    },
};

use super::sincronizar;
use crate::{DatosHoy, FaseHoy, PanelHoy, TareaVista, VentanaPrincipal, contexto::Contexto};

const ANCHO: u32 = 900;
const ALTO: u32 = 600;

pub struct EnMemoria {
    pub ventana: Rc<MinimalSoftwareWindow>,
    pub reloj: Rc<Cell<Duration>>,
}

impl Platform for EnMemoria {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.ventana.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.reloj.get()
    }
}

/// La app abierta con datos en memoria.
struct App {
    pantalla: Rc<MinimalSoftwareWindow>,
    pub reloj: Rc<Cell<Duration>>,
    ventana: VentanaPrincipal,
    ctx: Contexto,
}

impl App {
    fn abrir(tareas: &[(&str, Columna)]) -> Self {
        let pantalla = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let reloj = Rc::new(Cell::new(Duration::ZERO));
        // Cada prueba corre en su hilo, y la plataforma es de cada hilo.
        slint::platform::set_platform(Box::new(EnMemoria {
            ventana: pantalla.clone(),
            reloj: reloj.clone(),
        }))
        .unwrap();

        let mut almacen = Almacen::en_memoria().unwrap();
        let ahora = Momento::ahora();
        for (titulo, columna) in tareas {
            let tarea = almacen
                .crear_tarea(DetallesTarea::con_titulo(*titulo), &ahora)
                .unwrap();
            almacen
                .mover_tarea(tarea.id, *columna, None, &ahora)
                .unwrap();
        }
        let ventana = VentanaPrincipal::new().unwrap();
        let ctx = Contexto::nuevo(almacen, &ventana);
        super::conectar(&ctx, &ventana);
        ctx.refrescar();
        ventana.show().unwrap();
        pantalla.set_size(PhysicalSize::new(ANCHO, ALTO));
        let app = Self {
            pantalla,
            reloj,
            ventana,
            ctx,
        };
        app.evento(WindowEvent::WindowActiveChanged(true));
        app
    }

    fn datos(&self) -> DatosHoy<'_> {
        self.ventana.global::<DatosHoy>()
    }

    /// Avanza lo suficiente para que acaben las animaciones, y dibuja.
    fn asentar(&self) {
        let mut imagen = vec![PremultipliedRgbaColor::default(); (ANCHO * ALTO) as usize];
        for _ in 0..3 {
            self.reloj
                .set(self.reloj.get() + Duration::from_millis(200));
            update_timers_and_animations();
            self.pantalla.request_redraw();
            self.pantalla.draw_if_needed(|dibujo| {
                dibujo.render(&mut imagen, ANCHO as usize);
            });
        }
    }

    fn evento(&self, evento: WindowEvent) {
        self.pantalla.window().dispatch_event(evento);
        self.asentar();
    }

    fn tecla(&self, tecla: impl Into<slint::SharedString>) {
        let text = tecla.into();
        self.evento(WindowEvent::KeyPressed { text: text.clone() });
        self.evento(WindowEvent::KeyReleased { text });
    }

    fn con_control(&self, tecla: impl Into<slint::SharedString>) {
        let text = slint::SharedString::from(Key::Control);
        self.evento(WindowEvent::KeyPressed { text: text.clone() });
        self.tecla(tecla);
        self.evento(WindowEvent::KeyReleased { text });
    }

    fn puntero(&self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        self.evento(WindowEvent::PointerMoved { position });
    }

    fn apretar(&self, (x, y): (f32, f32)) {
        self.puntero((x, y));
        self.evento(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn soltar(&self, (x, y): (f32, f32)) {
        self.puntero((x, y));
        self.evento(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn arrastrar(&self, desde: (f32, f32), hasta: (f32, f32)) {
        self.evento(WindowEvent::WindowActiveChanged(true));
        self.apretar(desde);
        self.puntero((desde.0 + 10.0, desde.1));
        self.puntero(hasta);
        self.soltar(hasta);
        // Sin foco ni ratón encima, todas las tarjetas miden lo mismo.
        self.puntero((5.0, 5.0));
        self.evento(WindowEvent::WindowActiveChanged(false));
    }

    fn enfocar(&self, titulo: &str) {
        let d = self.datos();
        let columnas = [d.get_bandeja(), d.get_hoy(), d.get_curso(), d.get_hecho()];
        let tarea = columnas
            .iter()
            .flat_map(|filas| filas.iter())
            .find(|t| t.titulo == titulo)
            .unwrap();
        d.set_foco(tarea.id);
        self.asentar();
    }

    /// Los títulos de las cuatro columnas, separados por `|`.
    fn tablero(&self) -> String {
        let d = self.datos();
        [d.get_bandeja(), d.get_hoy(), d.get_curso(), d.get_hecho()]
            .map(|filas| {
                let titulos: Vec<String> = filas.iter().map(|t| t.titulo.into()).collect();
                titulos.join(",")
            })
            .join("|")
    }
}

/// Centro de una tarjeta de un renglón, sin pomodoro ni sugerencias a la vista.
/// Si cambian las medidas de la pantalla, cambian aquí.
fn tarjeta(columna: usize, puesto: usize) -> (f32, f32) {
    (320.0 + 157.0 * columna as f32, 281.0 + 61.0 * puesto as f32)
}

#[test]
fn arrastrar_mueve_y_ordena() {
    use Columna::{Bandeja, Hoy};
    let app = App::abrir(&[("a", Bandeja), ("b", Bandeja), ("c", Bandeja), ("d", Hoy)]);
    assert_eq!(app.tablero(), "a,b,c|d||");

    let (x, y) = tarjeta(0, 2);
    app.arrastrar(tarjeta(0, 0), (x, y + 15.0));
    assert_eq!(app.tablero(), "b,c,a|d||");
    let (x, y) = tarjeta(1, 0);
    app.arrastrar(tarjeta(0, 1), (x, y - 15.0));
    assert_eq!(app.tablero(), "b,a|c,d||");
    app.arrastrar(tarjeta(1, 0), tarjeta(3, 2));
    assert_eq!(app.tablero(), "b,a|d||c");

    // Soltar fuera del tablero no hace nada, y Escape cancela.
    app.arrastrar(tarjeta(0, 0), (100.0, 300.0));
    app.evento(WindowEvent::WindowActiveChanged(true));
    app.apretar(tarjeta(0, 0));
    app.puntero(tarjeta(1, 0));
    app.tecla(Key::Escape);
    app.puntero(tarjeta(2, 0));
    app.soltar(tarjeta(2, 0));
    assert_eq!(app.tablero(), "b,a|d||c");
}

#[test]
fn el_teclado_mueve_edita_borra_y_deshace() {
    use Columna::{Bandeja, Hoy};
    let app = App::abrir(&[("a", Bandeja), ("b", Bandeja), ("c", Hoy)]);
    app.enfocar("a");
    app.con_control(Key::DownArrow);
    assert_eq!(app.tablero(), "b,a|c||");
    // El foco sigue a la tarjeta de columna en columna.
    app.con_control(Key::RightArrow);
    assert_eq!(app.tablero(), "b|c,a||");
    app.con_control(Key::UpArrow);
    assert_eq!(app.tablero(), "b|a,c||");
    app.con_control(Key::RightArrow);
    app.con_control(Key::RightArrow);
    assert_eq!(app.tablero(), "b|c||a");
    assert!(app.datos().get_ofrece_descanso());

    // Salta En curso, que está vacía, y edita la de Hoy.
    app.tecla(Key::LeftArrow);
    app.tecla(Key::Return);
    app.tecla("x");
    // Un refresco no pisa lo que se está escribiendo.
    app.ctx.refrescar();
    app.asentar();
    app.tecla("y");
    app.tecla(Key::Return);
    assert_eq!(app.tablero(), "b|xy||a");
    app.tecla(Key::F2);
    app.tecla("z");
    app.tecla(Key::Escape);
    assert_eq!(app.tablero(), "b|xy||a");

    app.tecla(Key::Delete);
    assert_eq!(app.tablero(), "b|||a");
    app.enfocar("b");
    app.con_control("z");
    assert_eq!(app.tablero(), "b|xy||a");
}

#[test]
fn la_primera_tarea_se_escribe_arriba_y_queda_lista_para_empezar() {
    let app = App::abrir(&[]);
    assert!(!app.datos().get_hay_siguiente());
    let campo = (400.0, 109.0);
    app.apretar(campo);
    app.soltar(campo);
    app.tecla("a");
    app.tecla(Key::Return);
    assert_eq!(app.tablero(), "a|||");
    assert_eq!(app.datos().get_siguiente().titulo, "a");
    assert_eq!(app.datos().get_nueva(), "");
}

#[test]
fn si_no_cabe_se_explica_y_no_se_mueve() {
    use Columna::{Bandeja, Hoy};
    let app = App::abrir(&[("a", Hoy), ("b", Hoy), ("c", Hoy), ("d", Bandeja)]);
    app.enfocar("d");
    app.con_control(Key::RightArrow);
    assert_eq!(app.tablero(), "d|a,b,c||");
    assert!(app.ventana.get_error().contains("3 tareas"));
}

#[test]
fn completar_ofrece_la_siguiente_y_un_descanso() {
    use Columna::{Curso, Hoy};
    let app = App::abrir(&[("a", Curso), ("b", Hoy)]);
    let d = app.datos();
    d.invoke_empezar_enfoque();
    assert_eq!(d.get_fase(), FaseHoy::Enfoque);
    assert_eq!((d.get_quedan(), d.get_minutos()), (25, 25));

    d.invoke_completar();
    assert_eq!(d.get_siguiente().titulo, "b");
    assert!(!d.get_en_curso());
    assert_eq!(d.get_fase(), FaseHoy::Ninguna);
    assert!(d.get_ofrece_descanso());

    d.invoke_empezar_descanso();
    assert_eq!((d.get_fase(), d.get_quedan()), (FaseHoy::Descanso, 5));
    d.invoke_terminar_pomodoro();
    assert_eq!(d.get_fase(), FaseHoy::Ninguna);
    assert!(!d.get_ofrece_descanso());
}

#[test]
fn al_cumplirse_el_tiempo_avisa_y_no_arranca_otra_fase() {
    let app = App::abrir(&[("a", Columna::Curso)]);
    let d = app.datos();
    // Como si el equipo hubiera estado suspendido dos horas.
    let mut antes = Momento::ahora();
    antes.utc -= Duration::from_secs(2 * 60 * 60);

    app.ctx
        .cambiar(|almacen, _| almacen.empezar_enfoque(&antes));
    assert_eq!((d.get_quedan(), d.get_tiempo().as_str()), (0, "0:00"));
    app.asentar();
    assert_eq!(d.get_fase(), FaseHoy::Ninguna);
    assert_eq!(d.get_aviso(), "Terminó el enfoque.");
    assert!(d.get_ofrece_descanso());
    assert_eq!(d.get_siguiente().detalle, "25 min");

    app.ctx
        .cambiar(|almacen, _| almacen.empezar_descanso(&antes));
    app.asentar();
    assert_eq!(d.get_fase(), FaseHoy::Ninguna);
    assert_eq!(d.get_aviso(), "Terminó el descanso. Tu tarea sigue aquí.");
    assert!(d.get_en_curso());
}

#[test]
fn cambiar_el_dia_y_sugerir_un_paso_mas_corto() {
    use Columna::Hoy;
    let app = App::abrir(&[("a", Hoy)]);
    let d = app.datos();
    for _ in 0..3 {
        assert!(!d.get_sugiere_paso());
        d.invoke_empezar();
        d.set_panel(PanelHoy::CambioDia);
        app.asentar();
        d.invoke_cambiar_dia("".into());
        assert_eq!(d.get_panel(), PanelHoy::Ninguno);
        assert_eq!(app.tablero(), "a|||");
    }
    assert!(d.get_sugiere_paso());
    d.invoke_descartar_paso();
    assert!(!d.get_sugiere_paso());
    d.invoke_guardar_paso("abrir el archivo".into());
    assert_eq!(d.get_primer_paso(), "abrir el archivo");
}

#[test]
fn sincronizar_deja_el_modelo_igual() {
    let modelo = VecModel::default();
    for caso in ["", "a", "abc", "cab", "bx", "xcba", "abc", ""] {
        let filas: Vec<_> = caso
            .chars()
            .map(|c| TareaVista {
                id: c.to_string().into(),
                titulo: format!("{c} en {caso}").into(),
                ..Default::default()
            })
            .collect();
        sincronizar(&modelo, filas.clone());
        assert_eq!(modelo.iter().collect::<Vec<_>>(), filas, "{caso}");
    }
}
