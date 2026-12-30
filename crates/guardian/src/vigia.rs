//! El hilo que vigila las ventanas del navegador que están a la vista. Duerme
//! hasta que Windows avisa de un cambio o toca volver a mirar una.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    io,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use nucleo::Momento;
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    System::{
        Com::{COINIT_MULTITHREADED, CoInitializeEx},
        Power::{CallNtPowerInformation, ES_DISPLAY_REQUIRED, SystemExecutionState},
        SystemInformation::GetTickCount,
        Threading::GetCurrentThreadId,
    },
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::*,
    },
};

use crate::{
    Uso,
    barras::Huecos,
    medicion::{Medicion, Sitio},
    navegador::{Familia, Lector},
    politica::{Decision, Motivo, Politica},
    sonido,
    ventana::{Area, Ventana},
    vigilada::{Aspecto, REVISION, REVISION_CORTA, Vigilada},
};

/// Windows avisa del cambio de ventana un instante antes de que se pueda
/// consultar, así que durante este tiempo se vuelve a mirar.
const CAMBIO_DE_VENTANA: Duration = Duration::from_millis(600);
/// Cada cuánto se buscan ventanas nuevas, por si se perdió un aviso.
const RECUENTO: Duration = Duration::from_secs(3);
/// Con algo tapado, cada cuánto se mira si el ratón va hacia una barra.
/// Preguntar dónde está no cuesta nada.
const RATON: Duration = Duration::from_millis(30);
const INACTIVIDAD_MAXIMA: Duration = Duration::from_secs(120);

/// Limita la vigilancia a un proceso, para probar sin mirar otros navegadores.
const VARIABLE_DE_PRUEBA: &str = "MOON_NAVEGADOR_PID";

const MENSAJE_REVISAR: u32 = WM_APP + 1;

/// Una página que hay que tapar ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cubierta {
    pub navegador: Ventana,
    pub area: Area,
    /// Por dónde se ven y se usan las barras que están sobre la página.
    pub huecos: Huecos,
    pub sitio: String,
    pub motivo: Motivo,
}

/// Si se encontró la barra de una ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Salud {
    Activo,
    SinBarra,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estado {
    /// Una por ventana del navegador.
    pub cubiertas: Vec<Cubierta>,
    /// El último navegador al frente, si no se le encontró la barra: ahí no se
    /// bloquea nada.
    pub sin_barra: Option<Ventana>,
}

impl Estado {
    fn tapa(&self, navegador: Ventana, sitio: &str) -> bool {
        let suya = |c: &Cubierta| c.navegador == navegador && c.sitio == sitio;
        self.cubiertas.iter().any(suya)
    }
}

#[derive(Default)]
struct Compartido {
    politica: Politica,
    medicion: Medicion,
    /// Cupo entregado a la app que la política vigente aún no incluye.
    cupo_en_camino: u32,
    estado: Estado,
    /// Las ventanas con las que la app tapa los sitios.
    tapas: Vec<Ventana>,
}

impl Compartido {
    fn decidir(&self, dominio: &str, privada: bool, momento: &Momento) -> Decision {
        let sin_contar = self.medicion.cupo_sin_entregar(momento.dia) + self.cupo_en_camino;
        self.politica
            .decidir(dominio, privada, sin_contar, momento.hora)
    }
}

type Compartida = Arc<Mutex<Compartido>>;

fn tomar(compartido: &Compartida) -> MutexGuard<'_, Compartido> {
    compartido.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Mantiene viva la vigilancia; al soltarlo, termina.
pub struct Guardian {
    compartido: Compartida,
    hilo: u32,
    union: Option<JoinHandle<()>>,
}

impl Guardian {
    /// `aviso` se llama desde otro hilo cada vez que cambia [`Self::estado`] o
    /// hay que volver a colocar la ventana.
    pub fn iniciar(aviso: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::con(Opciones::default(), aviso)
    }

    pub(crate) fn con(opciones: Opciones, aviso: impl Fn() + Send + 'static) -> io::Result<Self> {
        let compartido = Compartida::default();
        let (listo, espera) = mpsc::channel();
        let suyo = compartido.clone();
        let union =
            thread::Builder::new()
                .name("guardian".into())
                .spawn(
                    move || match Vigia::nuevo(suyo, Box::new(aviso), opciones) {
                        Ok(mut vigia) => {
                            let _ = listo.send(Ok(unsafe { GetCurrentThreadId() }));
                            vigia.vigilar();
                        }
                        Err(error) => {
                            let _ = listo.send(Err(error));
                        }
                    },
                )?;
        let hilo = espera
            .recv()
            .map_err(io::Error::other)?
            .map_err(io::Error::other)?;
        Ok(Self {
            compartido,
            hilo,
            union: Some(union),
        })
    }

    /// Reemplaza la política. Repetirla con la misma no cambia nada.
    pub fn aplicar(&self, politica: Politica) {
        let mut compartido = tomar(&self.compartido);
        compartido.cupo_en_camino = 0;
        if compartido.politica != politica {
            compartido.politica = politica;
            drop(compartido);
            self.avisar(MENSAJE_REVISAR);
        }
    }

    /// Lo medido desde la última llamada. Después hay que llamar a
    /// [`Self::aplicar`] con una política que ya lo cuente.
    pub fn tomar(&self) -> Vec<Uso> {
        let mut compartido = tomar(&self.compartido);
        let usos = compartido.medicion.tomar();
        compartido.cupo_en_camino += usos
            .iter()
            .filter(|uso| uso.con_cupo)
            .map(|uso| uso.segundos)
            .sum::<u32>();
        usos
    }

    pub fn estado(&self) -> Estado {
        tomar(&self.compartido).estado.clone()
    }

    /// La app tapa sitios con esta ventana. Si otra la separa del navegador, se
    /// avisa para volver a colocarla.
    pub fn registrar_tapa(&self, ventana: Ventana) {
        tomar(&self.compartido).tapas.push(ventana);
    }

    fn avisar(&self, mensaje: u32) {
        let _ = unsafe { PostThreadMessageW(self.hilo, mensaje, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for Guardian {
    fn drop(&mut self) {
        self.avisar(WM_QUIT);
        if let Some(union) = self.union.take() {
            let _ = union.join();
        }
    }
}

thread_local! {
    /// Las ventanas del navegador, para descartar avisos de las demás.
    static VIGILADAS: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) };
    static PENDIENTE: Cell<bool> = const { Cell::new(false) };
    /// Llegó un aviso de cambio de ventana al frente.
    static OTRA_AL_FRENTE: Cell<bool> = const { Cell::new(true) };
    /// Hay algo tapado: interesan los cambios de foco dentro del navegador.
    static HAY_TAPADAS: Cell<bool> = const { Cell::new(false) };
    /// Con el teclado se puede hacer salir una barra, como con Ctrl+L.
    static OTRO_FOCO: Cell<bool> = const { Cell::new(false) };
}

/// Solo anota que hay algo que revisar; el trabajo se hace en `vigilar`.
unsafe extern "system" fn al_ocurrir(
    _: HWINEVENTHOOK,
    evento: u32,
    ventana: HWND,
    objeto: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if evento == EVENT_SYSTEM_FOREGROUND {
        OTRA_AL_FRENTE.set(true);
        PENDIENTE.set(true);
    } else if evento == EVENT_OBJECT_FOCUS {
        if HAY_TAPADAS.get() {
            OTRO_FOCO.set(true);
            PENDIENTE.set(true);
        }
    } else if objeto == OBJID_WINDOW.0
        && VIGILADAS.with_borrow(|v| v.contains(&(ventana.0 as isize)))
    {
        PENDIENTE.set(true);
    }
}

/// Deja de escuchar al soltarla.
struct Escucha(HWINEVENTHOOK);

impl Escucha {
    fn nueva(desde: u32, hasta: u32, proceso: u32) -> Self {
        let opciones = WINEVENT_OUTOFCONTEXT;
        Self(unsafe { SetWinEventHook(desde, hasta, None, Some(al_ocurrir), proceso, 0, opciones) })
    }
}

impl Drop for Escucha {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

pub(crate) type SigueTapado = Box<dyn Fn() -> bool + Send>;

/// Lo que cambia en las pruebas.
pub(crate) struct Opciones {
    /// Vigila solo ese proceso, aunque su programa no sea un navegador.
    pub solo_proceso: Option<u32>,
    pub al_frente: Box<dyn Fn() -> Option<Ventana> + Send>,
    pub raton: Box<dyn Fn() -> Option<(i32, i32)> + Send>,
    /// Se tapó un sitio en ese navegador. Lo segundo dice si sigue tapado.
    pub al_tapar: Box<dyn Fn(Ventana, SigueTapado) + Send>,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            // Un valor ilegible no vigila nada, en vez de vigilarlo todo.
            solo_proceso: std::env::var(VARIABLE_DE_PRUEBA)
                .ok()
                .map(|pid| pid.trim().parse().unwrap_or(0)),
            al_frente: Box::new(Ventana::al_frente),
            raton: Box::new(donde_esta_el_raton),
            al_tapar: Box::new(sonido::pausar),
        }
    }
}

struct Vigia {
    compartido: Compartida,
    aviso: Box<dyn Fn()>,
    opciones: Opciones,
    lector: Lector,
    ventanas: Vec<Vigilada>,
    /// Se parecen a un navegador pero son de otra app.
    ajenas: HashSet<Ventana>,
    /// Posición, título y foco de cada proceso con ventanas vigiladas.
    escuchas: HashMap<u32, [Escucha; 2]>,
    raton: Option<(i32, i32)>,
    cambio_de_ventana: Instant,
    proximo_recuento: Instant,
    _frente: Escucha,
}

impl Vigia {
    fn nuevo(
        compartido: Compartida,
        aviso: Box<dyn Fn()>,
        opciones: Opciones,
    ) -> windows::core::Result<Self> {
        unsafe {
            // Para que las medidas sean píxeles reales en cualquier monitor.
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        let frente = Escucha::nueva(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0);
        if frente.0.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self {
            compartido,
            aviso,
            opciones,
            lector: Lector::nuevo()?,
            ventanas: Vec::new(),
            ajenas: HashSet::new(),
            escuchas: HashMap::new(),
            raton: None,
            cambio_de_ventana: Instant::now(),
            proximo_recuento: Instant::now(),
            _frente: frente,
        })
    }

    fn vigilar(&mut self) {
        loop {
            let espera = self.revisar();
            let desde = Instant::now();
            loop {
                let mut falta = espera.saturating_sub(desde.elapsed());
                if HAY_TAPADAS.get() {
                    falta = falta.min(RATON);
                }
                // Hacia arriba, para no despertar un instante antes de tiempo.
                let milis = falta.as_micros().div_ceil(1000) as u32;
                unsafe {
                    MsgWaitForMultipleObjectsEx(None, milis, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                };
                let mut mensaje = MSG::default();
                while unsafe { PeekMessageW(&mut mensaje, None, 0, 0, PM_REMOVE) }.as_bool() {
                    match mensaje.message {
                        WM_QUIT => return,
                        MENSAJE_REVISAR => PENDIENTE.set(true),
                        _ => unsafe {
                            DispatchMessageW(&mensaje);
                        },
                    }
                }
                if HAY_TAPADAS.get() && self.raton_llega() {
                    break;
                }
                if PENDIENTE.take() || desde.elapsed() >= espera {
                    break;
                }
            }
        }
    }

    /// El ratón se movió cerca de las barras de una ventana tapada.
    fn raton_llega(&mut self) -> bool {
        let raton = (self.opciones.raton)();
        if raton == self.raton {
            return false;
        }
        self.raton = raton;
        let Some(raton) = raton else { return false };
        let ahora = Instant::now();
        let mut llega = false;
        for vigilada in self.ventanas.iter_mut().filter(|v| v.tapada) {
            if vigilada.a_la_vista && vigilada.raton_cerca(raton) {
                vigilada.atender_barras(ahora);
                llega = true;
            }
        }
        llega
    }

    /// Mira las ventanas del navegador y publica lo que cambió. Devuelve cuándo
    /// volver a mirar aunque nadie avise.
    fn revisar(&mut self) -> Duration {
        let ahora = Instant::now();
        if OTRA_AL_FRENTE.take() {
            self.cambio_de_ventana = ahora;
        }
        let recien = ahora - self.cambio_de_ventana < CAMBIO_DE_VENTANA;
        if recien || ahora >= self.proximo_recuento {
            self.contar(ahora);
            self.proximo_recuento = ahora + RECUENTO;
        }

        let frente = (self.opciones.al_frente)().map(Ventana::principal);
        let mut salud = None;
        let mut proxima = if recien {
            ahora + REVISION_CORTA
        } else {
            self.proximo_recuento
        };
        for vigilada in &mut self.ventanas {
            let ventana = vigilada.ventana;
            vigilada.a_la_vista = ventana.a_la_vista();
            if !vigilada.a_la_vista {
                continue;
            }
            let al_frente = frente == Some(ventana);
            let familia = vigilada.familia;
            let leido = vigilada.mirar(aspecto(ventana), al_frente, recien, ahora, || {
                self.lector.leer(ventana, familia)
            });
            if al_frente {
                salud = leido;
                // El tiempo se mide y se compara con la hora cada segundo.
                proxima = proxima.min(ahora + REVISION);
            }
            proxima = proxima.min(vigilada.proxima());
        }
        let momento = Momento::ahora();
        proxima = proxima.min(self.mirar_barras(&momento, ahora));
        self.publicar(frente, salud, &momento, ahora);
        proxima.saturating_duration_since(Instant::now())
    }

    /// Mira las barras de las ventanas que toca tapar. Va aparte de `publicar`
    /// para no hacer esperar a la app mientras el navegador contesta.
    fn mirar_barras(&mut self, momento: &Momento, ahora: Instant) -> Instant {
        let mut proxima = ahora + RECUENTO;
        {
            let compartido = tomar(&self.compartido);
            for vigilada in &mut self.ventanas {
                let decision = vigilada.sitio().filter(|_| vigilada.a_la_vista);
                let tapada = decision.is_some_and(|(dominio, privada)| {
                    matches!(
                        compartido.decidir(dominio, privada, momento),
                        Decision::Cerrado { .. }
                    )
                });
                if tapada && !vigilada.tapada {
                    vigilada.atender_barras(ahora);
                }
                vigilada.tapada = tapada;
            }
        }
        let otro_foco = OTRO_FOCO.take();
        for vigilada in self.ventanas.iter_mut().filter(|v| v.tapada) {
            if otro_foco {
                vigilada.atender_barras(ahora);
            }
            let ventana = vigilada.ventana;
            let suya = vigilada.mirar_barras(ahora, self.raton, || self.lector.piezas(ventana));
            proxima = proxima.min(suya);
        }
        HAY_TAPADAS.set(self.ventanas.iter().any(|v| v.tapada));
        proxima
    }

    /// Busca las ventanas de navegador que se abrieron o se cerraron.
    fn contar(&mut self, ahora: Instant) {
        self.ventanas.retain(|v| v.ventana.existe());
        self.ajenas.retain(|v| v.existe());
        let solo = self.opciones.solo_proceso;
        for ventana in Ventana::todas() {
            let conocida = self.ajenas.contains(&ventana)
                || self.ventanas.iter().any(|v| v.ventana == ventana);
            // Las que dependen de otra son sus menús y diálogos.
            if conocida
                || solo.is_some_and(|pid| ventana.proceso() != pid)
                || !ventana.a_la_vista()
                || ventana.principal() != ventana
            {
                continue;
            }
            match Familia::de(ventana, solo.is_some()) {
                Some(familia) => {
                    let nueva = Vigilada::nueva(ventana, familia, ahora);
                    self.ventanas.push(nueva);
                }
                None => {
                    self.ajenas.insert(ventana);
                }
            }
        }

        let procesos: HashSet<u32> = self.ventanas.iter().map(|v| v.ventana.proceso()).collect();
        self.escuchas
            .retain(|proceso, _| procesos.contains(proceso));
        for proceso in procesos {
            self.escuchas.entry(proceso).or_insert_with(|| {
                [
                    // Son avisos contiguos.
                    (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
                    (EVENT_OBJECT_FOCUS, EVENT_OBJECT_FOCUS),
                ]
                .map(|(desde, hasta)| Escucha::nueva(desde, hasta, proceso))
            });
        }
        VIGILADAS.set(self.ventanas.iter().map(|v| v.ventana.0).collect());
    }

    fn publicar(
        &self,
        frente: Option<Ventana>,
        salud: Option<Salud>,
        momento: &Momento,
        ahora: Instant,
    ) {
        let mut compartido = tomar(&self.compartido);
        let dia = momento.dia;
        // Primero se cierra lo medido hasta ahora: puede agotar el cupo.
        compartido.medicion.avanzar(None, dia, ahora);

        let mut cubiertas = Vec::new();
        let mut en_curso = None;
        for vigilada in self.ventanas.iter().filter(|v| v.a_la_vista) {
            let Some((dominio, privada)) = vigilada.sitio() else {
                continue;
            };
            match compartido.decidir(dominio, privada, momento) {
                Decision::Cerrado { sitio, motivo } => cubiertas.push(Cubierta {
                    navegador: vigilada.ventana,
                    area: vigilada.area(),
                    huecos: vigilada.huecos(),
                    sitio,
                    motivo,
                }),
                // Solo cuenta lo que se está mirando.
                decision if frente == Some(vigilada.ventana) && !privada => {
                    en_curso = Some(Sitio {
                        dominio: dominio.to_owned(),
                        con_cupo: decision == Decision::ConCupo,
                    });
                }
                _ => {}
            }
        }
        if en_curso.is_some() && en_uso(inactividad(), pantalla_encendida_a_pedido) {
            compartido.medicion.avanzar(en_curso, dia, ahora);
        }

        let estado = Estado {
            sin_barra: match salud {
                Some(Salud::SinBarra) => frente,
                Some(Salud::Activo) => None,
                None => compartido.estado.sin_barra,
            },
            cubiertas,
        };
        // El navegador pudo pasar por encima de nuestra ventana.
        let destapado = estado.cubiertas.iter().any(|c| {
            let tapas = &compartido.tapas;
            !tapas.iter().any(|tapa| tapa.pegada_a(c.navegador))
        });
        let nuevas: Vec<_> = estado
            .cubiertas
            .iter()
            .filter(|c| !compartido.estado.tapa(c.navegador, &c.sitio))
            .map(|c| (c.navegador, c.sitio.clone()))
            .collect();
        let cambio = compartido.estado != estado;
        compartido.estado = estado;
        drop(compartido);
        for (navegador, sitio) in nuevas {
            let suyo = self.compartido.clone();
            let sigue = move || tomar(&suyo).estado.tapa(navegador, &sitio);
            (self.opciones.al_tapar)(navegador, Box::new(sigue));
        }
        if cambio || destapado {
            (self.aviso)();
        }
    }
}

fn donde_esta_el_raton() -> Option<(i32, i32)> {
    let mut punto = POINT::default();
    unsafe { GetCursorPos(&mut punto) }.ok()?;
    Some((punto.x, punto.y))
}

fn aspecto(ventana: Ventana) -> Aspecto {
    let mut huella = DefaultHasher::new();
    ventana.titulo().hash(&mut huella);
    Aspecto {
        titulo: huella.finish(),
        cliente: ventana.cliente(),
        dpi: ventana.dpi(),
        completa: ventana.pantalla_completa(),
    }
}

/// Sin teclado ni ratón por un rato, solo cuenta si algo mantiene la pantalla
/// encendida, como un video: mirarlo también es usar el sitio.
fn en_uso(inactividad: Duration, pantalla_a_pedido: impl Fn() -> bool) -> bool {
    inactividad < INACTIVIDAD_MAXIMA || pantalla_a_pedido()
}

fn inactividad() -> Duration {
    let mut ultima = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let milis = unsafe {
        if GetLastInputInfo(&mut ultima).as_bool() {
            GetTickCount().wrapping_sub(ultima.dwTime)
        } else {
            0
        }
    };
    Duration::from_millis(milis.into())
}

fn pantalla_encendida_a_pedido() -> bool {
    let mut estado = 0u32;
    let leido = unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            None,
            0,
            Some((&raw mut estado).cast()),
            size_of::<u32>() as u32,
        )
    };
    leido.is_ok() && estado & ES_DISPLAY_REQUIRED.0 != 0
}

#[cfg(test)]
#[path = "vigia_pruebas.rs"]
mod pruebas_completas;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_actividad_solo_cuenta_si_hay_un_video() {
        let minuto = Duration::from_secs(60);
        assert!(en_uso(minuto, || false));
        assert!(!en_uso(minuto * 2, || false));
        assert!(en_uso(minuto * 60, || true));
    }
}
