//! Un día de uso con todas las pantallas juntas, y la app cerrada y abierta otra vez.

use std::{cell::Cell, path::Path, rc::Rc, time::Duration};

use nucleo::{Almacen, Momento, habitos::DiasSemana};
use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize,
    platform::{
        PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        update_timers_and_animations,
    },
};

use super::hoy::pruebas::EnMemoria;
use crate::{
    DatosAjustes, DatosHabitos, DatosHoy, DatosNotas, FaseHoy, Seccion, VentanaPrincipal,
    contexto::Contexto,
};

const ANCHO: u32 = 1280;
const ALTO: u32 = 844;

struct App {
    pantalla: Rc<MinimalSoftwareWindow>,
    reloj: Rc<Cell<Duration>>,
    ventana: VentanaPrincipal,
    ctx: Contexto,
}

impl App {
    fn abrir(
        ruta: &Path,
        pantalla: &Rc<MinimalSoftwareWindow>,
        reloj: &Rc<Cell<Duration>>,
    ) -> Self {
        let ventana = VentanaPrincipal::new().unwrap();
        let ctx = Contexto::nuevo(Almacen::abrir(ruta).unwrap(), &ventana);
        super::conectar(&ctx, &ventana);
        ctx.refrescar();
        ventana.show().unwrap();
        pantalla.set_size(PhysicalSize::new(ANCHO, ALTO));
        let app = Self {
            pantalla: pantalla.clone(),
            reloj: reloj.clone(),
            ventana,
            ctx,
        };
        app.asentar();
        app
    }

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
        assert_eq!(self.ventana.get_error(), "");
    }

    fn clic(&self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        for evento in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            self.pantalla.window().dispatch_event(evento);
            self.asentar();
        }
    }

    fn ir(&self, seccion: Seccion) {
        self.ventana.set_seccion(seccion);
        self.ventana.invoke_seccion_cambiada();
        self.asentar();
    }

    fn hoy(&self) -> DatosHoy<'_> {
        self.ventana.global()
    }

    fn notas(&self) -> DatosNotas<'_> {
        self.ventana.global()
    }

    /// Como `main` al cerrar la ventana.
    fn cerrar(self) {
        self.ventana.hide().unwrap();
        self.ventana.invoke_cerrando();
    }
}

#[test]
fn un_dia_completo_sobrevive_a_cerrar_la_app() {
    let pantalla = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let reloj = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(EnMemoria {
        ventana: pantalla.clone(),
        reloj: reloj.clone(),
    }))
    .unwrap();
    let carpeta = std::env::temp_dir().join(format!("quiet-home-{}", nucleo::Id::nuevo()));
    std::fs::create_dir(&carpeta).unwrap();
    let ruta = carpeta.join("datos.db");

    let app = App::abrir(&ruta, &pantalla, &reloj);
    app.ctx
        .cambiar(|a, ahora| a.crear_habito("Caminar", DiasSemana::TODOS, ahora))
        .unwrap();

    // Lo escrito en una nota llega a la Bandeja al volver a Hoy.
    app.ir(Seccion::Notas);
    app.notas().invoke_nueva();
    app.notas().set_titulo("Curso".into());
    app.notas().set_cuerpo("- [ ] repasar caché".into());
    app.notas().invoke_editado();
    app.ir(Seccion::Hoy);
    let bandeja = app.hoy().get_bandeja();
    assert_eq!(bandeja.row_count(), 1);
    let tarea = bandeja.row_data(0).unwrap();
    assert_eq!(tarea.titulo, "repasar caché");

    // En curso enseña su nota bajo el tablero, y un clic la abre.
    app.hoy().invoke_mover(tarea.id, 2, 0);
    app.asentar();
    assert!(app.hoy().get_con_nota());
    assert_eq!(app.hoy().get_nota_titulo(), "Curso");
    assert_eq!(app.hoy().get_nota_texto(), "[ ] repasar caché");
    app.clic(700.0, 680.0);
    assert_eq!(app.ventana.get_seccion(), Seccion::Notas);
    assert_eq!(app.notas().get_titulo(), "Curso");

    app.ir(Seccion::Hoy);
    app.hoy().invoke_empezar_enfoque();
    assert_eq!(app.hoy().get_fase(), FaseHoy::Enfoque);
    app.hoy().invoke_terminar_pomodoro();
    assert_eq!(app.hoy().get_fase(), FaseHoy::Ninguna);
    app.hoy().invoke_completar();
    app.asentar();
    app.ir(Seccion::Notas);
    assert_eq!(app.notas().get_cuerpo(), "- [x] repasar caché");

    // El hábito se marca desde el lateral, estando en cualquier pantalla.
    let habitos = app.ventana.global::<DatosHabitos>();
    assert!(!habitos.get_habitos().row_data(0).unwrap().cumplido);
    app.clic(120.0, 740.0);
    assert!(habitos.get_habitos().row_data(0).unwrap().cumplido);

    // Endurecer vale ya; aflojar espera a mañana.
    let ajustes = app.ventana.global::<DatosAjustes>();
    ajustes.invoke_cambiar_instagram(-1);
    ajustes.invoke_guardar_reglas();
    assert_eq!(ajustes.get_instagram(), "15 min");
    assert_eq!(ajustes.get_pendientes().row_count(), 0);
    ajustes.invoke_cambiar_instagram(2);
    ajustes.invoke_guardar_reglas();
    assert_eq!(ajustes.get_instagram(), "15 min");
    assert_eq!(ajustes.get_pendientes().row_count(), 1);

    // Lo último que se escribe se guarda aunque se cierre sin salir de la nota.
    app.notas()
        .set_cuerpo("- [x] repasar caché\n- [ ] dormir".into());
    app.cerrar();

    let app = App::abrir(&ruta, &pantalla, &reloj);
    let hecho = app.hoy().get_hecho();
    assert_eq!(hecho.row_data(0).unwrap().titulo, "repasar caché");
    assert_eq!(
        app.hoy().get_bandeja().row_data(0).unwrap().titulo,
        "dormir"
    );
    let habitos = app.ventana.global::<DatosHabitos>();
    assert!(habitos.get_habitos().row_data(0).unwrap().cumplido);
    let ajustes = app.ventana.global::<DatosAjustes>();
    assert_eq!(ajustes.get_instagram(), "15 min");
    assert_eq!(ajustes.get_pendientes().row_count(), 1);

    // Sin nota, se crea enlazada y queda abierta.
    assert!(app.hoy().invoke_crear("leer".into()));
    let leer = app.hoy().get_bandeja();
    let leer = leer.iter().find(|t| t.titulo == "leer").unwrap();
    app.hoy().invoke_mover(leer.id, 2, 0);
    app.asentar();
    assert!(!app.hoy().get_con_nota());
    app.hoy().invoke_abrir_nota();
    app.asentar();
    assert_eq!(app.ventana.get_seccion(), Seccion::Notas);
    assert_eq!(app.notas().get_titulo(), "leer");
    assert!(app.hoy().get_con_nota());

    // De noche se cierra el día, con lo pendiente donde estaba.
    let mut noche = Momento::ahora();
    noche.hora = chrono::NaiveTime::from_hms_opt(23, 0, 0).unwrap();
    app.ctx.cambiar(|a, _| a.cerrar_dia(&noche)).unwrap();
    app.asentar();
    assert!(app.hoy().get_cerrado());
    app.cerrar();
    let app = App::abrir(&ruta, &pantalla, &reloj);
    assert!(app.hoy().get_cerrado());
    assert_eq!(app.hoy().get_curso().row_count(), 1);
    drop(app);
    let _ = std::fs::remove_dir_all(carpeta);
}

#[test]
fn el_bloqueo_deja_volver_con_un_clic_o_con_enter() {
    let pantalla = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let reloj = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(EnMemoria {
        ventana: pantalla.clone(),
        reloj: reloj.clone(),
    }))
    .unwrap();
    let ventana = crate::VentanaBloqueo::new().unwrap();
    let vueltas = Rc::new(Cell::new(0));
    let v = vueltas.clone();
    ventana.on_volver(move || v.set(v.get() + 1));
    ventana.set_sitio("TikTok".into());
    ventana.set_motivo("Lo elegiste como siempre bloqueado.".into());
    ventana.set_tarea("Escribir el informe de lectura".into());
    ventana.set_presente(true);
    ventana.show().unwrap();
    pantalla.set_size(PhysicalSize::new(1086, 713));

    let position = LogicalPosition::new(606.0, 439.0);
    let button = PointerEventButton::Left;
    let text = slint::SharedString::from(slint::platform::Key::Return);
    for evento in [
        WindowEvent::WindowActiveChanged(true),
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
        WindowEvent::KeyPressed { text: text.clone() },
        WindowEvent::KeyReleased { text },
    ] {
        reloj.set(reloj.get() + Duration::from_millis(500));
        update_timers_and_animations();
        pantalla.window().dispatch_event(evento);
    }
    assert_eq!(vueltas.get(), 2);
}
