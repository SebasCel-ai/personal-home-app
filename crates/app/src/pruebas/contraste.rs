//! Que se lea cada tinta sobre cada fondo donde se usa, con los valores de `Tema`.

use std::collections::HashMap;

use slint::Color;

use super::Mesa;

slint::slint! {
    import { Tema } from "../../ui/tema.slint";

    export struct Tono { nombre: string, color: color }

    export component Paleta inherits Window {
        out property <[Tono]> superficies: [
            { nombre: "fondo", color: Tema.fondo },
            { nombre: "panel", color: Tema.panel },
            { nombre: "zona", color: Tema.zona },
            { nombre: "campo", color: Tema.campo },
            { nombre: "ventana", color: Tema.ventana },
            { nombre: "elevado", color: Tema.elevado },
            { nombre: "fila-panel", color: Tema.fila-panel },
            { nombre: "fila-zona", color: Tema.fila-zona },
            { nombre: "fila-elevada", color: Tema.fila-elevada },
            { nombre: "grupo", color: Tema.grupo },
        ];
        // Se leen en cualquier superficie.
        out property <[Tono]> tintas: [
            { nombre: "texto-fuerte", color: Tema.texto-fuerte },
            { nombre: "texto-claro", color: Tema.texto-claro },
            { nombre: "texto", color: Tema.texto },
            { nombre: "texto-medio", color: Tema.texto-medio },
            { nombre: "texto-suave", color: Tema.texto-suave },
            { nombre: "borde-luz", color: Tema.borde-luz },
            { nombre: "luz-clara", color: Tema.luz-clara },
            { nombre: "ayer", color: Tema.ayer },
        ];
        out property <[Tono]> botones: [
            { nombre: "boton", color: Tema.boton },
            { nombre: "boton-encima", color: Tema.boton-encima },
            { nombre: "boton-apretado", color: Tema.boton-apretado },
        ];
        out property <[Tono]> de-boton: [
            { nombre: "tinta-boton", color: Tema.tinta-boton },
            { nombre: "texto-fuerte", color: Tema.texto-fuerte },
            { nombre: "texto-medio", color: Tema.texto-medio },
        ];
        // Tinta y fondo que solo van juntos, uno detrás del otro.
        out property <[Tono]> parejas: [
            { nombre: "texto-suave", color: Tema.texto-suave },
            { nombre: "boton-callado", color: Tema.boton-callado },
            { nombre: "tinta-apagada", color: Tema.tinta-apagada },
            { nombre: "boton-apagado", color: Tema.boton-apagado },
            { nombre: "tinta-apagada", color: Tema.tinta-apagada },
            { nombre: "grupo", color: Tema.grupo },
            { nombre: "pista", color: Tema.pista },
            { nombre: "campo", color: Tema.campo },
            { nombre: "pista", color: Tema.pista },
            { nombre: "panel", color: Tema.panel },
            { nombre: "pista", color: Tema.pista },
            { nombre: "zona", color: Tema.zona },
            { nombre: "pista", color: Tema.pista },
            { nombre: "ventana", color: Tema.ventana },
            { nombre: "fondo", color: Tema.fondo },
            { nombre: "principal", color: Tema.principal },
            { nombre: "fondo", color: Tema.fondo },
            { nombre: "texto", color: Tema.texto },
            { nombre: "tinta-acento", color: Tema.tinta-acento },
            { nombre: "fondo-acento", color: Tema.fondo-acento },
            { nombre: "texto-suave", color: Tema.texto-suave },
            { nombre: "fondo-acento", color: Tema.fondo-acento },
            { nombre: "sobre-luz", color: Tema.sobre-luz },
            { nombre: "borde-luz", color: Tema.borde-luz },
            { nombre: "ayer", color: Tema.ayer },
            { nombre: "fondo-ayer", color: Tema.fondo-ayer },
        ];
        // El anillo del teclado no es texto: le basta con 3.
        out property <color> foco: Tema.foco;
    }
}

fn luminancia(color: Color) -> f32 {
    let canal = |valor: u8| {
        let valor = f32::from(valor) / 255.0;
        if valor <= 0.04045 {
            valor / 12.92
        } else {
            ((valor + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(color.red()) + 0.7152 * canal(color.green()) + 0.0722 * canal(color.blue())
}

pub fn contraste(a: Color, b: Color) -> f32 {
    let (a, b) = (luminancia(a), luminancia(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn tonos(modelo: slint::ModelRc<Tono>) -> Vec<Tono> {
    use slint::Model;
    let tonos: Vec<_> = modelo.iter().collect();
    assert!(!tonos.is_empty());
    for tono in &tonos {
        assert_eq!(
            tono.color.alpha(),
            255,
            "{} deja ver lo de abajo",
            tono.nombre
        );
    }
    tonos
}

/// Las tintas de `Tema` que se leen en cualquier superficie, por su nombre.
pub fn tintas() -> HashMap<String, Color> {
    let _mesa = Mesa::nueva();
    let paleta = Paleta::new().unwrap();
    let tintas = tonos(paleta.get_tintas()).into_iter();
    tintas.map(|t| (t.nombre.into(), t.color)).collect()
}

#[test]
fn cada_tinta_se_lee_sobre_su_fondo() {
    let _mesa = Mesa::nueva();
    let paleta = Paleta::new().unwrap();
    let mut faltan = Vec::new();
    let mut mirar = |tinta: &Tono, fondo: &Tono, minimo: f32| {
        let hay = contraste(tinta.color, fondo.color);
        if hay < minimo {
            faltan.push(format!("{} sobre {}: {hay:.2}", tinta.nombre, fondo.nombre));
        }
    };
    let superficies = tonos(paleta.get_superficies());
    for (tintas, fondos) in [
        (tonos(paleta.get_tintas()), &superficies),
        (tonos(paleta.get_de_boton()), &tonos(paleta.get_botones())),
    ] {
        for tinta in &tintas {
            for fondo in fondos {
                mirar(tinta, fondo, 4.5);
            }
        }
    }
    for [tinta, fondo] in tonos(paleta.get_parejas()).as_chunks().0 {
        mirar(tinta, fondo, 4.5);
    }
    let foco = Tono {
        nombre: "foco".into(),
        color: paleta.get_foco(),
    };
    for fondo in &superficies {
        mirar(&foco, fondo, 3.0);
    }
    assert!(faltan.is_empty(), "no se lee:\n{}", faltan.join("\n"));
}
