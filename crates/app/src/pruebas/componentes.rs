//! Los componentes comunes, fuera de cualquier pantalla.

use std::{cell::RefCell, rc::Rc, time::Duration};

use slint::{ComponentHandle, PhysicalSize, platform::Key};

use super::Mesa;

slint::slint! {
    import {
        BotonMas, Campo, Chico, Etiqueta, Marca, Menu, Opcion, Panel, Pastilla, Primario, Redondo,
        Secundario
    } from "../../ui/componentes.slint";
    import { Icono, Iconos } from "../../ui/iconos.slint";
    import { Tema } from "../../ui/tema.slint";

    export component Muestra inherits Window {
        callback paso(que: string);
        out property <string> escrito <=> campo.texto;
        out property <bool> abierto: menu.abierto;

        background: Tema.fondo;
        default-font-family: Tema.letra;

        Panel { x: 10px; y: 10px; width: 480px; height: 280px; }
        Primario { x: 20px; y: 20px; width: self.preferred-width; texto: "Empezar"; pulsado => { root.paso("empezar"); } }
        Secundario { x: 140px; y: 20px; width: self.preferred-width; texto: "Pausar"; }
        Redondo { x: 250px; y: 20px; }
        BotonMas { x: 300px; y: 20px; }
        Marca { x: 350px; y: 30px; }
        Marca { x: 380px; y: 30px; puesta: true; }
        Chico { x: 410px; y: 28px; Icono { width: 10px; caja-ancho: 10; grosor: 1.5; dibujo: Iconos.cerrar; tinta: parent.tinta; } }
        Opcion { x: 20px; y: 80px; width: self.preferred-width; texto: "Hoy"; elegida: true; }
        Opcion { x: 80px; y: 80px; width: self.preferred-width; texto: "Esta semana"; }
        Pastilla { x: 200px; y: 80px; width: self.preferred-width; texto: "Universidad"; icono: Iconos.proyecto; }
        Pastilla { x: 330px; y: 80px; width: self.preferred-width; texto: "Difícil"; puntos: 3; }
        Pastilla { x: 20px; y: 125px; width: self.preferred-width; texto: "Fecha"; vacia: true; }
        Etiqueta { x: 90px; y: 128px; width: self.preferred-width; texto: "Universidad"; }
        Etiqueta { x: 200px; y: 125px; width: self.preferred-width; texto: "Universidad"; grande: true; }
        campo := Campo {
            x: 20px; y: 170px; width: 200px; height: 34px; pista: "¿Qué hay que hacer?";
            aceptado(texto) => { root.paso("aceptado " + texto); }
            cancelado => { root.paso("cancelado"); }
            tecla(evento) => { return evento.text == Key.UpArrow; }
        }
        boton := Pastilla {
            x: 330px; y: 125px; width: self.preferred-width; texto: "Estado"; abierta: menu.abierto;
            pulsado => { menu.abrir(); }
            menu := Menu {
                nombre: "Estado";
                ancho: 150px;
                opciones: [
                    { id: "p", nombre: "Pendiente", elegida: true, cuenta: "4" },
                    { id: "c", nombre: "En proceso", puntos: 2 },
                    { id: "h", nombre: "Hecha", icono: Iconos.carpeta },
                ];
                elegida(id) => { root.paso("elegida " + id); }
            }
        }
    }
}

#[test]
fn los_botones_el_campo_y_el_menu_responden() {
    let mesa = Mesa::nueva();
    let muestra = Muestra::new().unwrap();
    let pasos: Rc<RefCell<Vec<String>>> = Rc::default();
    let p = pasos.clone();
    muestra.on_paso(move |que| p.borrow_mut().push(que.into()));
    muestra.show().unwrap();
    mesa.abrir(PhysicalSize::new(500, 300));
    let ultimo = || pasos.borrow_mut().pop().unwrap_or_default();

    mesa.tocar(50.0, 40.0);
    assert_eq!(ultimo(), "empezar");

    mesa.tocar(60.0, 187.0);
    for letra in ["a", "ñ", "á"] {
        mesa.tecla(letra);
    }
    mesa.tecla(Key::Return);
    assert_eq!(ultimo(), "aceptado añá");
    assert_eq!(muestra.get_escrito(), "añá");
    mesa.tecla(Key::Escape);
    assert_eq!(ultimo(), "cancelado");

    // Con el ratón: la segunda opción queda debajo del botón.
    mesa.tocar(350.0, 139.0);
    assert!(muestra.get_abierto());
    mesa.guardar("componentes");
    mesa.tocar(400.0, 217.0);
    assert_eq!(ultimo(), "elegida c");
    assert!(!muestra.get_abierto());

    // Con el teclado.
    mesa.tocar(350.0, 139.0);
    mesa.tecla(Key::DownArrow);
    mesa.tecla(Key::DownArrow);
    mesa.tecla(Key::DownArrow);
    mesa.tecla(Key::Return);
    assert_eq!(ultimo(), "elegida h");
    assert!(!muestra.get_abierto());

    // Se cierra al tocar fuera y con Escape, sin elegir nada.
    mesa.tocar(350.0, 139.0);
    mesa.tocar(60.0, 260.0);
    assert!(!muestra.get_abierto());
    mesa.tocar(350.0, 139.0);
    mesa.tecla(Key::Escape);
    assert!(!muestra.get_abierto());
    assert_eq!(ultimo(), "");
    mesa.pasar(Duration::from_millis(400));
}
