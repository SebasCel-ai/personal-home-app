//! La ventana principal sin la franja de título de Windows.
//!
//! El marco sigue siendo el de Windows: solo se le quita la franja, al decirle
//! que el contenido empieza arriba del todo (`WM_NCCALCSIZE`). Así se conservan
//! la sombra, las esquinas, los acomodos, los bordes para cambiar el tamaño y
//! las animaciones. Con `no-frame` de Slint habría que imitar todo eso.
//!
//! winit cree que la franja sigue ahí y la suma al pedir un tamaño; aquí se
//! descuenta. Se instala antes de mostrar la ventana, para que no parpadee.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use slint::{
    ComponentHandle,
    winit_030::{
        WinitWindowAccessor,
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
    },
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ScreenToClient,
    },
    UI::{
        Controls::WM_MOUSELEAVE,
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi},
        Input::KeyboardAndMouse::{
            GetKeyState, ReleaseCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
            TrackMouseEvent, VK_LBUTTON,
        },
        Shell::{
            ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA,
            DefSubclassProc, RemoveWindowSubclass, SHAppBarMessage, SetWindowSubclass,
        },
        WindowsAndMessaging::*,
    },
};

use crate::{Marco, VentanaPrincipal};

/// Abre el menú de la ventana, fuera de lo que esté atendiendo Slint.
const MENU: u32 = WM_APP + 0x4D;
const ID: usize = 0x4D6F_6F6E;
/// Lo que se le deja a una barra de tareas escondida para que pueda salir.
const RENDIJA: i32 = 2;
/// Cómo pide winit un tamaño, y nadie más.
const PIDE_WINIT: SET_WINDOW_POS_FLAGS =
    SET_WINDOW_POS_FLAGS(SWP_NOZORDER.0 | SWP_NOREPOSITION.0 | SWP_NOMOVE.0 | SWP_NOACTIVATE.0);

thread_local! {
    static PRINCIPAL: Cell<Option<HWND>> = const { Cell::new(None) };
}

struct Estado {
    /// El botón de maximizar, en medidas de Slint: izquierda, arriba, derecha y
    /// abajo.
    boton: Rc<Cell<[f32; 4]>>,
    maximizada: Cell<bool>,
    /// Pasa a un monitor con otra escala.
    escalando: Cell<bool>,
    al_cambiar: RefCell<Box<dyn FnMut(bool)>>,
}

/// Muestra la ventana cuando ya no tiene la franja, o la deja lista y escondida.
/// Necesita que corra el ciclo de eventos, que empieza después.
pub fn mostrar(ventana: &VentanaPrincipal, visible: bool) -> Result<(), slint::PlatformError> {
    let boton = Rc::new(Cell::new([0.0; 4]));
    let marco = ventana.global::<Marco>();
    let b = boton.clone();
    marco.on_esta_maximizar(move |x, y, ancho, alto| b.set([x, y, x + ancho, y + alto]));
    marco.on_mover(|| avisar(WM_NCLBUTTONDOWN, HTCAPTION as usize));
    marco.on_menu(|| avisar(MENU, 0));
    // Lo mismo que hacen los botones de Windows.
    marco.on_minimizar(|| avisar(WM_SYSCOMMAND, SC_MINIMIZE as usize));
    marco.on_cerrar(|| avisar(WM_SYSCOMMAND, SC_CLOSE as usize));
    marco.on_maximizar(|| {
        let grande = PRINCIPAL.get().is_some_and(maximizada);
        let orden = if grande { SC_RESTORE } else { SC_MAXIMIZE };
        avisar(WM_SYSCOMMAND, orden as usize);
    });

    let ventana = ventana.clone_strong();
    slint::spawn_local(async move {
        if let Ok(suya) = ventana.window().winit_window().await
            && let Ok(manejador) = suya.window_handle()
            && let RawWindowHandle::Win32(manejador) = manejador.as_raw()
        {
            let numero = HWND(manejador.hwnd.get() as _);
            let debil = ventana.as_weak();
            let quitada = instalar(numero, boton, move |grande| {
                // Llega mientras Windows cambia el tamaño: se dice después.
                let _ = debil.upgrade_in_event_loop(move |v| {
                    v.global::<Marco>().set_maximizada(grande);
                });
            });
            if quitada {
                PRINCIPAL.set(Some(numero));
                // Una captura pide su tamaño y se queda lejos.
                if !crate::en_captura() {
                    acomodar(&ventana, numero);
                }
            }
        }
        if visible && let Err(error) = ventana.show() {
            eprintln!("No se pudo mostrar la ventana: {error}");
            let _ = slint::quit_event_loop();
        }
    })
    .map_err(|error| slint::PlatformError::Other(error.to_string()))?;
    Ok(())
}

/// La centra en el espacio libre de su monitor, y la achica si no cabe. El
/// tamaño se le pide a Slint: si no, al mostrarla pondría el del diseño.
fn acomodar(ventana: &VentanaPrincipal, numero: HWND) {
    let (mut entera, mut area) = (RECT::default(), RECT::default());
    // SAFETY: solo consulta la ventana y escribe en las dos.
    unsafe {
        let _ = GetWindowRect(numero, &mut entera);
        let _ = GetClientRect(numero, &mut area);
    }
    let libre = monitor(entera).rcWork;
    let ((x, y), (ancho, alto)) = centrada(libre, (area.right, area.bottom), borde(numero));
    let tamano = slint::PhysicalSize::new(ancho as u32, alto as u32);
    ventana.window().set_size(tamano);
    // SAFETY: la ventana es de este hilo.
    unsafe {
        let modo = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = SetWindowPos(numero, None, x, y, 0, 0, modo);
    }
}

/// Le manda un mensaje a la ventana, con el lugar del ratón. Se atiende después
/// de lo que Slint esté haciendo.
fn avisar(mensaje: u32, que: usize) {
    if let Some(ventana) = PRINCIPAL.get() {
        let lugar = juntar(raton());
        // SAFETY: es un número de ventana; si ya no existe, solo falla.
        let _ = unsafe { PostMessageW(Some(ventana), mensaje, WPARAM(que), lugar) };
    }
}

fn instalar(
    ventana: HWND,
    boton: Rc<Cell<[f32; 4]>>,
    al_cambiar: impl FnMut(bool) + 'static,
) -> bool {
    let estado = Box::into_raw(Box::new(Estado {
        boton,
        maximizada: Cell::default(),
        escalando: Cell::default(),
        al_cambiar: RefCell::new(Box::new(al_cambiar)),
    }));
    // SAFETY: la ventana es de este hilo. `estado` vive hasta WM_NCDESTROY, el
    // último mensaje que recibe.
    unsafe {
        if !SetWindowSubclass(ventana, Some(atender), ID, estado as usize).as_bool() {
            drop(Box::from_raw(estado));
            return false;
        }
        // Se quita lo que medía la franja, y el contenido queda como estaba.
        let mut area = RECT::default();
        let _ = GetWindowRect(ventana, &mut area);
        let _ = SetWindowPos(
            ventana,
            None,
            0,
            0,
            area.right - area.left,
            area.bottom - area.top - franja(ventana),
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    true
}

unsafe extern "system" fn atender(
    ventana: HWND,
    mensaje: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    estado: usize,
) -> LRESULT {
    // SAFETY: `instalar` lo creó y solo WM_NCDESTROY lo suelta.
    let suyo = unsafe { &*(estado as *const Estado) };
    // SAFETY: pasa los mensajes tal como llegaron, o con el ratón en su lugar.
    let pasar = |mensaje, w, l| unsafe { DefSubclassProc(ventana, mensaje, w, l) };
    let seguir = || pasar(mensaje, w, l);
    let en_maximizar = w.0 == HTMAXBUTTON as usize;

    // SAFETY: en cada mensaje, `l` apunta a lo que dice su documentación.
    unsafe {
        match mensaje {
            WM_NCCALCSIZE if w.0 != 0 && !IsIconic(ventana).as_bool() => {
                let medidas = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let entera = medidas.rgrc[0];
                let resultado = seguir();
                let grande = maximizada(ventana)
                    .then(|| (borde(ventana), escondidas(monitor(entera).rcMonitor)));
                medidas.rgrc[0] = contenido(entera, medidas.rgrc[0], grande);
                resultado
            }
            WM_NCHITTEST => {
                let resultado = seguir();
                if resultado.0 != HTCLIENT as isize {
                    return resultado;
                }
                let mut area = RECT::default();
                let _ = GetWindowRect(ventana, &mut area);
                let borde = (!maximizada(ventana)).then(|| borde(ventana));
                let (x, y) = separar(l);
                let boton = suyo.en_boton(ventana, x, y);
                LRESULT(donde((x, y), area, borde, boton) as isize)
            }
            WM_GETMINMAXINFO => {
                let resultado = seguir();
                let medidas = &mut *(l.0 as *mut MINMAXINFO);
                medidas.ptMinTrackSize.y -= franja(ventana);
                resultado
            }
            WM_WINDOWPOSCHANGING => {
                let lugar = &mut *(l.0 as *mut WINDOWPOS);
                let pide = suyo.escalando.get() || lugar.flags.contains(PIDE_WINIT);
                if pide
                    && !lugar.flags.contains(SWP_NOSIZE)
                    && !lugar.flags.contains(SWP_FRAMECHANGED)
                {
                    lugar.cy -= franja(ventana);
                }
                seguir()
            }
            WM_DPICHANGED => {
                let sugerida = *(l.0 as *const RECT);
                let grande = maximizada(ventana);
                suyo.escalando.set(true);
                let resultado = seguir();
                suyo.escalando.set(false);
                if grande {
                    // winit deja el tamaño del monitor anterior.
                    let _ = SetWindowPos(
                        ventana,
                        None,
                        sugerida.left,
                        sugerida.top,
                        sugerida.right - sugerida.left,
                        sugerida.bottom - sugerida.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                resultado
            }
            WM_SIZE => {
                let resultado = seguir();
                let grande = w.0 == SIZE_MAXIMIZED as usize;
                if w.0 != SIZE_MINIMIZED as usize && suyo.maximizada.replace(grande) != grande {
                    (suyo.al_cambiar.borrow_mut())(grande);
                }
                resultado
            }

            // Lo pide `ZonaVentana`: Windows mueve la ventana hasta que se suelta.
            WM_NCLBUTTONDOWN if w.0 == HTCAPTION as usize => {
                if GetKeyState(VK_LBUTTON.0 as i32) >= 0 {
                    return LRESULT(0);
                }
                let _ = ReleaseCapture();
                let resultado = seguir();
                // Windows se quedó con el aviso de que se soltó.
                let lugar = juntar(dentro(ventana, raton()));
                let _ = PostMessageW(Some(ventana), WM_LBUTTONUP, WPARAM(0), lugar);
                resultado
            }

            // Sobre el botón de maximizar Windows muestra sus acomodos y se
            // queda con el ratón: se le devuelve a Slint, que lo dibuja y lo
            // atiende.
            WM_NCMOUSEMOVE if en_maximizar => {
                pasar(WM_MOUSEMOVE, WPARAM(0), juntar(dentro(ventana, separar(l))));
                let mut salida = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: ventana,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut salida);
                LRESULT(0)
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if en_maximizar => pasar(
                WM_LBUTTONDOWN,
                WPARAM(1),
                juntar(dentro(ventana, separar(l))),
            ),
            WM_NCLBUTTONUP if en_maximizar => {
                pasar(WM_LBUTTONUP, WPARAM(0), juntar(dentro(ventana, separar(l))))
            }
            WM_MOUSELEAVE => {
                let (x, y) = raton();
                if suyo.en_boton(ventana, x, y) {
                    return LRESULT(0);
                }
                seguir()
            }
            WM_NCMOUSELEAVE => {
                pasar(WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
                seguir()
            }

            MENU => {
                abrir_menu(ventana, separar(l));
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(ventana, Some(atender), ID);
                if PRINCIPAL.get() == Some(ventana) {
                    PRINCIPAL.set(None);
                }
                let resultado = seguir();
                drop(Box::from_raw(estado as *mut Estado));
                resultado
            }
            _ => seguir(),
        }
    }
}

impl Estado {
    fn en_boton(&self, ventana: HWND, x: i32, y: i32) -> bool {
        let (x, y) = dentro(ventana, (x, y));
        // SAFETY: solo consulta la ventana.
        let escala = unsafe { GetDpiForWindow(ventana) } as f32 / 96.0;
        let (x, y) = (x as f32 / escala, y as f32 / escala);
        let [izquierda, arriba, derecha, abajo] = self.boton.get();
        x >= izquierda && x < derecha && y >= arriba && y < abajo
    }
}

// Cuentas

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Escondidas {
    izquierda: bool,
    arriba: bool,
    derecha: bool,
    abajo: bool,
}

/// El área del contenido, dentro de la ventana `entera`. `suya` es la que daría
/// Windows, con franja. Maximizada, la ventana sobresale del monitor lo que
/// mide su borde.
fn contenido(entera: RECT, suya: RECT, grande: Option<(i32, Escondidas)>) -> RECT {
    let mut area = RECT {
        top: entera.top,
        ..suya
    };
    if let Some((borde, barras)) = grande {
        area.top += borde + if barras.arriba { RENDIJA } else { 0 };
        area.left += if barras.izquierda { RENDIJA } else { 0 };
        area.right -= if barras.derecha { RENDIJA } else { 0 };
        area.bottom -= if barras.abajo { RENDIJA } else { 0 };
    }
    area
}

/// Dónde va la ventana y cuánto mide su contenido para quedar en el centro de
/// `libre`. El borde invisible también cabe: si no, el de abajo quedaría tras la
/// barra de tareas y no se podría tomar.
fn centrada(libre: RECT, (ancho, alto): (i32, i32), borde: i32) -> ((i32, i32), (i32, i32)) {
    let hay = (libre.right - libre.left, libre.bottom - libre.top);
    let ancho = ancho.min(hay.0 - 2 * borde).max(1);
    let alto = alto.min(hay.1 - 2 * borde).max(1);
    let x = libre.left + (hay.0 - ancho) / 2 - borde;
    let y = libre.top + (hay.1 - alto) / 2;
    ((x, y), (ancho, alto))
}

/// Qué parte de la ventana es un punto del contenido. Los otros bordes quedan
/// fuera de él y los atiende Windows.
fn donde((x, y): (i32, i32), area: RECT, borde: Option<i32>, en_boton: bool) -> u32 {
    if let Some(borde) = borde
        && y < area.top + borde
    {
        return if x < area.left + 2 * borde {
            HTTOPLEFT
        } else if x >= area.right - 2 * borde {
            HTTOPRIGHT
        } else {
            HTTOP
        };
    }
    if en_boton { HTMAXBUTTON } else { HTCLIENT }
}

/// Dos medidas en un mensaje. Con varios monitores pueden ser negativas.
fn separar(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

fn juntar((x, y): (i32, i32)) -> LPARAM {
    LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as i32 as isize)
}

// Consultas a Windows

fn maximizada(ventana: HWND) -> bool {
    // SAFETY: solo consulta la ventana.
    unsafe { IsZoomed(ventana) }.as_bool()
}

/// Lo que mide la franja con su borde de arriba, según winit.
fn franja(ventana: HWND) -> i32 {
    let mut area = RECT::default();
    // SAFETY: solo consulta la ventana y escribe en `area`.
    unsafe {
        let estilo = WINDOW_STYLE(GetWindowLongW(ventana, GWL_STYLE) as u32);
        let otro = WINDOW_EX_STYLE(GetWindowLongW(ventana, GWL_EXSTYLE) as u32);
        let _ = AdjustWindowRectExForDpi(&mut area, estilo, false, otro, GetDpiForWindow(ventana));
    }
    -area.top
}

/// Lo que mide el borde invisible para cambiar el tamaño.
fn borde(ventana: HWND) -> i32 {
    // SAFETY: solo consultas.
    unsafe {
        let escala = GetDpiForWindow(ventana);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, escala)
            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, escala)
    }
}

fn monitor(area: RECT) -> MONITORINFO {
    let mut datos = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: solo consulta y escribe en `datos`, que dice su tamaño.
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromRect(&area, MONITOR_DEFAULTTONEAREST), &mut datos);
    }
    datos
}

/// Los lados de ese monitor con una barra de tareas que se esconde sola.
fn escondidas(monitor: RECT) -> Escondidas {
    let hay = |lado| {
        let mut datos = APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            uEdge: lado,
            rc: monitor,
            ..Default::default()
        };
        // SAFETY: solo consulta.
        unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut datos) != 0 }
    };
    Escondidas {
        izquierda: hay(ABE_LEFT),
        arriba: hay(ABE_TOP),
        derecha: hay(ABE_RIGHT),
        abajo: hay(ABE_BOTTOM),
    }
}

/// Dónde está el ratón en el escritorio.
fn raton() -> (i32, i32) {
    let mut punto = POINT::default();
    // SAFETY: escribe en `punto`.
    let _ = unsafe { GetCursorPos(&mut punto) };
    (punto.x, punto.y)
}

/// Un punto del escritorio, desde la esquina del contenido.
fn dentro(ventana: HWND, (x, y): (i32, i32)) -> (i32, i32) {
    let mut punto = POINT { x, y };
    // SAFETY: escribe en `punto`.
    let _ = unsafe { ScreenToClient(ventana, &mut punto) };
    (punto.x, punto.y)
}

/// El menú de Windows, con lo que se puede hacer ahora.
fn abrir_menu(ventana: HWND, (x, y): (i32, i32)) {
    let grande = maximizada(ventana);
    // SAFETY: el menú es de la ventana y Windows lo libera con ella.
    unsafe {
        let menu = GetSystemMenu(ventana, false);
        for (orden, se_puede) in [
            (SC_RESTORE, grande),
            (SC_MOVE, !grande),
            (SC_SIZE, !grande),
            (SC_MAXIMIZE, !grande),
        ] {
            let estado = if se_puede { MF_ENABLED } else { MF_GRAYED };
            let _ = EnableMenuItem(menu, orden, MF_BYCOMMAND | estado);
        }
        let elegida = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            None,
            ventana,
            None,
        );
        if elegida.0 != 0 {
            let _ = PostMessageW(
                Some(ventana),
                WM_SYSCOMMAND,
                WPARAM(elegida.0 as usize),
                juntar((x, y)),
            );
        }
    }
}

#[cfg(test)]
#[path = "marco_pruebas.rs"]
mod pruebas;
