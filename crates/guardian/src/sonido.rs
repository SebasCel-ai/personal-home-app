//! Pausa lo que suena en el navegador al tapar un sitio, con el control
//! multimedia de Windows, el mismo de las teclas de pausa.
//!
//! Windows dice de qué programa es cada sesión de sonido con el identificador
//! que ese programa pone también en sus ventanas. Así se distingue a Helium de
//! Chrome, aunque los dos se llamen `chrome.exe`, y no se toca otra app. Solo se
//! pausa lo que está sonando; nunca se pone nada a sonar.

use std::{
    thread,
    time::{Duration, Instant},
};

use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Sesion,
        GlobalSystemMediaTransportControlsSessionManager as Sesiones,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Marcha,
    },
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    core::Result,
};

use crate::ventana::Ventana;

/// Un video empieza a sonar un momento después de abrir su página.
const ESPERA: Duration = Duration::from_secs(20);
const CADA: Duration = Duration::from_millis(400);
/// Si lo que suena no parece ser de la página, se le da este rato al video para
/// empezar: puede ser música de otra pestaña.
const DUDA: Duration = Duration::from_secs(3);
/// Firefox no pone su identificador en las ventanas, y Windows lo reconoce por
/// el que usa su instalador o por el nombre del programa.
const FIREFOX: [&str; 2] = ["308046B0AF4A39CB", "firefox.exe"];

/// Pausa una sola vez lo que suene en ese navegador, sin detener a quien llama.
/// Deja de intentarlo cuando `sigue` dice que ya no está tapado.
pub(crate) fn pausar(navegador: Ventana, sigue: impl Fn() -> bool + Send + 'static) {
    // Sin este hilo no hay pausa, pero el sitio queda tapado igual.
    let _ = thread::Builder::new().name("sonido".into()).spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = insistir(navegador, sigue);
    });
}

fn insistir(navegador: Ventana, sigue: impl Fn() -> bool) -> Result<()> {
    let suyos = identificadores(navegador);
    let sesiones = Sesiones::RequestAsync()?.join()?;
    let desde = Instant::now();
    while desde.elapsed() < ESPERA && sigue() {
        for sesion in sesiones.GetSessions()? {
            // Una sesión puede terminar mientras se mira.
            if pausar_si_toca(&sesion, &suyos, navegador, desde.elapsed()).unwrap_or(false) {
                return Ok(());
            }
        }
        thread::sleep(CADA);
    }
    Ok(())
}

fn pausar_si_toca(
    sesion: &Sesion,
    suyos: &[String],
    navegador: Ventana,
    lleva: Duration,
) -> Result<bool> {
    let id = sesion.SourceAppUserModelId()?.to_string();
    if !es_suya(&id, suyos) || sesion.GetPlaybackInfo()?.PlaybackStatus()? != Marcha::Playing {
        return Ok(false);
    }
    let de_la_pagina = || -> Result<bool> {
        let titulo = sesion.TryGetMediaPropertiesAsync()?.join()?.Title()?;
        Ok(es_de_la_pagina(&titulo.to_string(), &navegador.titulo()))
    };
    if lleva < DUDA && !de_la_pagina().unwrap_or(false) {
        return Ok(false);
    }
    sesion.TryPauseAsync()?.join()
}

/// Con qué nombres puede salir el sonido de esta ventana.
fn identificadores(navegador: Ventana) -> Vec<String> {
    match navegador.identificador() {
        Some(id) => vec![id],
        None if navegador.programa().as_deref() == Some("firefox.exe") => {
            FIREFOX.map(String::from).to_vec()
        }
        None => Vec::new(),
    }
}

/// Chromium le agrega el perfil al identificador de la ventana, pero no al del
/// sonido: `Chrome.Perfil1` suena como `Chrome`.
fn es_suya(sesion: &str, suyos: &[String]) -> bool {
    !sesion.is_empty()
        && suyos.iter().any(|suyo| {
            suyo.strip_prefix(sesion)
                .is_some_and(|resto| resto.is_empty() || resto.starts_with('.'))
        })
}

/// El navegador pone en su ventana el título de la página, y al sonido le da
/// ese mismo o el del video.
fn es_de_la_pagina(titulo: &str, ventana: &str) -> bool {
    let titulo = titulo.trim();
    !titulo.is_empty() && ventana.contains(titulo)
}

#[cfg(test)]
#[path = "sonido_pruebas.rs"]
mod pruebas_completas;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_reconoce_el_sonido_de_ese_navegador() {
        let suyo = |sesion, ventana: &str| es_suya(sesion, &[ventana.to_owned()]);
        assert!(suyo("Helium.LSI53FGF5", "Helium.LSI53FGF5"));
        assert!(suyo("Chrome", "Chrome.UserData.Profile1"));
        for otra in ["Spotify.exe", "Chrome", "Helium.OTRO", "chrome.exe", ""] {
            assert!(!suyo(otra, "Helium.LSI53FGF5"), "{otra}");
        }
        assert!(!suyo("Chrome", "ChromeBeta"));
        assert!(!es_suya("Spotify.exe", &[]));
    }

    #[test]
    fn distingue_el_video_de_la_musica_de_otra_pestana() {
        let ventana = "(3) Cómo hacer pan - YouTube - Helium";
        assert!(es_de_la_pagina("Cómo hacer pan", ventana));
        assert!(!es_de_la_pagina("Clair de lune", ventana));
        assert!(!es_de_la_pagina(" ", ventana));
    }
}
