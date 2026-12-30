use parley::fontique::{Blob, CollectionOptions};

use super::*;

fn medidor() -> Rc<RefCell<Medidor>> {
    let mut fuentes = parley::fontique::Collection::new(CollectionOptions {
        system_fonts: false,
        ..Default::default()
    });
    let carpeta = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/fuentes");
    for nombre in [
        "geist/Geist-Regular",
        "geist/Geist-Medium",
        "geist/Geist-SemiBold",
        "jetbrains-mono/JetBrainsMono-Regular",
        "jetbrains-mono/JetBrainsMono-Medium",
    ] {
        let letra = std::fs::read(format!("{carpeta}/{nombre}.ttf")).expect("falta la fuente");
        fuentes.register_fonts(Blob::new(std::sync::Arc::new(letra)), None);
    }
    Rc::new(RefCell::new(Medidor::new(
        fuentes,
        "Geist",
        "JetBrains Mono",
    )))
}

fn abrir(texto: &str) -> Vista {
    let mut vista = Vista::new(medidor());
    vista.poner_medidas(640.0, 15.0, 1.0);
    vista.abrir(texto);
    vista.acomodar();
    vista
}

/// Compara con lo que mide el diseño (`Home.dc.html`) en un navegador, sin
/// cursor y con el cursor en cada línea. Cada fila es `línea:y,alto y,alto …`.
#[test]
fn mide_igual_que_el_diseno() {
    for (texto, medidas) in [
        (
            EVENT_LOOP,
            include_str!("../tests/textos/event-loop.medidas"),
        ),
        (MEZCLA, include_str!("../tests/textos/mezcla.medidas")),
    ] {
        let mut vista = abrir(texto);
        for fila in medidas.lines() {
            let (activa, esperadas) = fila.split_once(':').unwrap();
            if let Ok(linea) = activa.parse::<usize>() {
                vista.enfocar(true);
                poner(&mut vista, linea, usize::MAX);
            }
            for (i, esperada) in esperadas.split(' ').enumerate() {
                let (y, alto) = vista.lugar(i);
                let Some((y_diseno, alto_diseno)) = esperada.split_once(',') else {
                    assert_eq!(alto, 0.0, "línea {i} con el cursor en {activa}");
                    continue;
                };
                let lejos = (y - y_diseno.parse::<f32>().unwrap())
                    .abs()
                    .max((alto - alto_diseno.parse::<f32>().unwrap()).abs());
                assert!(
                    lejos < 0.1,
                    "línea {i} con el cursor en {activa}: {y},{alto} y no {esperada}"
                );
            }
        }
    }
}

fn poner(vista: &mut Vista, linea: usize, byte: usize) {
    vista.editar(|doc| doc.seleccionar(Seleccion::en(Punto::new(linea, byte))));
    vista.acomodar();
}

const EVENT_LOOP: &str = include_str!("../tests/textos/event-loop.md");
const MEZCLA: &str = include_str!("../tests/textos/mezcla.md");

#[test]
fn la_seleccion_respeta_bordes_y_saltos() {
    let mut vista = abrir("a `b` c\n\nfin");
    vista.enfocar(true);
    vista.editar(|doc| {
        doc.seleccionar(Seleccion {
            ancla: Punto::new(0, 0),
            cursor: Punto::new(2, 1),
        });
    });
    vista.acomodar();
    let franjas: Vec<Rectangulo> = vista
        .pintar(0..3)
        .fondos
        .into_iter()
        .filter(|r| r.figura == Figura::Seleccion)
        .collect();
    // Tres trozos separados por los bordes del código, el salto, la línea
    // vacía con su salto y la primera letra de la última.
    assert_eq!(franjas.len(), 6, "{franjas:?}");
    assert_eq!(franjas[1].x - franjas[0].x - franjas[0].ancho, 5.0);
    assert_eq!(franjas[2].x - franjas[1].x - franjas[1].ancho, 5.0);
    assert_eq!(franjas[3].ancho, 4.0);
    assert_eq!((franjas[4].x, franjas[4].ancho), (0.0, franjas[3].ancho));
}
