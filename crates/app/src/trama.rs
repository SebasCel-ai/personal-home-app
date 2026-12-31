//! La trama de lo que está en curso: cuadros que se van mezclando con un tono
//! más claro hacia abajo, en el orden de una matriz de Bayer.

use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::{Trama, VentanaPrincipal};

/// De arriba abajo. Detrás del texto solo van los dos primeros.
const TONOS: [[u8; 3]; 5] = [
    [0x0B, 0x10, 0x24],
    [0x1A, 0x21, 0x42],
    [0x3D, 0x56, 0xC6],
    [0x6C, 0x8C, 0xFF],
    [0xC9, 0xD4, 0xFF],
];
/// Qué parte de lo claro tarda en llegar al tercer tono, y qué parte al cuarto.
const TERCERO: f32 = 0.5;
const CUARTO: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Medidas {
    ancho: usize,
    alto: usize,
    cuadro: usize,
    /// En filas de cuadros, contando desde abajo.
    sube: usize,
    claras: usize,
    apaga: usize,
    /// De las esquinas, en píxeles.
    radio: f32,
}

/// En qué momento cambia de tono cada cuadro de una matriz de 8 × 8.
fn umbral(x: usize, y: usize) -> f32 {
    let mut valor = 0;
    for bit in 0..3 {
        let (a, b) = (x >> bit & 1, y >> bit & 1);
        valor |= ((a ^ b) << 1 | b) << (2 * (2 - bit));
    }
    (valor as f32 + 0.5) / 64.0
}

impl Medidas {
    /// Entre qué tonos está una fila: 1,5 es la mitad de cuadros de cada uno.
    fn tono(&self, fila: usize) -> f32 {
        if fila >= self.sube || fila < self.apaga {
            return 0.0;
        }
        let claras = self.claras.min(self.sube);
        if fila < claras {
            let va = (claras - fila) as f32 / claras as f32;
            return if va < TERCERO {
                1.0 + va / TERCERO
            } else if va < CUARTO {
                2.0 + (va - TERCERO) / (CUARTO - TERCERO)
            } else {
                3.0 + (va - CUARTO) / (1.0 - CUARTO) * 0.5
            };
        }
        (self.sube - fila) as f32 / (self.sube - claras) as f32
    }

    fn color(&self, columna: usize, fila: usize) -> [u8; 3] {
        let tono = self.tono(fila);
        let pasa = tono.fract() > umbral(columna % 8, fila % 8);
        TONOS[(tono as usize + usize::from(pasa)).min(TONOS.len() - 1)]
    }

    fn dibujar(&self) -> SharedPixelBuffer<Rgba8Pixel> {
        let mut imagen = SharedPixelBuffer::new(self.ancho as u32, self.alto as u32);
        let puntos = imagen.make_mut_slice();
        let mut linea = Vec::with_capacity(self.ancho);
        let mut de = None;
        for (y, puntos) in puntos.chunks_exact_mut(self.ancho).enumerate() {
            let fila = (self.alto - 1 - y) / self.cuadro;
            if de != Some(fila) {
                de = Some(fila);
                linea.clear();
                linea.extend((0..self.ancho).map(|x| {
                    let [r, g, b] = self.color(x / self.cuadro, fila);
                    Rgba8Pixel { r, g, b, a: 255 }
                }));
            }
            puntos.copy_from_slice(&linea);
        }
        self.redondear(puntos);
        imagen
    }

    /// Slint no recorta una imagen con esquinas redondas en todos sus motores.
    fn redondear(&self, puntos: &mut [Rgba8Pixel]) {
        let esquina = (self.radio.ceil() as usize)
            .min(self.ancho / 2)
            .min(self.alto / 2);
        for y in 0..esquina {
            for x in 0..esquina {
                let lejos = |n: usize| self.radio - n as f32 - 0.5;
                let cubre = (self.radio + 0.5 - lejos(x).hypot(lejos(y))).clamp(0.0, 1.0);
                for y in [y, self.alto - 1 - y] {
                    for x in [x, self.ancho - 1 - x] {
                        puntos[y * self.ancho + x].a = (cubre * 255.0).round() as u8;
                    }
                }
            }
        }
    }
}

pub fn conectar(ventana: &VentanaPrincipal) {
    let trama = ventana.global::<Trama>();
    trama.on_dibujar(|ancho, alto, cuadro, sube, claras, apaga, radio| {
        let positivo = |n: i32| n.max(0) as usize;
        let medidas = Medidas {
            ancho: positivo(ancho).max(1),
            alto: positivo(alto).max(1),
            cuadro: positivo(cuadro).max(1),
            sube: positivo(sube),
            claras: positivo(claras),
            apaga: positivo(apaga),
            radio: radio.max(0.0),
        };
        Image::from_rgba8(medidas.dibujar())
    });
}

#[cfg(test)]
mod pruebas {
    use std::collections::HashSet;

    use super::*;
    use crate::pruebas::contraste::{contraste, tintas};

    const LLENA: Medidas = Medidas {
        ancho: 96,
        alto: 192,
        cuadro: 3,
        sube: 64,
        claras: 4,
        apaga: 0,
        radio: 0.0,
    };

    fn tonos(medidas: &Medidas, fila: usize) -> HashSet<usize> {
        let de = |c| TONOS.iter().position(|t| *t == medidas.color(c, fila));
        (0..8).map(|c| de(c).unwrap()).collect()
    }

    #[test]
    fn la_matriz_ordena_los_64_cuadros_sin_repetir() {
        let mut valores: Vec<_> = (0..64)
            .map(|n| (umbral(n % 8, n / 8) * 64.0) as usize)
            .collect();
        assert_eq!(valores[..4], [0, 32, 8, 40]);
        valores.sort_unstable();
        assert!(valores.into_iter().eq(0..64));
    }

    #[test]
    fn se_aclara_hacia_abajo_y_llega_hasta_su_nivel() {
        for sube in [0, 1, 3, 5, 16, 32, 64] {
            let medidas = Medidas { sube, ..LLENA };
            let mut antes = f32::MAX;
            for fila in 0..64 {
                let tono = medidas.tono(fila);
                assert!(tono <= antes, "fila {fila} de {sube}");
                assert_eq!(tono > 0.0, fila < sube);
                antes = tono;
            }
        }
        // Lo que se apaga vuelve al fondo, empezando por abajo.
        let apagada = Medidas { apaga: 10, ..LLENA };
        assert_eq!(apagada.tono(9), 0.0);
        assert_eq!(apagada.tono(10), LLENA.tono(10));
    }

    #[test]
    fn el_texto_se_lee_sobre_el_cuadro_mas_claro_que_tiene_detras() {
        for sube in 0..=64 {
            let medidas = Medidas { sube, ..LLENA };
            for fila in medidas.claras..64 {
                assert!(tonos(&medidas, fila).into_iter().all(|t| t <= 1));
            }
        }
        let tintas = tintas();
        for tono in &TONOS[..2] {
            for (nombre, tinta) in &tintas {
                let fondo = slint::Color::from_rgb_u8(tono[0], tono[1], tono[2]);
                let hay = contraste(*tinta, fondo);
                assert!(hay >= 4.5, "{nombre} sobre {tono:X?}: {hay:.2}");
            }
        }
    }

    #[test]
    fn cada_cuadro_es_liso_y_mide_lo_mismo() {
        for (cuadro, ancho, alto) in [(3, 97, 192), (4, 121, 241)] {
            let medidas = Medidas {
                cuadro,
                ancho,
                alto,
                ..LLENA
            };
            let imagen = medidas.dibujar();
            let puntos = imagen.as_slice();
            for (n, punto) in puntos.iter().enumerate() {
                let (x, y) = (n % ancho, alto - 1 - n / ancho);
                let color = medidas.color(x / cuadro, y / cuadro);
                assert_eq!(
                    [punto.r, punto.g, punto.b, punto.a],
                    [color[0], color[1], color[2], 255]
                );
            }
        }
    }
}
