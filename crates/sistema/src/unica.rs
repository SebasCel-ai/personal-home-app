//! Una sola Moon a la vez por base de datos. La segunda le pide a la primera que
//! se muestre, y termina.

use std::{
    ffi::OsString,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    thread::JoinHandle,
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED_0, WAIT_EVENT, WAIT_OBJECT_0},
        System::Threading::{
            CreateEventW, CreateMutexW, INFINITE, ReleaseMutex, ResetEvent, SetEvent,
            WaitForMultipleObjects, WaitForSingleObject,
        },
        UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
    },
    core::{HSTRING, Result},
};

/// Lo que la segunda espera a que la primera responda.
const ESPERA_MS: u32 = 5000;

struct Objeto(HANDLE);

// Los objetos de Windows se pueden usar desde cualquier hilo.
unsafe impl Send for Objeto {}

impl Drop for Objeto {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Objeto {
    fn senal(nombre: &str) -> Result<Self> {
        unsafe { CreateEventW(None, false, false, &HSTRING::from(nombre)) }.map(Self)
    }

    fn avisar(&self) {
        let _ = unsafe { SetEvent(self.0) };
    }
}

/// Mientras exista, esta es la única. Se suelta en el hilo que la tomó.
pub struct Unica {
    turno: Objeto,
    nombre: String,
    fin: Option<(Objeto, JoinHandle<()>)>,
}

impl Unica {
    /// `None` si ya había otra con esa base. Con `mostrar` se le pide que se
    /// muestre.
    pub fn tomar(base: &Path, mostrar: bool) -> Result<Option<Self>> {
        let nombre = nombre(base);
        let turno = unsafe { CreateMutexW(None, false, &HSTRING::from(&nombre)) }.map(Objeto)?;
        let nuestra = |espera: WAIT_EVENT, cual: u32| {
            // «Abandonada» es que la otra terminó de golpe.
            espera.0 == WAIT_OBJECT_0.0 + cual || espera.0 == WAIT_ABANDONED_0.0 + cual
        };
        let mut es = nuestra(unsafe { WaitForSingleObject(turno.0, 0) }, 0);
        if !es && mostrar {
            let abrir = Objeto::senal(&format!("{nombre}-abrir"))?;
            let recibido = Objeto::senal(&format!("{nombre}-recibido"))?;
            unsafe {
                let _ = ResetEvent(recibido.0);
                // Solo quien acaba de abrir la persona puede ceder el frente.
                let _ = AllowSetForegroundWindow(ASFW_ANY);
            }
            abrir.avisar();
            // Si la otra se estaba cerrando, esta ocupa su lugar.
            let esperas = [recibido.0, turno.0];
            let espera = unsafe { WaitForMultipleObjects(&esperas, false, ESPERA_MS) };
            es = nuestra(espera, 1);
            if es {
                let _ = unsafe { ResetEvent(abrir.0) };
            }
        }
        Ok(es.then_some(Self {
            turno,
            nombre,
            fin: None,
        }))
    }

    /// Llama a `mostrar` desde otro hilo cada vez que se vuelve a abrir Moon.
    /// Devuelve si se pudo atender.
    pub fn atender(&mut self, mostrar: impl Fn() -> bool + Send + 'static) -> Result<()> {
        let abrir = Objeto::senal(&format!("{}-abrir", self.nombre))?;
        let recibido = Objeto::senal(&format!("{}-recibido", self.nombre))?;
        let fin = Objeto(unsafe { CreateEventW(None, false, false, None) }?);
        // Vive en `self.fin` hasta después de unir el hilo.
        let suyo = fin.0.0 as isize;
        let hilo = std::thread::spawn(move || {
            // Enteros: por partes, el número suelto no podría cambiar de hilo.
            let (abrir, recibido) = (abrir, recibido);
            let esperas = [HANDLE(suyo as _), abrir.0];
            loop {
                let espera = unsafe { WaitForMultipleObjects(&esperas, false, INFINITE) };
                if espera.0 != WAIT_OBJECT_0.0 + 1 {
                    return;
                }
                if mostrar() {
                    recibido.avisar();
                }
            }
        });
        self.fin = Some((fin, hilo));
        Ok(())
    }
}

impl Drop for Unica {
    fn drop(&mut self) {
        if let Some((fin, hilo)) = self.fin.take() {
            fin.avisar();
            let _ = hilo.join();
        }
        let _ = unsafe { ReleaseMutex(self.turno.0) };
    }
}

/// Igual para dos formas de escribir la misma ruta. Solo vale en la sesión del
/// usuario, así que dos personas del mismo equipo no se estorban.
fn nombre(base: &Path) -> String {
    let mut huella = DefaultHasher::new();
    completa(base).to_ascii_lowercase().hash(&mut huella);
    format!(r"Local\Moon-{:016x}", huella.finish())
}

/// La base puede no existir todavía; su carpeta sí.
fn completa(base: &Path) -> OsString {
    let entera = |ruta: &Path| ruta.canonicalize().ok();
    let por_carpeta = || -> Option<PathBuf> {
        let absoluta = std::path::absolute(base).ok()?;
        Some(entera(absoluta.parent()?)?.join(absoluta.file_name()?))
    };
    // Primero por la carpeta: así da lo mismo antes y después de crearla.
    por_carpeta()
        .unwrap_or_else(|| base.to_path_buf())
        .into_os_string()
}

#[cfg(test)]
mod pruebas {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
        time::{Duration, Instant},
    };

    use super::*;

    fn base(nombre: &str) -> PathBuf {
        std::env::temp_dir().join(format!("moon-{nombre}-{}.db", std::process::id()))
    }

    /// Como otra copia de la app: el turno es de cada hilo.
    fn otra(base: &Path, mostrar: bool) -> bool {
        let base = base.to_path_buf();
        let hilo = thread::spawn(move || Unica::tomar(&base, mostrar).unwrap().is_some());
        hilo.join().unwrap()
    }

    #[test]
    fn la_segunda_muestra_a_la_primera() {
        let ruta = base("segunda");
        let mut una = Unica::tomar(&ruta, true).unwrap().unwrap();
        let veces = Arc::new(AtomicUsize::new(0));
        let v = veces.clone();
        una.atender(move || {
            v.fetch_add(1, Ordering::SeqCst);
            true
        })
        .unwrap();
        assert!(!otra(&ruta, true));
        assert!(!otra(&ruta, true));
        assert_eq!(veces.load(Ordering::SeqCst), 2);
        // Al arrancar con Windows no hay que mostrar nada.
        assert!(!otra(&ruta, false));
        assert_eq!(veces.load(Ordering::SeqCst), 2);
        // Otra base es otra Moon.
        assert!(otra(&base("distinta"), true));

        drop(una);
        assert!(otra(&ruta, true));
    }

    #[test]
    fn si_la_primera_se_estaba_cerrando_la_segunda_sigue() {
        let ruta = base("cerrando");
        let una = Unica::tomar(&ruta, true).unwrap().unwrap();
        let r = ruta.clone();
        let segunda = thread::spawn(move || {
            let desde = Instant::now();
            let sigue = Unica::tomar(&r, true).unwrap().is_some();
            (sigue, desde.elapsed())
        });
        thread::sleep(Duration::from_millis(200));
        drop(una);
        let (sigue, tardo) = segunda.join().unwrap();
        assert!(sigue && tardo < Duration::from_secs(2), "{tardo:?}");
    }

    #[test]
    fn la_misma_base_escrita_de_otra_forma_es_la_misma() {
        let ruta = base("Forma");
        let texto = ruta.to_str().unwrap().to_uppercase().replace('\\', "/");
        assert_eq!(nombre(&ruta), nombre(Path::new(&texto)));
        std::fs::write(&ruta, "").unwrap();
        assert_eq!(nombre(&ruta), nombre(Path::new(&texto)));
        std::fs::remove_file(&ruta).unwrap();
    }
}
