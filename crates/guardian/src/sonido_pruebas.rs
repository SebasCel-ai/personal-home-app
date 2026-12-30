//! La pausa con el control multimedia de verdad. Dos ventanas ocultas dicen que
//! suenan, sin sonar, por menos de unos segundos. No corre sola porque en ese
//! rato salen en el panel de sonido de Windows, si está abierto.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use windows::{
    Foundation::TypedEventHandler,
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton as Boton,
        SystemMediaTransportControlsButtonPressedEventArgs as Pulsado,
    },
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_ID,
        System::{
            Com::StructuredStorage::PROPVARIANT, WinRT::ISystemMediaTransportControlsInterop,
        },
        UI::{
            Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, factory, w},
};

use super::*;

/// Una app que suena. Cuenta las veces que le piden pausar y las demás.
struct Suena {
    ventana: Ventana,
    controles: SystemMediaTransportControls,
    pausas: Arc<AtomicUsize>,
    otras: Arc<AtomicUsize>,
}

impl Suena {
    fn nueva(id: &str, titulo: &str) -> Self {
        let id = PROPVARIANT::from(id);
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                &HSTRING::from(format!("{titulo} - Helium")),
                WS_POPUP,
                -20_000,
                -20_000,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let datos: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).unwrap();
            datos.SetValue(&PKEY_AppUserModel_ID, &id).unwrap();
            let interop =
                factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
                    .unwrap();
            let controles: SystemMediaTransportControls = interop.GetForWindow(hwnd).unwrap();
            controles.SetIsEnabled(true).unwrap();
            controles.SetIsPauseEnabled(true).unwrap();
            controles.SetIsPlayEnabled(true).unwrap();
            let pausas = Arc::new(AtomicUsize::new(0));
            let otras = Arc::new(AtomicUsize::new(0));
            let (p, o) = (pausas.clone(), otras.clone());
            let al_pulsar = move |c: windows::core::Ref<SystemMediaTransportControls>,
                                  e: windows::core::Ref<Pulsado>| {
                if e.ok()?.Button()? == Boton::Pause {
                    p.fetch_add(1, Ordering::SeqCst);
                    c.ok()?.SetPlaybackStatus(MediaPlaybackStatus::Paused)?;
                } else {
                    o.fetch_add(1, Ordering::SeqCst);
                }
                Ok(())
            };
            controles
                .ButtonPressed(&TypedEventHandler::new(al_pulsar))
                .unwrap();
            let pantalla = controles.DisplayUpdater().unwrap();
            pantalla.SetType(MediaPlaybackType::Music).unwrap();
            let musica = pantalla.MusicProperties().unwrap();
            musica.SetTitle(&HSTRING::from(titulo)).unwrap();
            pantalla.Update().unwrap();
            controles
                .SetPlaybackStatus(MediaPlaybackStatus::Playing)
                .unwrap();
            Self {
                ventana: Ventana(hwnd.0 as isize),
                controles,
                pausas,
                otras,
            }
        }
    }

    fn cuentas(&self) -> [usize; 2] {
        [&self.pausas, &self.otras].map(|c| c.load(Ordering::SeqCst))
    }
}

impl Drop for Suena {
    fn drop(&mut self) {
        let _ = self
            .controles
            .SetPlaybackStatus(MediaPlaybackStatus::Closed);
        let _ = self.controles.SetIsEnabled(false);
        let _ = unsafe { DestroyWindow(self.ventana.hwnd()) };
    }
}

/// Atiende los mensajes de las ventanas mientras tanto.
fn esperar(tope: Duration, cumple: impl Fn() -> bool) -> Option<Duration> {
    let desde = Instant::now();
    let mut mensaje = MSG::default();
    while desde.elapsed() < tope {
        while unsafe { PeekMessageW(&mut mensaje, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&mensaje) };
        }
        if cumple() {
            return Some(desde.elapsed());
        }
        thread::sleep(Duration::from_millis(10));
    }
    None
}

#[test]
#[ignore = "por unos segundos hay dos sesiones de sonido más en el equipo"]
fn pausa_solo_ese_navegador_y_una_vez() {
    let navegador = Suena::nueva("Moon.Prueba.Navegador", "Cómo hacer pan");
    let musica = Suena::nueva("Moon.Prueba.Musica", "Clair de lune");
    esperar(Duration::from_millis(500), || false);

    pausar(navegador.ventana, || true);
    let tardo = esperar(Duration::from_secs(5), || navegador.cuentas() == [1, 0]);
    println!("pausar: {:?}", tardo.expect("nunca pausó"));

    // Ya en pausa no se le pide nada más, y nunca que vuelva a sonar.
    pausar(navegador.ventana, || true);
    esperar(Duration::from_secs(4), || false);
    assert_eq!(navegador.cuentas(), [1, 0]);
    assert_eq!(musica.cuentas(), [0, 0]);
}
