//! El guardián completo con Windows de verdad y un navegador falso: ventanas con
//! los mismos controles, muy lejos de la pantalla y sin tomar el foco.

use std::{
    io::Read,
    os::windows::io::AsRawHandle,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicIsize, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use nucleo::Bloqueo;
use windows::{
    Win32::{
        Foundation::{FILETIME, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::Threading::{GetCurrentProcess, GetProcessTimes},
        UI::{
            Accessibility::NotifyWinEvent,
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::{Area, Cobertura, Cubierta, Guardian, Politica, Ventana, vigia::Opciones};

const LEJOS: i32 = -20_000;
/// Lo que ocupan las pestañas y la barra del navegador falso.
const ARRIBA: i32 = 80;

unsafe extern "system" fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn registrar() {
    unsafe {
        for nombre in [
            w!("Chrome_WidgetWin_1"),
            w!("BrowserRootView"),
            w!("MultiContentsView"),
            w!("TopContainerView"),
            w!("VerticalTabStripRegionView"),
            w!("Tapa"),
        ] {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(atender),
                lpszClassName: nombre,
                ..Default::default()
            });
        }
        // Un campo de texto de Windows con el nombre de la barra de Chromium.
        let mut campo = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            ..Default::default()
        };
        GetClassInfoExW(None, w!("EDIT"), &mut campo).unwrap();
        campo.lpszClassName = w!("OmniboxViewViews");
        RegisterClassExW(&campo);
    }
}

fn crear(clase: PCWSTR, titulo: &str, madre: Option<HWND>) -> HWND {
    let (estilo, extra) = match madre {
        Some(_) => (WS_CHILD | WS_VISIBLE, WINDOW_EX_STYLE(0)),
        None => (WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE),
    };
    let titulo = HSTRING::from(titulo);
    unsafe {
        CreateWindowExW(
            extra, clase, &titulo, estilo, LEJOS, LEJOS, 0, 0, madre, None, None, None,
        )
        .unwrap()
    }
}

/// Con otra escala, Windows cambiaría las medidas de las pruebas.
fn en_pixeles_reales() {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Un hilo con ventanas propias, que atiende sus mensajes.
fn en_su_hilo(crear: impl FnOnce() -> Vec<isize> + Send + 'static) -> Vec<isize> {
    let (listo, espera) = mpsc::channel();
    thread::spawn(move || unsafe {
        en_pixeles_reales();
        registrar();
        listo.send(crear()).unwrap();
        let mut mensaje = MSG::default();
        while GetMessageW(&mut mensaje, None, 0, 0).as_bool() {
            DispatchMessageW(&mensaje);
        }
    });
    espera.recv().unwrap()
}

fn colocar(ventana: isize, area: Area, opciones: SET_WINDOW_POS_FLAGS) {
    unsafe {
        SetWindowPos(
            HWND(ventana as _),
            None,
            area.izquierda,
            area.arriba,
            area.ancho(),
            area.alto(),
            SWP_NOACTIVATE | SWP_NOZORDER | opciones,
        )
        .unwrap();
    }
}

fn area(x: i32, y: i32, ancho: i32, alto: i32) -> Area {
    Area {
        izquierda: x,
        arriba: y,
        derecha: x + ancho,
        abajo: y + alto,
    }
}

struct Navegador {
    ventana: Ventana,
    raiz: isize,
    barra: isize,
    pagina: isize,
}

impl Navegador {
    fn abrir(donde: Area, direccion: &str) -> Self {
        en_pixeles_reales();
        let creadas = en_su_hilo(|| {
            let ventana = crear(w!("Chrome_WidgetWin_1"), "Página - Helium", None);
            let raiz = crear(w!("BrowserRootView"), "Página - Helium", Some(ventana));
            let barra = crear(w!("OmniboxViewViews"), "", Some(raiz));
            let pagina = crear(w!("MultiContentsView"), "", Some(raiz));
            [ventana, raiz, barra, pagina]
                .map(|h| h.0 as isize)
                .to_vec()
        });
        let navegador = Self {
            ventana: Ventana(creadas[0]),
            raiz: creadas[1],
            barra: creadas[2],
            pagina: creadas[3],
        };
        navegador.ir(direccion);
        navegador.mover(donde);
        colocar(creadas[0], donde, SWP_SHOWWINDOW);
        navegador
    }

    fn mover(&self, a: Area) {
        colocar(self.raiz, area(0, 0, a.ancho(), a.alto()), SWP_SHOWWINDOW);
        colocar(self.barra, area(100, 40, 400, 30), SWP_SHOWWINDOW);
        let pagina = area(0, ARRIBA, a.ancho(), a.alto() - ARRIBA);
        colocar(self.pagina, pagina, SWP_SHOWWINDOW);
        colocar(self.ventana.0, a, SWP_SHOWWINDOW);
    }

    /// Cambia la dirección y el título, como al cargar otra página.
    fn ir(&self, direccion: &str) {
        self.escribir(direccion);
        let titulo = HSTRING::from(format!("{direccion} - Helium"));
        unsafe { SetWindowTextW(self.ventana.hwnd(), &titulo).unwrap() };
    }

    /// Cambia solo la dirección.
    fn escribir(&self, direccion: &str) {
        let texto = HSTRING::from(direccion);
        let puntero = LPARAM(texto.as_ptr() as isize);
        unsafe {
            SendMessageW(
                HWND(self.barra as _),
                WM_SETTEXT,
                Some(WPARAM(0)),
                Some(puntero),
            )
        };
    }

    fn mostrar(&self, como: SHOW_WINDOW_CMD) {
        let _ = unsafe { ShowWindow(self.ventana.hwnd(), como) };
    }

    /// Queda justo encima de `otra`. No usa HWND_TOP: Windows lo ignora si la
    /// persona tiene otra app al frente.
    fn subir_sobre(&self, otra: Ventana) {
        let opciones = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let previa = GetWindow(otra.hwnd(), GW_HWNDPREV).unwrap_or(HWND_TOP);
            SetWindowPos(self.ventana.hwnd(), Some(previa), 0, 0, 0, 0, opciones).unwrap();
        }
    }

    fn cerrar(self) {
        unsafe { PostMessageW(Some(self.ventana.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
    }
}

/// El guardián mirando solo este proceso, con una ventana «al frente» fingida.
struct Prueba {
    guardian: Guardian,
    al_frente: Arc<AtomicIsize>,
    raton: Arc<Mutex<Option<(i32, i32)>>>,
    avisos: Arc<AtomicUsize>,
    /// Los navegadores en que se pidió la pausa, en orden.
    pausas: Arc<Mutex<Vec<Ventana>>>,
}

impl Prueba {
    fn nueva(proceso: u32) -> Self {
        en_pixeles_reales();
        let al_frente = Arc::new(AtomicIsize::new(0));
        let avisos = Arc::new(AtomicUsize::new(0));
        let (f, a) = (al_frente.clone(), avisos.clone());
        let pausas = Arc::new(Mutex::new(Vec::new()));
        let suyas = pausas.clone();
        let raton = Arc::new(Mutex::new(None));
        let suyo = raton.clone();
        let opciones = Opciones {
            solo_proceso: Some(proceso),
            al_frente: Box::new(move || {
                Some(Ventana(f.load(Ordering::SeqCst))).filter(|v| v.0 != 0)
            }),
            raton: Box::new(move || *suyo.lock().unwrap()),
            al_tapar: Box::new(move |navegador, sigue| {
                assert!(sigue(), "recién tapado");
                suyas.lock().unwrap().push(navegador);
            }),
        };
        // UI Automation falla si varios hilos lo estrenan a la vez. La app solo
        // tiene un guardián.
        static ESTRENO: Mutex<()> = Mutex::new(());
        let _uno = ESTRENO.lock().unwrap_or_else(PoisonError::into_inner);
        let guardian = Guardian::con(opciones, move || {
            a.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        guardian.aplicar(Politica::para(&Bloqueo::default(), 0));
        Self {
            guardian,
            al_frente,
            raton,
            avisos,
            pausas,
        }
    }

    fn poner_al_frente(&self, ventana: Ventana) {
        self.al_frente.store(ventana.0, Ordering::SeqCst);
    }

    /// Las tapas pedidas de estas ventanas, en su orden: las demás pruebas
    /// corren a la vez en el mismo proceso.
    fn de(&self, navegadores: &[&Navegador]) -> Vec<Option<Cubierta>> {
        let cubiertas = self.guardian.estado().cubiertas;
        navegadores
            .iter()
            .map(|n| cubiertas.iter().find(|c| c.navegador == n.ventana).cloned())
            .collect()
    }

    /// Cuántas veces se pidió pausar esa ventana.
    fn pausas(&self, n: &Navegador) -> usize {
        let pausas = self.pausas.lock().unwrap();
        pausas.iter().filter(|v| **v == n.ventana).count()
    }

    /// Espera a que se cumpla y devuelve cuánto tardó.
    fn hasta(&self, que: &str, cumple: impl Fn() -> bool) -> Duration {
        let desde = Instant::now();
        while !cumple() {
            assert!(desde.elapsed() < Duration::from_secs(9), "nunca: {que}");
            thread::sleep(Duration::from_millis(5));
        }
        desde.elapsed()
    }
}

fn pagina(ventana: Area) -> Area {
    Area {
        arriba: ventana.arriba + ARRIBA,
        ..ventana
    }
}

#[test]
fn tapa_solo_la_pagina_y_sigue_a_la_ventana() {
    let lugar = area(LEJOS, LEJOS, 1000, 700);
    let n = Navegador::abrir(lugar, "docs.rs/slint");
    let p = Prueba::nueva(std::process::id());
    p.poner_al_frente(n.ventana);
    thread::sleep(Duration::from_millis(800));
    assert_eq!(p.de(&[&n]), [None]);

    let tapada = |area| p.de(&[&n])[0].as_ref().is_some_and(|c| c.area == area);
    n.ir("youtube.com/watch?v=abc");
    let tardo = p.hasta("tapa YouTube", || tapada(pagina(lugar)));
    println!("tapar al cargar: {tardo:?}");
    for direccion in ["youtu.be/abc", "vm.tiktok.com/x", "m.youtube.com"] {
        n.ir("miyoutu.be");
        p.hasta("destapa uno parecido", || p.de(&[&n]) == [None]);
        n.ir(direccion);
        p.hasta(direccion, || tapada(pagina(lugar)));
    }

    // Moverla, cambiarla de tamaño y dejarla a media pantalla.
    for otro in [
        area(LEJOS + 300, LEJOS + 90, 1000, 700),
        area(LEJOS + 300, LEJOS + 90, 1600, 900),
        area(LEJOS, LEJOS, 640, 1000),
    ] {
        n.mover(otro);
        let tardo = p.hasta("la sigue", || tapada(pagina(otro)));
        println!("seguir la ventana: {tardo:?}");
    }

    n.mostrar(SW_SHOWMINNOACTIVE);
    p.hasta("se quita al minimizar", || p.de(&[&n]) == [None]);
    n.mostrar(SW_SHOWNOACTIVATE);
    p.hasta("vuelve al restaurar", || p.de(&[&n])[0].is_some());

    // Sin cambio de título, como al navegar dentro de una misma página.
    n.escribir("docs.rs");
    p.hasta("se quita al salir del sitio", || p.de(&[&n]) == [None]);
    n.cerrar();
}

#[test]
fn con_dos_ventanas_tapa_las_dos_aunque_se_use_otra_app() {
    let lugar = area(LEJOS, LEJOS + 3000, 800, 700);
    let una = Navegador::abrir(lugar, "tiktok.com/foryou");
    let otra = Navegador::abrir(area(LEJOS + 800, LEJOS + 3000, 800, 700), "docs.rs");
    let p = Prueba::nueva(std::process::id());
    p.hasta("tapa sin estar al frente", || {
        p.de(&[&una, &otra])[0].is_some()
    });
    p.poner_al_frente(otra.ventana);
    thread::sleep(Duration::from_millis(1500));
    let estan = p.de(&[&una, &otra]);
    assert!(estan[0].is_some() && estan[1].is_none());
    otra.ir("youtube.com");
    p.hasta("tapa las dos", || {
        p.de(&[&una, &otra]).iter().all(Option::is_some)
    });
    una.ir("docs.rs");
    p.hasta("destapa la que salió", || p.de(&[&una])[0].is_none());
    assert!(p.de(&[&otra])[0].is_some());
    una.cerrar();
    p.poner_al_frente(Ventana(0));
    otra.cerrar();
}

#[test]
fn la_tapa_queda_entre_el_navegador_y_las_demas_ventanas() {
    let lugar = area(LEJOS, LEJOS + 6000, 800, 700);
    let n = Navegador::abrir(lugar, "youtube.com");
    let ventanas = en_su_hilo(|| {
        ["tapa", "otra app"]
            .map(|titulo| crear(w!("Tapa"), titulo, None).0 as isize)
            .to_vec()
    });
    let (tapa, otra) = (Ventana(ventanas[0]), Ventana(ventanas[1]));
    tapa.no_activar();
    let p = Prueba::nueva(std::process::id());
    p.guardian.registrar_tapa(tapa);
    let cubrir = || {
        if let Some(c) = &p.de(&[&n])[0] {
            tapa.cubrir(c.navegador, c.area);
        }
    };
    p.hasta("la coloca", || {
        cubrir();
        tapa.pegada_a(n.ventana)
    });
    assert_eq!(tapa.cliente(), pagina(lugar));

    // Otra app por encima no queda tapada.
    colocar(otra.0, lugar, SWP_SHOWWINDOW);
    unsafe {
        let opciones = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        SetWindowPos(otra.hwnd(), Some(HWND_TOP), 0, 0, 0, 0, opciones).unwrap();
    }
    cubrir();
    assert!(tapa.pegada_a(n.ventana) && !tapa.pegada_a(otra));

    // Al subir el navegador deja la tapa abajo: el guardián avisa y se arregla.
    n.subir_sobre(otra);
    assert!(!tapa.pegada_a(n.ventana));
    let antes = p.avisos.load(Ordering::SeqCst);
    p.hasta("avisa que quedó destapado", || {
        p.avisos.load(Ordering::SeqCst) > antes
    });
    cubrir();
    assert!(tapa.pegada_a(n.ventana));

    tapa.ocultar();
    assert!(!tapa.a_la_vista());
    let frente = Ventana::al_frente().map(Ventana::proceso);
    assert_ne!(frente, Some(std::process::id()), "nada tomó el foco");
    for ventana in ventanas {
        colocar(ventana, lugar, SWP_HIDEWINDOW);
    }
    n.cerrar();
}

/// Un Helium sin marco: las barras esperan fuera de la ventana y se deslizan
/// sobre la página. Medidas tomadas de uno de verdad, al 125 %.
struct SinMarco {
    n: Navegador,
    lateral: isize,
    arriba: isize,
    lugar: Area,
}

const LATERAL: i32 = 251;
const DE_ARRIBA: i32 = 43;

impl SinMarco {
    fn abrir(lugar: Area) -> Self {
        let n = Navegador::abrir(lugar, "docs.rs");
        let raiz = n.raiz;
        let suyas = en_su_hilo(move || {
            let madre = Some(HWND(raiz as _));
            [w!("VerticalTabStripRegionView"), w!("TopContainerView")]
                .map(|clase| crear(clase, "", madre).0 as isize)
                .to_vec()
        });
        let suyo = Self {
            n,
            lateral: suyas[0],
            arriba: suyas[1],
            lugar,
        };
        suyo.lateral(0, LATERAL);
        suyo.arriba(0);
        suyo
    }

    /// Asoma `visible` píxeles de los `ancho` que tiene.
    fn lateral(&self, visible: i32, ancho: i32) {
        let donde = area(visible - ancho, 10, ancho, self.lugar.alto() - 20);
        colocar(self.lateral, donde, SWP_SHOWWINDOW);
    }

    /// Baja empujando la página.
    fn arriba(&self, visible: i32) {
        let (ancho, alto) = (self.lugar.ancho(), self.lugar.alto());
        let donde = area(0, visible - DE_ARRIBA, ancho - 172, DE_ARRIBA);
        colocar(self.arriba, donde, SWP_SHOWWINDOW);
        colocar(
            self.n.barra,
            area(100, visible - 38, 400, 30),
            SWP_SHOWWINDOW,
        );
        colocar(
            self.n.pagina,
            area(0, visible, ancho, alto - visible),
            SWP_SHOWWINDOW,
        );
    }
}

#[test]
fn la_tapa_cede_el_sitio_a_las_barras_que_se_deslizan() {
    let lugar = area(LEJOS + 4000, LEJOS, 1816, 955);
    let s = SinMarco::abrir(lugar);
    let tapa = Ventana(en_su_hilo(|| vec![crear(w!("Tapa"), "tapa", None).0 as isize])[0]);
    let p = Prueba::nueva(std::process::id());
    p.guardian.registrar_tapa(tapa);
    p.poner_al_frente(s.n.ventana);
    let cobertura = Cobertura::nueva(tapa);
    let raton = |x, y| {
        *p.raton.lock().unwrap() = Some((lugar.izquierda + x, lugar.arriba + y));
    };
    // Qué ventana recibe el ratón en un punto, después de cubrir.
    let recibe = |x, y| {
        let mut mensaje = MSG::default();
        while unsafe { PeekMessageW(&mut mensaje, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&mensaje) };
        }
        if let Some(c) = &p.de(&[&s.n])[0] {
            cobertura.cubrir(c);
        }
        let punto = POINT {
            x: lugar.izquierda + x,
            y: lugar.arriba + y,
        };
        let suya = unsafe { GetAncestor(WindowFromPoint(punto), GA_ROOT) };
        if suya == tapa.hwnd() {
            't'
        } else if suya == s.n.ventana.hwnd() {
            'n'
        } else {
            '?'
        }
    };
    raton(900, 500);
    s.n.ir("youtube.com");
    p.hasta("tapa", || recibe(900, 500) == 't');
    let todo = p.de(&[&s.n])[0].as_ref().unwrap().area;
    assert_eq!(todo, lugar, "también donde estaban las barras");

    // El borde le llega al navegador aunque se vea la tapa.
    p.hasta("deja pasar el ratón en el borde", || recibe(3, 500) == 'n');
    assert_eq!((recibe(900, 3), recibe(12, 500)), ('n', 't'));
    let libres = || p.de(&[&s.n])[0].as_ref().unwrap().huecos.libres.clone();
    assert_eq!(libres(), []);

    // Con el ratón: la lateral sale en 200 ms y la tapa la sigue de cerca.
    raton(3, 500);
    let mut peor = Duration::ZERO;
    for visible in (0..=LATERAL + 10).step_by(29).chain([LATERAL + 10]).skip(1) {
        raton(3, 500 + visible % 2);
        s.lateral(visible, LATERAL);
        let borde = visible.min(LATERAL + 10) - 1;
        peor = peor.max(p.hasta("se aparta", || recibe(borde, 500) == 'n'));
        assert_eq!(recibe(visible + 14, 500), 't', "nada más queda libre");
    }
    println!("seguir la barra, lo peor: {peor:?}");
    assert_eq!(
        p.de(&[&s.n])[0].as_ref().unwrap().area,
        todo,
        "no cambia de tamaño"
    );
    // Se queda mientras esté afuera, y se cierra al esconderse.
    raton(900, 500);
    thread::sleep(Duration::from_millis(700));
    assert_eq!(recibe(100, 500), 'n');
    s.lateral(0, LATERAL);
    let tardo = p.hasta("vuelve", || recibe(100, 500) == 't');
    println!("volver a taparla: {tardo:?}");

    // Con el teclado, como Ctrl+L: el ratón sigue lejos.
    thread::sleep(Duration::from_millis(700));
    s.arriba(DE_ARRIBA);
    unsafe { NotifyWinEvent(EVENT_OBJECT_FOCUS, HWND(s.n.barra as _), OBJID_CLIENT.0, 0) };
    let tardo = p.hasta("se ve la de arriba", || recibe(300, 30) == 'n');
    println!("con el teclado: {tardo:?}");
    assert_eq!((recibe(1800, 30), recibe(900, 70)), ('n', 't'));
    assert_eq!(p.de(&[&s.n])[0].as_ref().unwrap().area, todo);
    s.arriba(0);
    p.hasta("vuelve la de arriba", || recibe(300, 30) == 't');
    // Si nadie avisa, igual se da cuenta.
    thread::sleep(Duration::from_millis(700));
    s.arriba(DE_ARRIBA);
    let tardo = p.hasta("sin aviso", || recibe(300, 30) == 'n');
    println!("sin aviso de foco: {tardo:?}");

    cobertura.ocultar();
    s.n.cerrar();
}

#[test]
fn pide_la_pausa_una_vez_por_cada_tapa() {
    let lugar = area(LEJOS, LEJOS + 15_000, 800, 700);
    let n = Navegador::abrir(lugar, "youtube.com/watch?v=a");
    let p = Prueba::nueva(std::process::id());
    p.poner_al_frente(n.ventana);
    p.hasta("tapa", || p.de(&[&n])[0].is_some());
    assert_eq!(p.pausas(&n), 1);
    // Moverla, otro video del mismo sitio o usar otra app no la repiten.
    n.mover(area(LEJOS + 90, LEJOS + 15_000, 900, 700));
    n.ir("youtube.com/watch?v=b");
    p.poner_al_frente(Ventana(0));
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(p.pausas(&n), 1);
    // Otro sitio cerrado, o volver a este después de salir, sí.
    n.ir("tiktok.com");
    p.hasta("otro sitio", || p.pausas(&n) == 2);
    n.ir("docs.rs");
    p.hasta("sale", || p.de(&[&n]) == [None]);
    assert_eq!(p.pausas(&n), 2);
    n.ir("tiktok.com");
    p.hasta("vuelve", || p.pausas(&n) == 3);
    n.cerrar();
}

#[test]
fn sin_barra_avisa_y_no_tapa() {
    let n = Navegador::abrir(area(LEJOS, LEJOS + 9000, 800, 700), "youtube.com");
    let p = Prueba::nueva(std::process::id());
    p.poner_al_frente(n.ventana);
    p.hasta("tapa", || p.de(&[&n])[0].is_some());
    unsafe { SendMessageW(HWND(n.barra as _), WM_CLOSE, None, None) };
    let tardo = p.hasta("avisa", || p.guardian.estado().sin_barra == Some(n.ventana));
    println!("avisar que no hay barra: {tardo:?}");
    p.hasta("no tapa a ciegas", || p.de(&[&n]) == [None]);
    n.cerrar();
}

#[test]
fn instagram_solo_cuenta_con_su_ventana_al_frente() {
    let lugar = area(LEJOS, LEJOS + 12_000, 800, 700);
    let n = Navegador::abrir(lugar, "instagram.com/reels");
    let p = Prueba::nueva(std::process::id());
    // Abierto a toda hora: la del equipo no se puede fingir aquí.
    let mut bloqueo = Bloqueo::default();
    bloqueo.instagram.abre = 0;
    p.guardian.aplicar(Politica::para(&bloqueo, 0));
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(p.guardian.tomar(), []);

    // Le quedan dos segundos: se cierra sin que nadie más intervenga.
    p.guardian.aplicar(Politica::para(&bloqueo, 20 * 60 - 2));
    p.poner_al_frente(n.ventana);
    p.hasta("se agotan los minutos", || p.de(&[&n])[0].is_some());
    let usos = p.guardian.tomar();
    let gastado: u32 = usos.iter().map(|uso| uso.segundos).sum();
    assert!(usos.iter().all(|uso| uso.con_cupo) && (2..=3).contains(&gastado));
    n.cerrar();
}

/// Lo abre `medir` en otro proceso, para no contar lo que gasta el navegador.
#[test]
#[ignore = "lo usa medir"]
fn navegador_aparte() {
    let _n = Navegador::abrir(area(LEJOS, LEJOS + 15_000, 1200, 800), "docs.rs");
    // Hasta que quien lo abrió cierre la entrada.
    let _ = std::io::stdin().read(&mut [0]);
}

/// `cargo test -p guardian --release medir -- --ignored --nocapture`
#[test]
#[ignore = "mide unos 45 segundos"]
fn medir() {
    const RATO: Duration = Duration::from_secs(14);
    let gasto = |que| gasto(que, unsafe { GetCurrentProcess() }, RATO);
    // El proceso 0 no tiene ventanas: es el guardián sin navegador a la vista.
    let quieto = Prueba::nueva(0);
    gasto("sin navegador");
    drop(quieto);

    let mut aparte = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "vigia::pruebas_completas::navegador_aparte",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let p = Prueba::nueva(aparte.id());
    p.hasta("aparece el navegador", || {
        let suya = Ventana::todas()
            .into_iter()
            .find(|v| v.proceso() == aparte.id() && v.a_la_vista());
        suya.inspect(|v| p.poner_al_frente(*v)).is_some()
    });
    gasto("navegador al frente");
    p.poner_al_frente(Ventana(0));
    gasto("navegador a la vista, detrás");
    drop(aparte.stdin.take());
    aparte.wait().unwrap();
}

/// Milisegundos de procesador que ha usado un proceso.
fn procesador(proceso: HANDLE) -> f64 {
    let mut t = [FILETIME::default(); 4];
    let [creado, fin, nucleo, usuario] = &mut t;
    unsafe { GetProcessTimes(proceso, creado, fin, nucleo, usuario) }.unwrap();
    let cien_ns =
        |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) as f64;
    (cien_ns(&t[2]) + cien_ns(&t[3])) / 10_000.0
}

fn gasto(que: &str, proceso: HANDLE, rato: Duration) -> f64 {
    thread::sleep(Duration::from_secs(1));
    let (antes, desde) = (procesador(proceso), Instant::now());
    thread::sleep(rato);
    let usado = procesador(proceso) - antes;
    let por_ciento = usado / desde.elapsed().as_secs_f64() / 10.0;
    println!("{que}: {usado:.0} ms en {rato:?} = {por_ciento:.2} % de un núcleo");
    por_ciento
}

/// Aunque la prueba falle, la app no queda abierta.
struct CierraAlSoltar(Child);

impl Drop for CierraAlSoltar {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Sin fingir el ratón, que está lejos: las barras salen solas, como con el
/// teclado.
fn con_barras_que_se_deslizan(
    tapas: &dyn Fn() -> Vec<Ventana>,
    hasta: &dyn Fn(&str, &dyn Fn() -> bool),
) {
    let lugar = area(LEJOS + 4000, LEJOS, 1816, 955);
    let s = SinMarco::abrir(lugar);
    s.n.ir("youtube.com");
    let encima = || tapas().into_iter().find(|t| t.pegada_a(s.n.ventana));
    // Lo que recibe el ratón: la tapa o el navegador.
    let tapado = |x: i32, y: i32| {
        let punto = POINT {
            x: lugar.izquierda + x,
            y: lugar.arriba + y,
        };
        let suya = unsafe { GetAncestor(WindowFromPoint(punto), GA_ROOT) };
        let tapa = encima().map(Ventana::hwnd);
        assert!(suya == s.n.ventana.hwnd() || Some(suya) == tapa || tapa.is_none());
        Some(suya) == tapa
    };
    hasta("tapa la ventana sin marco", &|| tapado(900, 500));
    hasta("deja pasar el ratón en el borde", &|| {
        !tapado(3, 500) && !tapado(900, 3)
    });
    assert_eq!(encima().unwrap().cliente(), lugar);
    let foco =
        || unsafe { NotifyWinEvent(EVENT_OBJECT_FOCUS, HWND(s.n.barra as _), OBJID_CLIENT.0, 0) };
    foco();
    for visible in [40, 90, 140, 190, 230, LATERAL] {
        s.lateral(visible, LATERAL);
        hasta("  la tapa se aparta", &|| !tapado(visible - 1, 500));
        assert!(tapado(visible + 14, 500));
    }
    s.lateral(0, LATERAL);
    hasta("  y vuelve", &|| tapado(100, 500));
    foco();
    s.arriba(DE_ARRIBA);
    hasta("  la de arriba", &|| !tapado(300, 30) && !tapado(1800, 30));
    assert!(tapado(900, 70));
    assert_eq!(encima().unwrap().cliente(), lugar, "no cambia de tamaño");
    s.n.cerrar();
    hasta("se quita al cerrar", &|| tapas().is_empty());
}

/// Moon arranca escondida, tapa igual, vuelve al abrirla otra vez y la X la
/// esconde. Necesita lo mismo que `con_la_app`.
#[test]
#[ignore = "necesita la app compilada"]
fn sigue_activa_escondida() {
    en_pixeles_reales();
    let programa = std::env::var_os("MOON_EXE").expect("falta MOON_EXE");
    let abrir = |argumentos: &[&str]| {
        Command::new(&programa)
            .args(argumentos)
            .env("MOON_NAVEGADOR_PID", std::process::id().to_string())
            .env("MOON_CAPTURA", "")
            .spawn()
            .map(CierraAlSoltar)
            .unwrap()
    };
    let n = Navegador::abrir(area(LEJOS, LEJOS, 1280, 844), "docs.rs");
    let mut app = abrir(&["--escondida"]);
    let (id, suya) = (app.0.id(), HANDLE(app.0.as_raw_handle()));
    let suyas = || {
        let todas = Ventana::todas().into_iter();
        // winit tiene una suya, transparente, para sus mensajes.
        let interna = |v: &Ventana| v.clase() == "Winit Thread Event Target";
        todas.filter(move |v| v.proceso() == id && v.a_la_vista() && !interna(v))
    };
    let principal = || suyas().find(|v| v.titulo() == "Moon");
    let tapada = || suyas().any(|v| v.titulo().ends_with("está bloqueado"));
    let hasta = |que: &str, cumple: &dyn Fn() -> bool| {
        let desde = Instant::now();
        while !cumple() {
            assert!(desde.elapsed() < Duration::from_secs(12), "nunca: {que}");
            thread::sleep(Duration::from_millis(5));
            let frente = Ventana::al_frente().map(Ventana::proceso);
            assert_ne!(frente, Some(id), "Moon tomó el foco");
        }
        println!("{que}: {:?}", desde.elapsed());
    };
    thread::sleep(Duration::from_secs(3));
    assert_eq!(suyas().count(), 0, "arranca sin mostrar nada");
    gasto("escondida desde el arranque", suya, Duration::from_secs(5));
    n.ir("youtube.com");
    hasta("tapa sin su ventana", &tapada);
    n.ir("docs.rs");
    hasta("se quita", &|| !tapada());
    n.ir("youtube.com");
    hasta("reusa la tapa", &tapada);
    assert!(principal().is_none());

    // Abrirla otra vez muestra la que ya está, y la segunda termina.
    let otra_vez = |que: &str| {
        let mut segunda = abrir(&[]);
        hasta(que, &|| principal().is_some());
        let desde = Instant::now();
        while segunda.0.try_wait().unwrap().is_none() {
            assert!(desde.elapsed() < Duration::from_secs(6), "la segunda sigue");
            thread::sleep(Duration::from_millis(20));
        }
    };
    otra_vez("vuelve desde el arranque");
    for _ in 0..2 {
        let cerrar = principal().unwrap();
        unsafe { PostMessageW(Some(cerrar.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
        hasta("la X la esconde", &|| principal().is_none());
        assert!(app.0.try_wait().unwrap().is_none(), "sigue activa");
        assert!(tapada(), "sigue tapando");
        otra_vez("vuelve después de la X");
    }
    n.ir("docs.rs");
    hasta("destapa", &|| !tapada());
    let cerrar = principal().unwrap();
    unsafe { PostMessageW(Some(cerrar.hwnd()), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
    hasta("se esconde", &|| suyas().count() == 0);
    // Una tapa oculta no debe seguir pidiendo que la dibujen.
    let usado = gasto("escondida con la X", suya, Duration::from_secs(5));
    assert!(usado < 1.5, "{usado}");
    n.cerrar();
}

/// La app de verdad, escondida como en las capturas, tapando navegadores falsos.
/// Necesita MOON_EXE, compilada para desarrollar, y MOON_DB con una base de
/// prueba.
#[test]
#[ignore = "necesita la app compilada"]
fn con_la_app() {
    en_pixeles_reales();
    let lugar = area(LEJOS, LEJOS, 1280, 844);
    let una = Navegador::abrir(lugar, "docs.rs");
    let app = Command::new(std::env::var_os("MOON_EXE").expect("falta MOON_EXE"))
        .env("MOON_NAVEGADOR_PID", std::process::id().to_string())
        // Escondida y sin capturar.
        .env("MOON_CAPTURA", "")
        .spawn()
        .map(CierraAlSoltar)
        .unwrap();
    let (id, suya) = (app.0.id(), HANDLE(app.0.as_raw_handle()));
    let tapas = || -> Vec<Ventana> {
        let todas = Ventana::todas().into_iter();
        todas
            .filter(|v| v.proceso() == id && v.a_la_vista())
            .filter(|v| v.titulo().ends_with("está bloqueado"))
            .collect()
    };
    let bien = |n: &Navegador, lugar: Area| {
        let encima = tapas().into_iter().find(|t| t.pegada_a(n.ventana));
        encima.is_some_and(|t| t.cliente() == pagina(lugar))
    };
    let sin_foco = || {
        let frente = Ventana::al_frente().map(Ventana::proceso);
        assert_ne!(frente, Some(id), "Moon tomó el foco");
    };
    let hasta = |que: &str, cumple: &dyn Fn() -> bool| {
        let desde = Instant::now();
        while !cumple() {
            assert!(desde.elapsed() < Duration::from_secs(12), "nunca: {que}");
            thread::sleep(Duration::from_millis(2));
            sin_foco();
        }
        println!("{que}: {:?}", desde.elapsed());
    };

    let principal = || {
        let todas = Ventana::todas().into_iter();
        todas
            .filter(|v| v.proceso() == id)
            .find(|v| v.titulo() == "Moon" && v.a_la_vista())
    };
    hasta("abre la app", &|| principal().is_some());
    thread::sleep(Duration::from_secs(2));
    assert!(tapas().is_empty());
    una.ir("youtube.com/shorts");
    hasta("primera tapa, creando su ventana", &|| bien(&una, lugar));

    for paso in 1..=20 {
        let otro = area(LEJOS + paso * 13, LEJOS + paso * 7, 1280, 844);
        una.mover(otro);
        thread::sleep(Duration::from_millis(16));
    }
    let lugar = area(LEJOS + 260, LEJOS + 140, 1280, 844);
    hasta("la alcanza al soltar", &|| bien(&una, lugar));
    let lugar = area(LEJOS, LEJOS, 640, 1000);
    una.mover(lugar);
    hasta("a media pantalla", &|| bien(&una, lugar));

    let al_lado = area(LEJOS + 640, LEJOS, 640, 1000);
    let otra = Navegador::abrir(al_lado, "tiktok.com");
    hasta("una segunda ventana", &|| {
        bien(&una, lugar) && bien(&otra, al_lado)
    });
    assert_eq!(tapas().len(), 2);
    una.ir("docs.rs");
    hasta("se quita al salir", &|| tapas().len() == 1);
    assert!(bien(&otra, al_lado));
    otra.mostrar(SW_SHOWMINNOACTIVE);
    hasta("se quita al minimizar", &|| tapas().is_empty());
    let rato = Duration::from_secs(5);
    gasto("Moon a la vista, sin nada tapado", suya, rato);
    // Lo normal: el navegador delante y Moon minimizada.
    let _ = unsafe { ShowWindow(principal().unwrap().hwnd(), SW_SHOWMINNOACTIVE) };
    gasto("Moon minimizada, sin nada tapado", suya, rato);
    con_barras_que_se_deslizan(&tapas, &hasta);
    una.ir("m.youtube.com");
    hasta("reusa la ventana", &|| bien(&una, lugar));
    gasto("Moon minimizada, con una tapa a la vista", suya, rato);
    sin_foco();

    una.cerrar();
    otra.cerrar();
}
