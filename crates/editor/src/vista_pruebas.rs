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

/// Pasaba al escribir una nota desde una tarea: en la línea vacía el cursor
/// quedaba 5 px por encima de donde salía la letra.
#[test]
fn el_cursor_espera_donde_ira_la_letra() {
    let final_de = |texto: &str| Documento::new(texto).final_del_texto();
    for escala in [1.0, 1.25] {
        for texto in [
            "", "uno\n", "uno\n\n", "## Uno\n", "- uno\n", "- ", "  - [ ] ",
        ] {
            let mut vista = abrir_a(texto, escala);
            vista.enfocar(true);
            let Punto { linea, byte } = final_de(texto);
            poner(&mut vista, linea, byte);
            no_salta(&mut vista, texto);
        }
        // Enter entre dos líneas, y borrar hasta dejarla vacía.
        let mut vista = abrir_a("uno\ndos", escala);
        vista.enfocar(true);
        poner(&mut vista, 0, 3);
        vista.editar(Documento::partir);
        vista.acomodar();
        no_salta(&mut vista, "entre dos líneas");
        vista.editar(|doc| doc.borrar_atras(Tramo::Letra));
        vista.acomodar();
        no_salta(&mut vista, "al borrar");
        // Con un clic en una que ya estaba.
        let mut vista = abrir_a("uno\n\ndos", escala);
        vista.enfocar(true);
        vista.pulsar(5.0, 30.0, false, Duration::ZERO);
        vista.soltar();
        vista.acomodar();
        assert_eq!(vista.doc().seleccion().cursor.linea, 1);
        no_salta(&mut vista, "con un clic");
    }
}

fn no_salta(vista: &mut Vista, caso: &str) {
    let antes = vista.cursor();
    vista.editar(|doc| doc.escribir("x"));
    vista.acomodar();
    let despues = vista.cursor();
    assert_eq!((antes.y, antes.alto), (despues.y, despues.alto), "{caso:?}");
}

/// Con las flechas, lo de abajo no sube y baja.
#[test]
fn pasar_por_una_linea_vacia_no_mueve_lo_demas() {
    let mut vista = abrir("uno\n\ndos\n\ntres");
    vista.enfocar(true);
    let lugares = |vista: &Vista| (0..5).map(|i| vista.lugar(i)).collect::<Vec<_>>();
    let antes = lugares(&vista);
    for _ in 0..4 {
        vista.mover(Paso::Abajo, false, 0.0);
        vista.acomodar();
        assert_eq!(lugares(&vista), antes);
    }
}

#[test]
fn lo_que_cuelga_de_una_casilla_hecha_se_ve_tachado() {
    // Un renglón que se parte, una viñeta con negrita, una casilla y lo de fuera.
    let largo = "palabra ".repeat(20);
    let texto =
        format!("- [ ] Uno\n  - **dos** y `tres`\n    {largo}\n\n  - [ ] cuatro\n- [ ] Cinco");
    let mut vista = abrir(&texto);
    assert_eq!(vista.pintar(0..6).tachados, []);

    vista.editar(|doc| doc.marcar(0));
    vista.acomodar();
    let pintura = vista.pintar(0..6);
    let filas = vista.dibujos[2].as_ref().unwrap().bloques[0].filas.len();
    assert!(filas > 1);
    assert_eq!(pintura.tachados.len(), 3 + filas);
    let apagado = |l: &&Letras| l.tono == Tono::Apagado;
    let claras: Vec<&str> = pintura
        .letras
        .iter()
        .filter(|l| !apagado(l))
        .map(|l| &*l.texto)
        .collect();
    assert_eq!(claras, ["Cinco"]);
    // La línea va de la primera letra a la última, sin los espacios.
    let (dos, linea) = (&pintura.letras[1], &pintura.tachados[1]);
    let tres = &pintura.letras[3];
    assert_eq!(dos.texto, "dos");
    assert_eq!(linea.x, dos.x);
    assert!((linea.ancho - (tres.x + tres.ancho - dos.x)).abs() < 0.01);
    // Las casillas de adentro no se marcan y el texto no cambia.
    let hechas: Vec<bool> = pintura.marcas.iter().map(|m| m.hecha).collect();
    assert_eq!(hechas, [true, false, false]);
    assert_eq!(vista.doc().texto(), texto.replacen("[ ]", "[x]", 1));

    vista.editar(|doc| doc.marcar(0));
    vista.acomodar();
    assert_eq!(vista.pintar(0..6).tachados, []);
}
