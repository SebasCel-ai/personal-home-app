//! Los signos que se escriben con una tecla muerta.
//!
//! En un teclado español el acento grave del código se escribe con la tecla
//! muerta y espacio. Windows entrega "`", pero Slint 1.19 mira solo la última
//! tecla y escribe un espacio. Con una letra que no lleva tilde pasa lo mismo:
//! "´x" llega como "x".

use slint::{
    Window,
    platform::WindowEvent,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::{ElementState, WindowEvent as Evento},
            keyboard::{Key, NamedKey},
        },
    },
};

/// Entrega completos esos signos. Ocupa el filtro de eventos de la ventana, que
/// es uno solo: quien necesite otro debe llamar a [`atender`] desde él.
pub fn atender_teclas_muertas(ventana: &Window) {
    ventana.on_winit_window_event(atender);
}

/// Lo que hace el filtro con cada evento.
pub fn atender(ventana: &Window, evento: &Evento) -> EventResult {
    let Some(signo) = signo_suelto(evento) else {
        return EventResult::Propagate;
    };
    let text = signo.into();
    match ventana.dispatch_event_with_result(WindowEvent::KeyPressed { text }) {
        Ok(_) => EventResult::PreventDefault,
        Err(_) => EventResult::Propagate,
    }
}

/// El texto que Slint perdería con este evento.
pub fn signo_suelto(evento: &Evento) -> Option<&str> {
    let Evento::KeyboardInput {
        event,
        is_synthetic: false,
        ..
    } = evento
    else {
        return None;
    };
    let texto = event.text.as_ref()?.as_str();
    (event.state == ElementState::Pressed && se_pierde(&event.logical_key, texto)).then_some(texto)
}

fn se_pierde(tecla: &Key, texto: &str) -> bool {
    if texto.is_empty() || texto.contains(char::is_control) {
        return false;
    }
    match tecla {
        Key::Named(NamedKey::Space) => texto != " ",
        Key::Character(letra) => texto != letra && texto.ends_with(letra.as_str()),
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_cambia_lo_que_slint_pierde() {
        let espacio = Key::Named(NamedKey::Space);
        assert!(se_pierde(&espacio, "`"));
        assert!(!se_pierde(&espacio, " "));
        assert!(se_pierde(&Key::Character("x".into()), "´x"));
        assert!(!se_pierde(&Key::Character("á".into()), "á"));
        assert!(!se_pierde(&Key::Character("c".into()), "\u{3}"));
        assert!(!se_pierde(&Key::Named(NamedKey::Enter), "\r"));
    }
}
