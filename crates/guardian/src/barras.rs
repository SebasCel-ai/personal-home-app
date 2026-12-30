//! Las barras que se deslizan sobre la página, como las de Helium sin marco: por
//! dónde se recorta la tapa para que siempre se puedan ver y usar.
//!
//! Helium las saca cuando el ratón llega a 6 unidades del borde y las deja
//! mientras no se aleje más de 8 de ellas. Solo se entera del ratón si pasa por
//! su ventana, así que ahí la tapa tiene que dejarlo pasar.

use crate::ventana::Area;

const BORDE_SENSIBLE: i32 = 6;
const ALREDEDOR: i32 = 8;
/// A esta distancia del borde ya se vigila si sale una barra.
const CERCA: i32 = 48;
/// En pantalla completa el ratón se detiene en el borde del monitor.
const BORDE_COMPLETA: i32 = 2;

/// Lo que se ve de la ventana en un instante, en píxeles del escritorio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Piezas {
    pub pagina: Option<Area>,
    /// También las escondidas, que esperan corridas fuera de la ventana.
    pub barras: Vec<Area>,
}

impl Piezas {
    /// Las mismas después de mover la ventana.
    pub fn corridas(&self, x: i32, y: i32) -> Self {
        Self {
            pagina: self.pagina.map(|p| p.corrida(x, y)),
            barras: self.barras.iter().map(|b| b.corrida(x, y)).collect(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Huecos {
    /// Por aquí se ve y se usa el navegador.
    pub libres: Vec<Area>,
    /// Aquí se ve la tapa, pero el ratón le llega al navegador.
    pub sensibles: Vec<Area>,
}

pub fn escalar(unidades: i32, dpi: u32) -> i32 {
    // Hacia arriba, y uno más por lo que redondea el navegador.
    (unidades * dpi.max(96) as i32 + 95) / 96 + 1
}

/// La página empieza en el borde de la ventana: las barras de arriba están
/// escondidas.
pub fn sin_barra_arriba(cliente: Area, pagina: Area, dpi: u32) -> bool {
    pagina.arriba - cliente.arriba < escalar(BORDE_SENSIBLE, dpi)
}

/// Qué dejar libre de `area`, que es lo que se tapa.
pub fn huecos(cliente: Area, area: Area, dpi: u32, completa: bool, piezas: &Piezas) -> Huecos {
    let mut libres: Vec<Area> = Vec::new();
    let mut sensibles = Vec::new();
    let pagina = piezas.pagina.unwrap_or(area);
    // Al bajar, las barras de arriba empujan la página.
    let sobre_la_pagina = Area {
        abajo: pagina.arriba.min(area.abajo),
        ..area
    };
    let salidas = piezas.barras.iter().map(|b| b.interseccion(area));
    for barra in salidas.chain([sobre_la_pagina]) {
        // Las escondidas asoman un píxel por el redondeo.
        if barra.ancho() > 2 && barra.alto() > 2 {
            libres.push(barra);
            sensibles.push(barra.agrandada(escalar(ALREDEDOR, dpi)));
        }
    }

    let grueso = escalar(BORDE_SENSIBLE, dpi);
    let arriba_escondida = sin_barra_arriba(cliente, pagina, dpi);
    let laterales = || piezas.barras.iter().filter(|b| b.alto() > b.ancho());
    let escondida = |b: &Area| b.interseccion(cliente).ancho() <= 2;
    let lateral_escondida = laterales().any(escondida);
    // Maximizada y con la barra de tareas escondida mide lo mismo que en
    // pantalla completa, pero ahí Helium no tiene barra lateral.
    let completa = completa && !lateral_escondida;
    if completa || arriba_escondida {
        let alto = if completa { BORDE_COMPLETA } else { grueso };
        sensibles.push(Area {
            abajo: cliente.arriba + alto,
            ..cliente
        });
    }
    if !completa && (arriba_escondida || lateral_escondida) {
        let medio = (cliente.izquierda + cliente.derecha) / 2;
        let a_la_izquierda = |b: &Area| (b.izquierda + b.derecha) / 2 < medio;
        // Sin saber de qué lado está la lateral, se cuidan los dos.
        let ninguna = laterales().next().is_none();
        if ninguna || laterales().any(a_la_izquierda) {
            sensibles.push(Area {
                derecha: cliente.izquierda + grueso,
                ..cliente
            });
        }
        if ninguna || laterales().any(|b| !a_la_izquierda(b)) {
            sensibles.push(Area {
                izquierda: cliente.derecha - grueso,
                ..cliente
            });
        }
    }
    let sensibles = sensibles
        .into_iter()
        .map(|s| s.interseccion(area))
        .filter(|s| !s.vacia())
        .collect();
    Huecos { libres, sensibles }
}

/// El ratón está donde puede hacer salir una barra o usarla.
pub fn cerca(raton: (i32, i32), cliente: Area, area: Area, dpi: u32, huecos: &Huecos) -> bool {
    let orilla = escalar(CERCA, dpi);
    let centro = Area {
        izquierda: area.izquierda + orilla,
        arriba: area.arriba + orilla,
        derecha: area.derecha - orilla,
        abajo: area.abajo,
    };
    let en = |a: &Area| a.contiene(raton);
    en(&cliente.agrandada(orilla)) && !en(&centro)
        || huecos.libres.iter().chain(&huecos.sensibles).any(en)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn area(x: i32, y: i32, ancho: i32, alto: i32) -> Area {
        Area {
            izquierda: x,
            arriba: y,
            derecha: x + ancho,
            abajo: y + alto,
        }
    }

    /// Medidas de un Helium sin marco al 125 %, con todo escondido.
    const DPI: u32 = 120;

    fn helium() -> (Area, Piezas) {
        let cliente = area(49, 84, 1816, 955);
        let piezas = Piezas {
            pagina: Some(area(49, 85, 1816, 953)),
            barras: vec![Area::default(), area(-201, 95, 251, 933)],
        };
        (cliente, piezas)
    }

    /// Cómo queda un punto: `n`avegador, `o`rilla que deja pasar el ratón o
    /// `t`apa.
    fn en(h: &Huecos, x: i32, y: i32) -> char {
        let dentro = |lista: &[Area]| lista.iter().any(|a| a.contiene((x, y)));
        match (dentro(&h.libres), dentro(&h.sensibles)) {
            (true, _) => 'n',
            (_, true) => 'o',
            _ => 't',
        }
    }

    #[test]
    fn escondidas_solo_deja_pasar_el_raton_por_el_borde() {
        let (cliente, piezas) = helium();
        let h = huecos(cliente, piezas.pagina.unwrap(), DPI, false, &piezas);
        assert_eq!(h.libres, []);
        // 6 unidades al 125 % son 7,5 píxeles.
        for x in 49..=56 {
            assert_eq!(en(&h, x, 500), 'o', "{x}");
        }
        for y in 85..=91 {
            assert_eq!(en(&h, 900, y), 'o', "{y}");
        }
        assert_eq!(en(&h, 60, 500), 't');
        assert_eq!(en(&h, 900, 95), 't');
        // La lateral está a la izquierda: el otro lado no hace falta.
        assert_eq!(en(&h, 1864, 500), 't');
    }

    #[test]
    fn la_lateral_se_ve_mientras_se_desliza_a_cualquier_lado() {
        let (cliente, mut piezas) = helium();
        let tapada = piezas.pagina.unwrap();
        // Ancha y angosta, a cada lado.
        for ancho in [53, 251, 500] {
            for derecha in [false, true] {
                for visible in [10, ancho / 2, ancho] {
                    let x = if derecha {
                        1865 - visible
                    } else {
                        49 - ancho + visible
                    };
                    let barra = area(x, 95, ancho, 933);
                    piezas.barras = vec![barra];
                    let h = huecos(cliente, tapada, DPI, false, &piezas);
                    assert_eq!(h.libres, [barra.interseccion(tapada)]);
                    // Al salir despacio, Helium tiene que verlo alejarse.
                    let (cerca, lejos) = if derecha {
                        (x - 10, x - 14)
                    } else {
                        (x + ancho + 9, x + ancho + 13)
                    };
                    assert_eq!(en(&h, cerca, 500), 'o');
                    assert_eq!(en(&h, lejos, 500), 't');
                }
            }
        }
    }

    #[test]
    fn la_de_arriba_baja_empujando_la_pagina() {
        let (cliente, mut piezas) = helium();
        let tapada = piezas.pagina.unwrap();
        for alto in [10, 43, 80] {
            // El contenedor no llega a los botones de la ventana.
            piezas.barras[0] = area(49, 85, 1645, alto);
            piezas.pagina = Some(area(49, 85 + alto, 1816, 953 - alto));
            let h = huecos(cliente, tapada, DPI, false, &piezas);
            assert_eq!(en(&h, 300, 85 + alto - 1), 'n');
            assert_eq!(en(&h, 1850, 85 + alto - 1), 'n');
            assert_eq!(en(&h, 900, 85 + alto + 8), 'o');
            assert_eq!(en(&h, 900, 85 + alto + 13), 't');
        }
    }

    #[test]
    fn con_barras_fijas_no_deja_nada_libre() {
        let cliente = area(0, 0, 1920, 1040);
        let pagina = area(251, 86, 1669, 954);
        let fija = |ancho| Piezas {
            pagina: Some(pagina),
            barras: vec![area(0, 0, 1920, 86), area(0, 86, ancho, 954)],
        };
        assert_eq!(
            huecos(cliente, pagina, DPI, false, &fija(251)),
            Huecos::default()
        );
        // Angosta y con el ratón encima, se ensancha sobre la página.
        let angosta = area(53, 86, 1867, 954);
        let mut piezas = fija(251);
        piezas.pagina = Some(angosta);
        let h = huecos(cliente, angosta, DPI, false, &piezas);
        assert_eq!(h.libres, [area(53, 86, 198, 954)]);
        // Las de Chrome sin lateral, con la página pegada a los lados.
        let toda = area(0, 86, 1920, 954);
        let chrome = Piezas {
            pagina: Some(toda),
            barras: vec![area(0, 0, 1920, 86)],
        };
        assert_eq!(
            huecos(cliente, toda, DPI, false, &chrome),
            Huecos::default()
        );
    }

    #[test]
    fn maximizada_y_en_pantalla_completa() {
        let cliente = area(0, 0, 1920, 1080);
        let piezas = Piezas {
            pagina: Some(cliente),
            barras: vec![area(-251, 10, 251, 1060)],
        };
        // También si la barra de tareas se esconde y ocupa todo el monitor.
        for llena in [false, true] {
            let h = huecos(cliente, cliente, DPI, llena, &piezas);
            assert_eq!((en(&h, 0, 500), en(&h, 500, 0)), ('o', 'o'));
        }
        // En pantalla completa solo hay algo que llamar arriba, si acaso.
        let piezas = Piezas {
            pagina: Some(cliente),
            barras: Vec::new(),
        };
        let h = huecos(cliente, cliente, DPI, true, &piezas);
        assert_eq!((en(&h, 0, 500), en(&h, 500, 0)), ('t', 'o'));
        assert_eq!(en(&h, 500, 2), 't');
    }

    #[test]
    fn sabe_cuando_el_raton_puede_llamar_una_barra() {
        let (cliente, piezas) = helium();
        let tapada = piezas.pagina.unwrap();
        let h = huecos(cliente, tapada, DPI, false, &piezas);
        let cerca = |x, y| cerca((x, y), cliente, tapada, DPI, &h);
        assert!(cerca(44, 500) && cerca(90, 500) && cerca(900, 100) && cerca(1850, 500));
        assert!(!cerca(900, 500) && !cerca(900, 1030) && !cerca(-900, 500));
    }
}
