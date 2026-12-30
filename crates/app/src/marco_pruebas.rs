use slint::{
    ComponentHandle, LogicalPosition,
    platform::{Key, PointerEventButton, WindowEvent},
};
use windows::{Win32::Foundation::HINSTANCE, core::w};

use super::*;
use crate::pruebas::App;

const ENTERA: RECT = RECT {
    left: 100,
    top: 50,
    right: 1100,
    bottom: 850,
};
/// Con los bordes de 8 px y la franja de 31 que daría Windows.
const SUYA: RECT = RECT {
    left: 108,
    top: 81,
    right: 1092,
    bottom: 842,
};

#[test]
fn el_contenido_empieza_arriba_y_conserva_los_otros_bordes() {
    let area = contenido(ENTERA, SUYA, None);
    assert_eq!(area, RECT { top: 50, ..SUYA });
}

#[test]
fn maximizada_ocupa_justo_el_monitor_y_deja_salir_la_barra() {
    // Maximizada, sobresale 8 px por cada lado de un monitor a la izquierda.
    let entera = RECT {
        left: -1928,
        top: -8,
        right: 8,
        bottom: 1040,
    };
    let suya = RECT {
        left: -1920,
        top: 23,
        right: 0,
        bottom: 1032,
    };
    let nada = Escondidas::default();
    let area = contenido(entera, suya, Some((8, nada)));
    assert_eq!(
        area,
        RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1032
        }
    );
    let todas = Escondidas {
        izquierda: true,
        arriba: true,
        derecha: true,
        abajo: true,
    };
    let area = contenido(entera, suya, Some((8, todas)));
    assert_eq!(
        area,
        RECT {
            left: -1918,
            top: 2,
            right: -2,
            bottom: 1030
        }
    );
}

#[test]
fn al_abrir_cabe_en_lo_libre_y_queda_en_el_centro() {
    let libre = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    // 1920 × 1080 a 125 %, con la barra de tareas abajo: solo sobra alto.
    let ((x, y), tamano) = centrada(libre(0, 0, 1920, 1020), (1600, 1055), 9);
    assert_eq!(tamano, (1600, 1002));
    assert_eq!((x, y), (151, 9));
    assert_eq!(y + tamano.1 + 9, 1020);
    // Si cabe, no cambia. En otro monitor, a la izquierda y con la barra arriba.
    let suya = centrada(libre(-2560, 48, 0, 1440), (1280, 844), 8);
    assert_eq!(suya, ((-1928, 322), (1280, 844)));
    // Tampoco cabe a lo ancho.
    let suya = centrada(libre(0, 0, 1024, 700), (1280, 844), 8);
    assert_eq!(suya, ((0, 8), (1008, 684)));
}

#[test]
fn arriba_se_cambia_el_tamano_salvo_maximizada() {
    let en = |x, y, borde| donde((x, y), ENTERA, borde, false);
    assert_eq!(en(500, 50, Some(8)), HTTOP);
    assert_eq!(en(500, 57, Some(8)), HTTOP);
    assert_eq!(en(500, 58, Some(8)), HTCLIENT);
    assert_eq!(en(110, 52, Some(8)), HTTOPLEFT);
    assert_eq!(en(1090, 52, Some(8)), HTTOPRIGHT);
    assert_eq!(en(500, 50, None), HTCLIENT);
    assert_eq!(donde((500, 80), ENTERA, Some(8), true), HTMAXBUTTON);
}

#[test]
fn los_lugares_negativos_se_conservan() {
    for lugar in [(0, 0), (1200, 844), (-1900, 30), (-5, -7)] {
        assert_eq!(separar(juntar(lugar)), lugar);
    }
}

unsafe extern "system" fn normal(v: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: pasa el mensaje tal como llegó.
    unsafe { DefWindowProcW(v, m, w, l) }
}

/// Una ventana de Windows que nunca se muestra.
struct Oculta(HWND);

impl Oculta {
    fn nueva() -> Self {
        // SAFETY: la clase solo hace lo normal de Windows. Si ya existe, falla
        // sin más.
        let ventana = unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(normal),
                lpszClassName: w!("MoonPrueba"),
                ..Default::default()
            });
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("MoonPrueba"),
                w!(""),
                WS_OVERLAPPEDWINDOW,
                -20000,
                -20000,
                900,
                700,
                None,
                None,
                Some(HINSTANCE::default()),
                None,
            )
        };
        Self(ventana.unwrap())
    }

    fn medidas(&self) -> (RECT, (i32, i32), (i32, i32)) {
        let (mut entera, mut area) = (RECT::default(), RECT::default());
        // SAFETY: escriben en las dos.
        unsafe {
            GetWindowRect(self.0, &mut entera).unwrap();
            GetClientRect(self.0, &mut area).unwrap();
        }
        let (x, y) = dentro(self.0, (entera.left, entera.top));
        (entera, (area.right, area.bottom), (-x, -y))
    }

    fn mandar(&self, mensaje: u32, w: usize, l: LPARAM) -> isize {
        // SAFETY: la ventana es de este hilo.
        unsafe { SendMessageW(self.0, mensaje, Some(WPARAM(w)), Some(l)) }.0
    }
}

impl Drop for Oculta {
    fn drop(&mut self) {
        // SAFETY: la creó este hilo.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

#[test]
fn windows_quita_la_franja_y_deja_lo_demas() {
    let ventana = Oculta::nueva();
    let boton = Rc::new(Cell::new([0.0; 4]));
    let cambios = Rc::new(RefCell::new(Vec::new()));
    let (antes, contenido_antes, _) = ventana.medidas();
    let c = cambios.clone();
    assert!(instalar(ventana.0, boton.clone(), move |g| c
        .borrow_mut()
        .push(g)));

    // El contenido mide lo mismo y llega hasta arriba.
    let (entera, contenido, (izquierda, arriba)) = ventana.medidas();
    assert_eq!(contenido, contenido_antes);
    assert_eq!((entera.left, entera.top), (antes.left, antes.top));
    assert_eq!(arriba, 0);
    assert!(izquierda > 0);
    assert_eq!(entera.right - entera.left, contenido.0 + 2 * izquierda);

    // Los bordes, las esquinas y el botón.
    let en = |x: i32, y: i32| ventana.mandar(WM_NCHITTEST, 0, juntar((x, y))) as u32;
    let medio = (entera.top + entera.bottom) / 2;
    let centro = (entera.left + entera.right) / 2;
    assert_eq!(en(entera.left + 2, medio), HTLEFT);
    assert_eq!(en(entera.right - 3, medio), HTRIGHT);
    assert_eq!(en(centro, entera.bottom - 3), HTBOTTOM);
    assert_eq!(en(entera.right - 3, entera.bottom - 3), HTBOTTOMRIGHT);
    assert_eq!(en(entera.left + 2, entera.top + 2), HTTOPLEFT);
    assert_eq!(en(entera.right - 3, entera.top + 2), HTTOPRIGHT);
    assert_eq!(en(centro, entera.top + 2), HTTOP);
    assert_eq!(en(centro, entera.top + 30), HTCLIENT);
    boton.set([0.0, 20.0, 5000.0, 48.0]);
    assert_eq!(en(centro, entera.top + borde(ventana.0) + 32), HTMAXBUTTON);

    // Lo que winit pide, con la franja contada, da el contenido justo.
    let pedir = |ancho, alto, modo| {
        // SAFETY: la ventana es de este hilo.
        unsafe { SetWindowPos(ventana.0, None, 0, 0, ancho, alto, modo) }.unwrap();
    };
    let alto = 500 + franja(ventana.0) + izquierda;
    pedir(640 + 2 * izquierda, alto, PIDE_WINIT);
    assert_eq!(ventana.medidas().1, (640, 500));
    // Lo que se arrastra con el ratón se respeta tal cual.
    pedir(700, 600, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE);
    let (entera, ..) = ventana.medidas();
    assert_eq!(entera.bottom - entera.top, 600);

    // Maximizada: el borde que sobresale no es contenido.
    // SAFETY: la ventana es de este hilo. Solo cambia el estilo: no se muestra.
    unsafe {
        let estilo = GetWindowLongW(ventana.0, GWL_STYLE);
        SetWindowLongW(ventana.0, GWL_STYLE, estilo | WS_MAXIMIZE.0 as i32);
    }
    pedir(
        0,
        0,
        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
    let (entera, _, (_, arriba)) = ventana.medidas();
    assert_eq!(arriba, borde(ventana.0));
    let en = |y: i32| ventana.mandar(WM_NCHITTEST, 0, juntar((entera.left + 300, y))) as u32;
    boton.set([0.0; 4]);
    assert_eq!(en(entera.top + arriba + 1), HTCLIENT);

    ventana.mandar(WM_SIZE, SIZE_MAXIMIZED as usize, LPARAM(0));
    ventana.mandar(WM_SIZE, SIZE_MINIMIZED as usize, LPARAM(0));
    ventana.mandar(WM_SIZE, SIZE_RESTORED as usize, LPARAM(0));
    assert_eq!(*cambios.borrow(), [true, false]);
    // SAFETY: solo consulta.
    assert!(!unsafe { IsWindowVisible(ventana.0) }.as_bool());
}

/// Cada ventana de prueba necesita su propio hilo.
fn a_cada_ancho(prueba: fn(u32)) {
    for ancho in [1280, 640] {
        std::thread::spawn(move || prueba(ancho)).join().unwrap();
    }
}

/// Anota lo que la interfaz le pide a Windows.
fn anotar(app: &App) -> Rc<RefCell<Vec<&'static str>>> {
    let pasos: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let marco = app.ventana.global::<Marco>();
    let decir = |que| {
        let pasos = pasos.clone();
        move || pasos.borrow_mut().push(que)
    };
    marco.on_mover(decir("mover"));
    marco.on_menu(decir("menú"));
    marco.on_minimizar(decir("minimizar"));
    marco.on_maximizar(decir("maximizar"));
    marco.on_cerrar(decir("cerrar"));
    pasos
}

fn arrastrar(app: &App, x: f32, y: f32) {
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(x, y);
    app.evento(WindowEvent::PointerMoved { position });
    app.evento(WindowEvent::PointerPressed { position, button });
    let position = LogicalPosition::new(x + 30.0, y + 5.0);
    app.evento(WindowEvent::PointerMoved { position });
    app.evento(WindowEvent::PointerReleased { position, button });
}

#[test]
fn se_mueve_desde_lo_vacio_de_arriba_en_cada_pantalla() {
    use crate::{Navegacion, Seccion};
    a_cada_ancho(|ancho| {
        let app = App::abrir(ancho, |_| {});
        let pasos = anotar(&app);
        let entre = if ancho == 640 {
            (72.0, 9.0)
        } else {
            (228.0, 9.0)
        };
        for seccion in [
            Seccion::Home,
            Seccion::Tareas,
            Seccion::Proyectos,
            Seccion::Notas,
            Seccion::Rutinas,
            Seccion::Ajustes,
        ] {
            app.ventana.global::<Navegacion>().invoke_ir(seccion);
            app.pasar(std::time::Duration::from_millis(400));
            arrastrar(&app, entre.0, entre.1);
            assert_eq!(pasos.take(), ["mover"], "{seccion:?} a {ancho}");
        }
        // Un toque sin arrastrar no la mueve; dos seguidos la maximizan.
        app.tocar(entre.0, entre.1);
        assert!(pasos.take().is_empty());
        app.pasar(std::time::Duration::from_secs(1));
        let position = LogicalPosition::new(entre.0, entre.1);
        let button = PointerEventButton::Left;
        for _ in 0..2 {
            let ventana = app.ventana.window();
            ventana.dispatch_event(WindowEvent::PointerPressed { position, button });
            ventana.dispatch_event(WindowEvent::PointerReleased { position, button });
        }
        assert_eq!(pasos.take(), ["maximizar"]);
    });
}

#[test]
fn el_nombre_mueve_la_ventana_y_el_menu_no() {
    let app = App::abrir(1280, |_| {});
    let pasos = anotar(&app);
    arrastrar(&app, 80.0, 34.0);
    assert_eq!(pasos.take(), ["mover"]);
    arrastrar(&app, 60.0, 84.0);
    assert!(pasos.take().is_empty());

    let position = LogicalPosition::new(80.0, 34.0);
    let button = PointerEventButton::Right;
    app.evento(WindowEvent::PointerPressed { position, button });
    app.evento(WindowEvent::PointerReleased { position, button });
    assert_eq!(pasos.take(), ["menú"]);
}

#[test]
fn los_botones_a_lo_ancho_y_sobre_la_luna() {
    a_cada_ancho(|ancho| {
        let xs = if ancho == 640 {
            [16.0, 40.0, 64.0]
        } else {
            [137.0, 165.0, 193.0]
        };
        let app = App::abrir(ancho, |_| {});
        let pasos = anotar(&app);
        app.guardar(&format!("ventana-{ancho}"));
        for x in xs {
            app.tocar(x, 34.0);
        }
        assert_eq!(pasos.take(), ["minimizar", "maximizar", "cerrar"]);
        app.ventana.global::<Marco>().set_maximizada(true);
        app.pasar(std::time::Duration::from_millis(400));
        app.guardar(&format!("ventana-{ancho}-encima"));
    });
}

#[test]
fn se_llega_con_el_teclado() {
    let app = App::abrir(640, |_| {});
    let pasos = anotar(&app);
    // Van al final: hacia atrás son los primeros.
    app.tecla(Key::Backtab);
    app.guardar("ventana-640-teclado");
    app.tecla(Key::Return);
    app.tecla(Key::Backtab);
    app.tecla(Key::Return);
    app.tecla(Key::Backtab);
    app.tecla(" ");
    assert_eq!(pasos.take(), ["cerrar", "maximizar", "minimizar"]);
}

#[test]
fn en_el_pomodoro_tambien() {
    use crate::DatosPomodoro;
    a_cada_ancho(|ancho| {
        let app = App::abrir(ancho, |_| {});
        let pasos = anotar(&app);
        let sitio = Rc::new(Cell::new((0.0, 0.0)));
        let s = sitio.clone();
        let marco = app.ventana.global::<Marco>();
        marco.on_esta_maximizar(move |x, _, ancho, _| s.set((x, ancho)));
        app.ventana.global::<DatosPomodoro>().set_abierto(true);
        app.pasar(std::time::Duration::from_millis(600));
        app.guardar(&format!("ventana-{ancho}-pomodoro"));
        arrastrar(&app, 300.0, 20.0);
        // Sin cerrar: ahí confundiría con la X que vuelve a la app.
        for x in [34.0, 62.0, 90.0] {
            app.tocar(x, 48.0);
        }
        assert_eq!(pasos.take(), ["mover", "minimizar", "maximizar"]);
        assert_eq!(sitio.get(), (48.0, 28.0));
        app.ventana.global::<DatosPomodoro>().set_abierto(false);
        app.pasar(std::time::Duration::from_millis(400));
        let normal = if ancho == 640 {
            (28.0, 0.0)
        } else {
            (151.0, 28.0)
        };
        assert_eq!(sitio.get(), normal);
    });
}
