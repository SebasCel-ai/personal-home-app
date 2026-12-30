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
        Foundation::{FILETIME, HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        System::Threading::{GetCurrentProcess, GetProcessTimes},
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::{
    Area, Cubierta, Guardian, Politica, Ventana,
    vigia::{Opciones, Salud},
};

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
    avisos: Arc<AtomicUsize>,
}

impl Prueba {
    fn nueva(proceso: u32) -> Self {
        en_pixeles_reales();
        let al_frente = Arc::new(AtomicIsize::new(0));
        let avisos = Arc::new(AtomicUsize::new(0));
        let (f, a) = (al_frente.clone(), avisos.clone());
        let opciones = Opciones {
            solo_proceso: Some(proceso),
            al_frente: Box::new(move || {
                Some(Ventana(f.load(Ordering::SeqCst))).filter(|v| v.0 != 0)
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
            avisos,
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

#[test]
fn sin_barra_avisa_y_no_tapa() {
    let n = Navegador::abrir(area(LEJOS, LEJOS + 9000, 800, 700), "youtube.com");
    let p = Prueba::nueva(std::process::id());
    p.poner_al_frente(n.ventana);
    p.hasta("tapa", || p.de(&[&n])[0].is_some());
    unsafe { SendMessageW(HWND(n.barra as _), WM_CLOSE, None, None) };
    let tardo = p.hasta("avisa", || p.guardian.estado().salud == Salud::SinBarra);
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

fn gasto(que: &str, proceso: HANDLE, rato: Duration) {
    thread::sleep(Duration::from_secs(1));
    let (antes, desde) = (procesador(proceso), Instant::now());
    thread::sleep(rato);
    let usado = procesador(proceso) - antes;
    let por_ciento = usado / desde.elapsed().as_secs_f64() / 10.0;
    println!("{que}: {usado:.0} ms en {rato:?} = {por_ciento:.2} % de un núcleo");
}

/// Aunque la prueba falle, la app no queda abierta.
struct CierraAlSoltar(Child);

impl Drop for CierraAlSoltar {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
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
    una.ir("m.youtube.com");
    hasta("reusa la ventana", &|| bien(&una, lugar));
    gasto("Moon minimizada, con una tapa a la vista", suya, rato);
    sin_foco();

    una.cerrar();
    otra.cerrar();
}
