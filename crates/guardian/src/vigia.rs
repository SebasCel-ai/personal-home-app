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
    Foundation::{HWND, LPARAM, WPARAM},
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
    medicion::{Medicion, Sitio},
    navegador::{Familia, Lector},
    politica::{Decision, Motivo, Politica},
    ventana::{Area, Ventana},
    vigilada::{Aspecto, REVISION, REVISION_CORTA, Vigilada},
};

/// Windows avisa del cambio de ventana un instante antes de que se pueda
/// consultar, así que durante este tiempo se vuelve a mirar.
const CAMBIO_DE_VENTANA: Duration = Duration::from_millis(600);
/// Cada cuánto se buscan ventanas nuevas, por si se perdió un aviso.
const RECUENTO: Duration = Duration::from_secs(3);
const INACTIVIDAD_MAXIMA: Duration = Duration::from_secs(120);

/// Limita la vigilancia a un proceso, para probar sin mirar otros navegadores.
const VARIABLE_DE_PRUEBA: &str = "MOON_NAVEGADOR_PID";

const MENSAJE_REVISAR: u32 = WM_APP + 1;

/// Una página que hay que tapar ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cubierta {
    pub navegador: Ventana,
    pub area: Area,
    pub sitio: String,
    pub motivo: Motivo,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Salud {
    #[default]
    Activo,
    /// En el último navegador al frente no se encontró la barra.
    SinBarra,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estado {
    /// Una por ventana del navegador.
    pub cubiertas: Vec<Cubierta>,
    pub salud: Salud,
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

/// Lo que cambia en las pruebas.
pub(crate) struct Opciones {
    /// Vigila solo ese proceso, aunque su programa no sea un navegador.
    pub solo_proceso: Option<u32>,
    pub al_frente: Box<dyn Fn() -> Option<Ventana> + Send>,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            // Un valor ilegible no vigila nada, en vez de vigilarlo todo.
            solo_proceso: std::env::var(VARIABLE_DE_PRUEBA)
                .ok()
                .map(|pid| pid.trim().parse().unwrap_or(0)),
            al_frente: Box::new(Ventana::al_frente),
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
    /// Posición y título de cada proceso con ventanas vigiladas.
    escuchas: HashMap<u32, Escucha>,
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
                let falta = espera.saturating_sub(desde.elapsed());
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
                if PENDIENTE.take() || desde.elapsed() >= espera {
                    break;
                }
            }
        }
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
        self.publicar(frente, salud, &Momento::ahora(), ahora);
        proxima.saturating_duration_since(Instant::now())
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
                // Son avisos contiguos.
                Escucha::nueva(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_NAMECHANGE,
                    proceso,
                )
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
        let sin_contar = compartido.medicion.cupo_sin_entregar(dia) + compartido.cupo_en_camino;

        let mut cubiertas = Vec::new();
        let mut en_curso = None;
        for vigilada in self.ventanas.iter().filter(|v| v.a_la_vista) {
            let Some((dominio, privada)) = vigilada.sitio() else {
                continue;
            };
            match compartido
                .politica
                .decidir(dominio, privada, sin_contar, momento.hora)
            {
                Decision::Cerrado { sitio, motivo } => cubiertas.push(Cubierta {
                    navegador: vigilada.ventana,
                    area: vigilada.area(),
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
            salud: salud.unwrap_or(compartido.estado.salud),
            cubiertas,
        };
        // El navegador pudo pasar por encima de nuestra ventana.
        let destapado = estado.cubiertas.iter().any(|c| {
            let tapas = &compartido.tapas;
            !tapas.iter().any(|tapa| tapa.pegada_a(c.navegador))
        });
        let cambio = compartido.estado != estado;
        compartido.estado = estado;
        drop(compartido);
        if cambio || destapado {
            (self.aviso)();
        }
    }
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
