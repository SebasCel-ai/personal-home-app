//! Si Windows tiene apagados sus efectos de animación, Slint apaga también los
//! de la app, y lo vuelve a mirar cada vez que una ventana recibe el foco. En
//! Moon se quedan: el usuario las pidió, porque explican qué cambió.

use i_slint_core::{MotionPreference, with_existing_context};

pub fn conservar() {
    let _ =
        with_existing_context(|slint| slint.set_motion_preference(MotionPreference::NoPreference));
}

#[cfg(test)]
#[test]
fn siguen_aunque_windows_las_apague() {
    use crate::pruebas::App;

    let _app = App::abrir(1280, |_| {});
    let apagadas = || {
        let preferencia = with_existing_context(|slint| slint.motion_preference());
        preferencia.unwrap() == MotionPreference::Reduced
    };
    let _ = with_existing_context(|slint| slint.set_motion_preference(MotionPreference::Reduced));
    assert!(apagadas());
    conservar();
    assert!(!apagadas());
}
