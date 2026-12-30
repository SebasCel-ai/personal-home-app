//! El hilo que vigila. Duerme hasta que Windows avisa de un cambio. Mientras un
//! navegador está al frente revisa además una vez por segundo, porque una página
//! puede cambiar de dirección sin cambiar de título.

use std::{
    cell::Cell,
    collections::{HashMap, hash_map::DefaultHasher},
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
    memoria::{Barra, Memoria},
    navegador::{Familia, Lector},
    politica::{Decision, Motivo, Politica},
    ventana::{Area, Ventana, area_a_tapar},
};

const REVISION: Duration = Duration::from_secs(1);
/// Tras un cambio de título la barra tarda un poco en ponerse al día.
const REVISION_CORTA: Duration = Duration::from_millis(120);
/// Windows avisa del cambio de ventana un instante antes de que se pueda
/// consultar, así que durante este tiempo se vuelve a mirar.
const CAMBIO_DE_VENTANA: Duration = Duration::from_millis(600);
/// Sin navegador al frente, por si se perdió un aviso.
const REVISION_DE_RESPALDO: Duration = Duration::from_secs(3);
/// Una ventana recién abierta tarda en tener barra. Antes de esto no se avisa y
/// se conserva el último sitio leído.
const PACIENCIA: Duration = Duration::from_secs(4);
/// Cuando no hay barra, buscarla recorre la ventana entera: se hace menos.
const REVISION_SIN_BARRA: Duration = Duration::from_secs(5);
const INACTIVIDAD_MAXIMA: Duration = Duration::from_secs(120);

/// Limita la vigilancia a un proceso, para probar sin mirar otros navegadores.
const VARIABLE_DE_PRUEBA: &str = "MOON_NAVEGADOR_PID";

const MENSAJE_REVISAR: u32 = WM_APP + 1;

/// Lo que hay que tapar ahora.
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
    pub cubierta: Option<Cubierta>,
    pub salud: Salud,
}

#[derive(Default)]
struct Compartido {
    politica: Politica,
    medicion: Medicion,
    /// Cupo entregado a la app que la política vigente aún no incluye.
    cupo_en_camino: u32,
    estado: Estado,
    /// La ventana con la que la app tapa el sitio.
    ventana_cubierta: Option<Ventana>,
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
        let compartido = Compartida::default();
        let (listo, espera) = mpsc::channel();
        let suyo = compartido.clone();
        let union =
            thread::Builder::new()
                .name("guardian".into())
                .spawn(move || match Vigia::nuevo(suyo, Box::new(aviso)) {
                    Ok(mut vigia) => {
                        let _ = listo.send(Ok(unsafe { GetCurrentThreadId() }));
                        vigia.vigilar();
                    }
                    Err(error) => {
                        let _ = listo.send(Err(error));
                    }
                })?;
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

    /// Con esta ventana al frente se sigue vigilando el navegador que tapa.
    pub fn registrar_cubierta(&self, ventana: Ventana) {
        tomar(&self.compartido).ventana_cubierta = Some(ventana);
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
    /// El navegador vigilado, para descartar avisos de otras ventanas.
    static VIGILADA: Cell<isize> = const { Cell::new(0) };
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
    let vigilada = objeto == OBJID_WINDOW.0 && ventana.0 as isize == VIGILADA.get();
    if evento == EVENT_SYSTEM_FOREGROUND {
        OTRA_AL_FRENTE.set(true);
    }
    if evento == EVENT_SYSTEM_FOREGROUND || vigilada {
        PENDIENTE.set(true);
    }
}

fn escuchar(desde: u32, hasta: u32, proceso: u32) -> HWINEVENTHOOK {
    let opciones = WINEVENT_OUTOFCONTEXT;
    unsafe { SetWinEventHook(desde, hasta, None, Some(al_ocurrir), proceso, 0, opciones) }
}

/// El navegador al frente.
struct Objetivo {
    ventana: Ventana,
    familia: Familia,
    avisos: HWINEVENTHOOK,
    sin_barra_desde: Option<Instant>,
    proxima_busqueda: Instant,
}

impl Drop for Objetivo {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.avisos) };
    }
}

struct Vigia {
    compartido: Compartida,
    aviso: Box<dyn Fn()>,
    lector: Lector,
    memorias: HashMap<Ventana, Memoria>,
    objetivo: Option<Objetivo>,
    cambio_de_ventana: Instant,
    solo_proceso: Option<u32>,
    _frente: HWINEVENTHOOK,
}

impl Vigia {
    fn nuevo(compartido: Compartida, aviso: Box<dyn Fn()>) -> windows::core::Result<Self> {
        unsafe {
            // Para que las medidas sean píxeles reales en cualquier monitor.
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        let frente = escuchar(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0);
        if frente.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self {
            compartido,
            aviso,
            lector: Lector::nuevo()?,
            memorias: HashMap::new(),
            objetivo: None,
            cambio_de_ventana: Instant::now(),
            // Un valor ilegible no vigila nada, en vez de vigilarlo todo.
            solo_proceso: std::env::var(VARIABLE_DE_PRUEBA)
                .ok()
                .map(|pid| pid.trim().parse().unwrap_or(0)),
            _frente: frente,
        })
    }

    fn vigilar(&mut self) {
        loop {
            let espera = self.revisar();
            let desde = Instant::now();
            loop {
                let milis = espera.saturating_sub(desde.elapsed()).as_millis() as u32;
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

    /// Mira qué hay al frente y publica lo que cambió. Devuelve cuándo volver a
    /// mirar aunque nadie avise.
    fn revisar(&mut self) -> Duration {
        let ahora = Instant::now();
        let momento = Momento::ahora();
        if OTRA_AL_FRENTE.take() {
            self.cambio_de_ventana = ahora;
        }
        let recien_cambiada = ahora - self.cambio_de_ventana < CAMBIO_DE_VENTANA;
        self.enfocar(ahora);

        let Some(objetivo) = &mut self.objetivo else {
            self.publicar(None, None, None, &momento, ahora);
            return if recien_cambiada {
                REVISION_CORTA
            } else {
                REVISION_DE_RESPALDO
            };
        };
        let ventana = objetivo.ventana;
        let memoria = self.memorias.entry(ventana).or_default();
        let mut huella = DefaultHasher::new();
        ventana.titulo().hash(&mut huella);
        let titulo_nuevo = memoria.titulo(huella.finish(), ahora);
        let espera = if recien_cambiada || memoria.acomodando(ahora) {
            REVISION_CORTA
        } else {
            REVISION
        };

        let lectura = if titulo_nuevo || ahora >= objetivo.proxima_busqueda {
            self.lector.leer(ventana, objetivo.familia)
        } else {
            None
        };
        let (salud, conservar) = if lectura.is_some() {
            objetivo.sin_barra_desde = None;
            (Some(Salud::Activo), false)
        } else if ventana.pantalla_completa() {
            (None, true)
        } else {
            let desde = *objetivo.sin_barra_desde.get_or_insert(ahora);
            let agotada = ahora - desde >= PACIENCIA;
            if agotada && ahora >= objetivo.proxima_busqueda {
                objetivo.proxima_busqueda = ahora + REVISION_SIN_BARRA;
            }
            (agotada.then_some(Salud::SinBarra), !agotada)
        };

        let mut privada = true;
        let (mut area_barra, mut area_pagina) = (None, None);
        let dominio = match lectura {
            Some(lectura) => {
                privada = lectura.privada;
                area_barra = lectura.area_barra;
                area_pagina = lectura.area_pagina;
                memoria.leer(&lectura.barra, ahora)
            }
            None if conservar => memoria.leer(&Barra::Oculta, ahora),
            None => None,
        };

        let actual = dominio.map(|dominio| {
            let area = area_a_tapar(ventana.cliente(), area_barra, area_pagina);
            (dominio.to_owned(), privada, area)
        });
        self.publicar(Some(ventana), actual, salud, &momento, ahora);
        espera
    }

    /// Actualiza `objetivo` según la ventana que está al frente.
    fn enfocar(&mut self, ahora: Instant) {
        let cubierta = tomar(&self.compartido).ventana_cubierta;
        let frente = Ventana::al_frente();
        if frente.is_some() && frente == cubierta {
            // La persona usa nuestra ventana: debajo sigue el mismo navegador.
            if self
                .objetivo
                .as_ref()
                .is_some_and(|o| o.ventana.a_la_vista())
            {
                return;
            }
        }
        let ventana = frente
            .map(Ventana::principal)
            .filter(|v| v.a_la_vista() && self.solo_proceso.is_none_or(|pid| v.proceso() == pid));
        if ventana.is_some() && self.objetivo.as_ref().map(|o| o.ventana) == ventana {
            return;
        }
        self.memorias.retain(|v, _| v.existe());
        self.objetivo = ventana.and_then(|ventana| {
            let familia = Familia::de(ventana)?;
            Some(Objetivo {
                ventana,
                familia,
                // Posición y título, que son avisos contiguos.
                avisos: escuchar(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_NAMECHANGE,
                    ventana.proceso(),
                ),
                sin_barra_desde: None,
                proxima_busqueda: ahora,
            })
        });
        VIGILADA.set(self.objetivo.as_ref().map_or(0, |o| o.ventana.0));
    }

    fn publicar(
        &self,
        navegador: Option<Ventana>,
        actual: Option<(String, bool, Area)>,
        salud: Option<Salud>,
        momento: &Momento,
        ahora: Instant,
    ) {
        let mut compartido = tomar(&self.compartido);
        let dia = momento.dia;
        // Primero se cierra lo medido hasta ahora: puede agotar el cupo.
        compartido.medicion.avanzar(None, dia, ahora);
        let sin_contar = compartido.medicion.cupo_sin_entregar(dia) + compartido.cupo_en_camino;

        let mut cubierta = None;
        if let (Some(navegador), Some((dominio, privada, area))) = (navegador, actual) {
            match compartido
                .politica
                .decidir(&dominio, privada, sin_contar, momento.hora)
            {
                Decision::Cerrado { sitio, motivo } => {
                    cubierta = Some(Cubierta {
                        navegador,
                        area,
                        sitio,
                        motivo,
                    });
                }
                decision => {
                    if !privada && en_uso(inactividad(), pantalla_encendida_a_pedido) {
                        let con_cupo = decision == Decision::ConCupo;
                        let sitio = Sitio { dominio, con_cupo };
                        compartido.medicion.avanzar(Some(sitio), dia, ahora);
                    }
                }
            }
        }

        let estado = Estado {
            salud: salud.unwrap_or(compartido.estado.salud),
            cubierta,
        };
        // El navegador pudo pasar por encima de nuestra ventana.
        let destapado = match (&estado.cubierta, compartido.ventana_cubierta) {
            (Some(c), Some(ventana)) => !ventana.encima_de(c.navegador),
            _ => false,
        };
        let cambio = compartido.estado != estado;
        compartido.estado = estado;
        drop(compartido);
        if cambio || destapado {
            (self.aviso)();
        }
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
