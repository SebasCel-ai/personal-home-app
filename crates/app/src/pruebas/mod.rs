//! La ventana completa, con ratón y teclado, dibujada en memoria.

// Sin edición, como build.rs, para probar lo mismo que ve la app.
#[allow(deprecated)]
mod componentes;
#[allow(deprecated)]
pub mod contraste;
mod guardado;
mod movimiento;
mod primer_dia;

use std::{
    cell::{Cell, RefCell},
    fs::File,
    ops::Deref,
    rc::Rc,
    time::Duration,
};

use nucleo::{Almacen, Detalles, DiasSemana, Id};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize, Rgb8Pixel, SharedString,
    platform::{
        Clipboard, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        update_timers_and_animations,
    },
};

use crate::{
    DatosAviso, DatosLateral, DatosPomodoro, DatosRutinas, Navegacion, Pulso, Seccion,
    VentanaPrincipal, contexto::Contexto, lateral, pantallas, reloj,
};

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

    fn set_clipboard_text(&self, texto: &str, _: Clipboard) {
        copiar(texto);
    }

    fn clipboard_text(&self, _: Clipboard) -> Option<String> {
        Some(COPIADO.with_borrow(String::clone))
    }
}

thread_local! {
    static COPIADO: RefCell<String> = RefCell::default();
}

/// Lo deja listo para pegarlo.
pub fn copiar(texto: &str) {
    COPIADO.set(texto.to_owned());
}

/// Donde se dibuja una ventana y se le mandan el ratón y el teclado.
pub struct Mesa {
    pantalla: Rc<MinimalSoftwareWindow>,
    reloj: Rc<Cell<Duration>>,
}

impl Mesa {
    /// Va antes de crear la ventana. Cada prueba corre en su hilo, y la
    /// plataforma es de cada hilo.
    pub fn nueva() -> Self {
        let pantalla = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let reloj = Rc::new(Cell::new(Duration::ZERO));
        slint::platform::set_platform(Box::new(EnMemoria {
            ventana: pantalla.clone(),
            reloj: reloj.clone(),
        }))
        .unwrap();
        Self { pantalla, reloj }
    }

    /// Va después de mostrar la ventana.
    pub fn abrir(&self, tamano: PhysicalSize) {
        self.pantalla.set_size(tamano);
        self.evento(WindowEvent::WindowActiveChanged(true));
    }

    /// Avanza el reloj de a poco y dibuja, para que acaben las animaciones.
    pub fn pasar(&self, tiempo: Duration) {
        let hasta = self.reloj.get() + tiempo;
        while self.reloj.get() < hasta {
            let paso = Duration::from_millis(200);
            self.reloj.set(hasta.min(self.reloj.get() + paso));
            update_timers_and_animations();
            self.dibujar();
        }
    }

    pub fn dibujar(&self) -> Vec<Rgb8Pixel> {
        let tamano = self.pantalla.size();
        let puntos = (tamano.width * tamano.height) as usize;
        let mut imagen = vec![Rgb8Pixel::default(); puntos];
        self.pantalla.request_redraw();
        self.pantalla.draw_if_needed(|dibujo| {
            dibujo.render(&mut imagen, tamano.width as usize);
        });
        imagen
    }

    /// Guarda cómo se ve en la carpeta de MOON_CAPTURAS, si se pidió.
    pub fn guardar(&self, nombre: &str) {
        let Some(carpeta) = std::env::var_os("MOON_CAPTURAS") else {
            return;
        };
        let ruta = std::path::Path::new(&carpeta).join(format!("{nombre}.png"));
        let tamano = self.pantalla.size();
        let archivo = File::create(ruta).unwrap();
        let mut png = png::Encoder::new(archivo, tamano.width, tamano.height);
        png.set_color(png::ColorType::Rgb);
        let puntos: Vec<u8> = self
            .dibujar()
            .iter()
            .flat_map(|p| [p.r, p.g, p.b])
            .collect();
        let mut hoja = png.write_header().unwrap();
        hoja.write_image_data(&puntos).unwrap();
    }

    pub fn evento(&self, evento: WindowEvent) {
        self.pantalla.window().dispatch_event(evento);
        self.pasar(Duration::from_millis(400));
    }

    pub fn tecla(&self, tecla: impl Into<SharedString>) {
        let text = tecla.into();
        self.evento(WindowEvent::KeyPressed { text: text.clone() });
        self.evento(WindowEvent::KeyReleased { text });
    }

    pub fn tocar(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        self.evento(WindowEvent::PointerMoved { position });
        self.evento(WindowEvent::PointerPressed { position, button });
        self.evento(WindowEvent::PointerReleased { position, button });
    }
}

/// La app abierta con datos en memoria.
pub struct App {
    mesa: Mesa,
    pub ventana: VentanaPrincipal,
    pub ctx: Contexto,
}

impl Deref for App {
    type Target = Mesa;

    fn deref(&self) -> &Mesa {
        &self.mesa
    }
}

impl App {
    /// `llenar` pone los datos antes de abrir.
    pub fn abrir(ancho: u32, llenar: impl FnOnce(&mut Almacen)) -> Self {
        let mesa = Mesa::nueva();
        let mut almacen = Almacen::en_memoria().unwrap();
        llenar(&mut almacen);
        let ventana = VentanaPrincipal::new().unwrap();
        let ctx = Contexto::nuevo(almacen, &ventana);
        lateral::conectar(&ctx, &ventana);
        pantallas::conectar(&ctx, &ventana);
        ctx.refrescar();
        ventana.show().unwrap();
        mesa.abrir(PhysicalSize::new(ancho, 844));
        Self { mesa, ventana, ctx }
    }

    /// Cambia el tamaño de la ventana.
    pub fn medir(&self, ancho: u32, alto: u32) {
        self.mesa.abrir(PhysicalSize::new(ancho, alto));
        self.pasar(Duration::from_millis(600));
    }

    pub fn seccion(&self) -> Seccion {
        self.ventana.global::<Navegacion>().get_seccion()
    }

    pub fn aviso(&self) -> Option<(String, String)> {
        let datos = self.ventana.global::<DatosAviso>();
        let visto = datos.get_visto();
        visto.then(|| (datos.get_texto().into(), datos.get_accion().into()))
    }
}

/// Sin ninguna, "Rutinas" no queda solo en el lateral.
#[test]
fn el_lateral_nombra_las_rutinas_desde_la_primera() {
    let app = App::abrir(1280, |_| {});
    let letras = || {
        let imagen = app.dibujar();
        let fila = |y: usize| &imagen[y * 1280 + 24..y * 1280 + 100];
        (308..328).any(|y| fila(y).iter().any(|p| p.r > 100))
    };
    assert!(!letras());
    app.ctx
        .cambiar(|almacen, ahora| almacen.crear_rutina("Inglés", DiasSemana::TODOS, None, ahora));
    app.pasar(Duration::from_millis(400));
    assert!(letras());
}

fn rutina(almacen: &mut Almacen, nombre: &str) -> Id {
    let ahora = reloj::ahora();
    let creada = almacen.crear_rutina(nombre, DiasSemana::TODOS, None, &ahora);
    creada.unwrap().0
}

fn tareas_en_proceso(almacen: &mut Almacen, cuantas: usize) {
    let ahora = reloj::ahora();
    for i in 0..cuantas {
        let titulo = format!("Tarea {i}");
        let (id, _) = almacen
            .crear_tarea(&titulo, Detalles::default(), &ahora)
            .unwrap();
        almacen.tomar(id, &ahora).unwrap();
    }
}

#[test]
fn el_menu_cambia_de_pantalla_con_raton_y_teclado() {
    let app = App::abrir(1280, |_| {});
    assert_eq!(app.seccion(), Seccion::Home);
    let orden = [
        Seccion::Home,
        Seccion::Tareas,
        Seccion::Proyectos,
        Seccion::Notas,
        Seccion::Rutinas,
        Seccion::Ajustes,
    ];
    for (i, seccion) in orden.into_iter().enumerate() {
        app.tocar(110.0, 83.0 + 36.0 * i as f32);
        assert_eq!(app.seccion(), seccion);
    }
    // El primero del menú es también el primero con Tab.
    app.tecla(Key::Tab);
    app.tecla(Key::Return);
    assert_eq!(app.seccion(), Seccion::Home);
}

#[test]
fn el_lateral_angosto_navega_y_marca() {
    let app = App::abrir(640, |almacen| {
        rutina(almacen, "Leer");
    });
    let rutinas = app.ventana.global::<DatosLateral>().get_rutinas();
    let leer = || rutinas.row_data(0).unwrap();
    assert_eq!(leer().inicial, "L");
    app.tocar(31.0, 361.0);
    assert!(leer().hecha);
    app.tocar(31.0, 361.0);
    assert!(!leer().hecha);
    app.tocar(31.0, 124.0);
    assert_eq!(app.seccion(), Seccion::Tareas);
}

#[test]
fn una_rutina_se_marca_se_empieza_y_se_abre() {
    let mut id = None;
    let app = App::abrir(1280, |almacen| {
        tareas_en_proceso(almacen, 2);
        id = Some(rutina(almacen, "Leer"));
    });
    let rutinas = app.ventana.global::<DatosLateral>().get_rutinas();
    let leer = || rutinas.row_data(0).unwrap();
    assert!(leer().empezable && !leer().aro.is_empty());

    app.tocar(188.0, 353.0);
    assert!(leer().hecha && !leer().empezable && leer().aro.is_empty());
    app.tocar(188.0, 353.0);
    assert!(!leer().hecha);

    app.tocar(159.0, 353.0);
    assert!(!leer().empezable);
    let elegida = app.ctx.cambiar(|almacen, ahora| {
        let lista = almacen.en_proceso(ahora)?;
        Ok(app.ctx.elegida(&lista).copied())
    });
    assert_eq!(elegida.flatten().map(|una| una.id), id);

    app.tocar(50.0, 353.0);
    assert_eq!(app.seccion(), Seccion::Rutinas);
    let abierta = app.ventana.global::<DatosRutinas>().get_abierta();
    assert_eq!(Some(abierta.to_string()), id.map(|id| id.to_string()));
}

#[test]
fn si_no_cabe_se_avisa_y_el_aviso_se_va_solo() {
    let app = App::abrir(1280, |almacen| {
        tareas_en_proceso(almacen, 3);
        rutina(almacen, "Leer");
    });
    app.tocar(159.0, 353.0);
    let dice = "Ya tienes 3 en proceso. Termina o devuelve una";
    assert_eq!(app.aviso(), Some((dice.into(), String::new())));
    app.pasar(Duration::from_millis(2600));
    assert_eq!(app.aviso(), None);
}

#[test]
fn escondida_no_se_mueve_nada() {
    let app = App::abrir(1280, |_| {});
    let latido = || app.ventana.global::<Pulso>().get_ms();
    let pomodoro = app.ventana.global::<DatosPomodoro>();
    let rato = Duration::from_secs(1);
    let antes = latido();
    app.pasar(rato);
    assert_ne!(latido(), antes);

    app.ctx.poner_a_la_vista(false);
    app.pasar(Duration::from_millis(100));
    let (antes, quedan) = (latido(), pomodoro.get_quedan());
    app.ctx.avisar("Se acabó el descanso");
    app.pasar(rato * 10);
    assert_eq!((latido(), pomodoro.get_quedan()), (antes, quedan));
    // El aviso espera a que alguien lo vea.
    assert!(app.aviso().is_some());

    app.ctx.poner_a_la_vista(true);
    app.pasar(rato);
    assert_ne!(latido(), antes);
    assert!(app.aviso().is_some());
    app.pasar(rato * 2);
    assert_eq!(app.aviso(), None);
}

#[test]
fn el_aviso_deshace_lo_ultimo() {
    let app = App::abrir(1280, |almacen| {
        rutina(almacen, "Leer");
    });
    let rutinas = app.ventana.global::<DatosLateral>().get_rutinas();
    let id = rutinas.row_data(0).unwrap().id.parse().unwrap();
    let cambio = app
        .ctx
        .cambiar(|almacen, ahora| almacen.borrar_rutina(id, ahora));
    app.ctx
        .avisar_deshacer("Se borró la rutina", cambio.unwrap());
    app.pasar(Duration::from_secs(5));
    assert_eq!(rutinas.row_count(), 0);
    let dice = ("Se borró la rutina".to_owned(), "Deshacer".to_owned());
    assert_eq!(app.aviso(), Some(dice));
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(rutinas.row_count(), 1);
    assert_eq!(app.aviso(), None);

    let c = app.ctx.clone();
    app.ctx
        .avisar_ver("Ya es una tarea", move || c.ir(Seccion::Tareas, None));
    app.ventana.global::<DatosAviso>().invoke_tocar_accion();
    assert_eq!(app.seccion(), Seccion::Tareas);
}
