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
    abrir_a(texto, 1.0)
}

fn abrir_a(texto: &str, escala: f32) -> Vista {
    let mut vista = Vista::new(medidor());
    vista.poner_medidas(640.0, 15.0, escala, (0.0, 0.0));
    vista.abrir(texto);
    vista.acomodar();
    vista
}

/// Compara con lo que mide el diseño (`Home.dc.html`) en un navegador a 100, 125
/// y 150 %, sin cursor y con el cursor en cada línea. Cada fila es `línea:y,alto y,alto …`.
#[test]
fn mide_igual_que_el_diseno() {
    for (texto, escala, medidas) in [
        (
            EVENT_LOOP,
            1.0,
            include_str!("../tests/textos/event-loop.medidas"),
        ),
        (
            EVENT_LOOP,
            1.25,
            include_str!("../tests/textos/event-loop-125.medidas"),
        ),
        (
            EVENT_LOOP,
            1.5,
            include_str!("../tests/textos/event-loop-150.medidas"),
        ),
        (MEZCLA, 1.0, include_str!("../tests/textos/mezcla.medidas")),
        (
            MEZCLA,
            1.25,
            include_str!("../tests/textos/mezcla-125.medidas"),
        ),
        (
            MEZCLA,
            1.5,
            include_str!("../tests/textos/mezcla-150.medidas"),
        ),
    ] {
        let mut vista = abrir_a(texto, escala);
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
                    "línea {i} a {escala} con el cursor en {activa}: {y},{alto} y no {esperada}"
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

/// Las letras se apoyan en pixeles enteros aunque la hoja empiece a medio
/// pixel, como en 202 px a 125 %.
#[test]
fn todo_cae_en_pixeles_enteros() {
    for (escala, resto) in [(1.0, 0.0), (1.25, 0.4), (1.5, 0.0), (1.75, 0.3)] {
        let mut vista = abrir_a(MEZCLA, escala);
        vista.poner_medidas(640.0, 15.0, escala, (resto, resto));
        vista.acomodar();
        let entero = |valor: f32| {
            let en_pixeles = (valor + resto) * escala;
            assert!(
                (en_pixeles - en_pixeles.round()).abs() < 0.01,
                "{en_pixeles} a {escala}"
            );
        };
        let pintura = vista.pintar(0..vista.doc().total());
        for l in &pintura.letras {
            let m = vista
                .medidor
                .borrow_mut()
                .metricas(&l.fuente, vista.medidas.escala);
            entero(l.y + m.base_en_slint);
        }
        for r in &pintura.fondos {
            entero(r.y);
            entero(r.y + r.alto);
        }
        pintura.marcas.iter().for_each(|m| entero(m.y));
    }
}
