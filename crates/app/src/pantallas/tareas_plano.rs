//! Dónde queda cada cosa del tablero, la semana y el mes, y qué hay debajo de un
//! punto. Las medidas son las del diseño, en píxeles.

use chrono::{Days, NaiveDate};
use nucleo::Id;

use super::tareas_filtros::Destino;

/// Lo que mide una tarjeta mientras no se sabe.
pub const TARJETA: f32 = 61.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn tiene(&self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.x + self.ancho && self.y <= y && y < self.y + self.alto
    }

    /// Está en el medio, sin contar esa parte de arriba ni esa de abajo.
    pub fn tiene_en_medio(&self, x: f32, y: f32, borde: f32) -> bool {
        let borde = self.alto * borde;
        self.tiene(x, y) && self.y + borde <= y && y <= self.y + self.alto - borde
    }
}

/// Dónde se puede soltar una tarea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sitio {
    /// Dentro de otra tarea.
    Dentro(Id),
    Columna(Destino),
    Dia(NaiveDate),
    SinFecha,
}

/// Una columna de tarjetas.
#[derive(Debug, Clone, PartialEq)]
pub struct Tramo {
    pub sitio: Sitio,
    /// Donde se puede soltar.
    pub caja: Caja,
    /// Dónde van las tarjetas, y la parte que se ve.
    pub x: f32,
    pub ancho: f32,
    pub tope: f32,
    pub fondo: f32,
    pub aire: f32,
    pub entre: f32,
    /// Lo que ocupan todas, aunque no se vean.
    pub contenido: f32,
}

impl Tramo {
    pub fn desborda(&self) -> f32 {
        (self.contenido - (self.fondo - self.tope)).max(0.0)
    }

    /// Dónde empieza cada tarjeta, sin contar lo desplazado.
    pub fn filas<'a>(&'a self, altos: &'a [f32]) -> impl Iterator<Item = f32> + 'a {
        let mut y = self.tope + self.aire;
        altos.iter().map(move |alto| {
            let suya = y;
            y += alto + self.entre;
            suya
        })
    }

    /// Para que en la semana ninguna tarjeta quede cortada: lo desplazado se
    /// ajusta a la primera que se ve, y abajo queda sitio para decir cuántas no.
    /// `desplazo` recibe lo más que se puede desplazar. Devuelve lo desplazado y
    /// cuántas no se ven.
    pub fn enteras(&mut self, altos: &[f32], desplazo: impl FnOnce(f32) -> f32) -> (f32, usize) {
        if self.desborda() <= 0.0 {
            return (desplazo(0.0), 0);
        }
        let hasta = self.fondo - FALTAN;
        let arriba = self.tope + self.aire;
        let corre: Vec<_> = self.filas(altos).map(|y| y - arriba).collect();
        let fin = |primera: usize, n: usize| arriba + corre[n] - corre[primera] + altos[n];
        let caben = |primera: usize| {
            let enteras = (primera..altos.len()).take_while(|n| fin(primera, *n) <= hasta);
            enteras.count().max(1)
        };
        let ultima = (0..altos.len())
            .find(|n| n + caben(*n) >= altos.len())
            .unwrap_or(0);
        let pide = desplazo(corre[ultima]);
        let primera = (1..=ultima)
            .rev()
            .find(|n| corre[*n] - altos[n - 1] / 2.0 <= pide)
            .unwrap_or(0);
        let se_ven = caben(primera);
        self.fondo = (fin(primera, primera + se_ven - 1) + self.aire)
            .min(hasta)
            .max(self.tope);
        (corre[primera], altos.len() - se_ven)
    }

    fn llenar(&mut self, altos: &[f32], hasta: f32) {
        let huecos = altos.len().saturating_sub(1) as f32 * self.entre;
        self.contenido = altos.iter().sum::<f32>() + huecos + 2.0 * self.aire;
        self.fondo = (self.tope + self.contenido).min(hasta).max(self.tope);
    }
}

/// Las columnas del tablero. Si no caben, se desplazan hacia los lados.
pub fn tablero(
    ancho: f32,
    alto: f32,
    angosta: bool,
    corrido: f32,
    columnas: &[(Destino, Vec<f32>)],
) -> Vec<Tramo> {
    let (entre, minimo) = if angosta { (8.0, 164.0) } else { (10.0, 190.0) };
    let total = columnas.len().max(1) as f32;
    let suyo = ((ancho - entre * (total - 1.0)) / total).max(minimo);
    columnas
        .iter()
        .enumerate()
        .map(|(i, (destino, altos))| {
            let x = i as f32 * (suyo + entre) - corrido;
            let mut tramo = Tramo {
                sitio: Sitio::Columna(*destino),
                caja: Caja {
                    x,
                    y: 0.0,
                    ancho: suyo,
                    alto,
                },
                x: x + 12.0,
                ancho: suyo - 24.0,
                tope: 42.0,
                fondo: 0.0,
                aire: 1.0,
                entre: 7.0,
                contenido: 0.0,
            };
            // Debajo va «+ Agregar»: 4 de aire, 36 de alto y 9 hasta el borde.
            tramo.llenar(altos, alto - 49.0);
            tramo
        })
        .collect()
}

/// Lo que se corre el tablero hacia los lados, como mucho.
pub fn sobra(tramos: &[Tramo], ancho: f32, corrido: f32) -> f32 {
    let fin = tramos.last().map_or(0.0, |t| t.caja.x + t.caja.ancho);
    (fin + corrido - ancho).max(0.0)
}

/// Lo que ocupa, al pie de un día de la semana, el botón de agregar: 3 de aire,
/// 28 de alto y 7 hasta el borde.
const AGREGAR: f32 = 38.0;

/// Lo que ocupa, en un día de la semana, el botón que dice cuántas no se ven.
pub const FALTAN: f32 = 29.0;

pub const SIN_FECHA: f32 = 178.0;
/// Dónde empiezan los días de la semana.
const SEMANA: f32 = SIN_FECHA + 10.0 + 1.0;

/// La columna sin fecha y las de los siete días.
pub fn semana(
    ancho: f32,
    alto: f32,
    filas_de_barras: usize,
    libres: &[f32],
    dias: &[(NaiveDate, Option<usize>, Vec<f32>)],
) -> Vec<Tramo> {
    let mut sin_fecha = Tramo {
        sitio: Sitio::SinFecha,
        caja: Caja {
            x: 0.0,
            y: 0.0,
            ancho: SIN_FECHA,
            alto,
        },
        x: 9.0,
        ancho: SIN_FECHA - 18.0,
        // Se desplaza con su nombre, así que se ve desde el borde.
        tope: 1.0,
        fondo: alto - 1.0,
        aire: 0.0,
        entre: 7.0,
        contenido: 0.0,
    };
    let huecos = libres.len().saturating_sub(1) as f32 * 7.0;
    sin_fecha.contenido = 41.0 + libres.iter().sum::<f32>() + huecos + 12.0;
    let suyo = (ancho - SEMANA - 1.0) / 7.0;
    let dias = dias.iter().enumerate().map(|(i, (dia, rutinas, altos))| {
        let x = SEMANA + i as f32 * suyo;
        let rutinas = rutinas.map_or(0.0, |n| n as f32 * 20.0 + 15.0);
        let mut tramo = Tramo {
            sitio: Sitio::Dia(*dia),
            caja: Caja {
                x,
                y: 0.0,
                ancho: suyo,
                alto,
            },
            x: x + 5.0,
            ancho: suyo - 11.0,
            tope: debajo_de_barras(filas_de_barras) + rutinas,
            fondo: 0.0,
            aire: 1.0,
            entre: 5.0,
            contenido: 0.0,
        };
        tramo.llenar(altos, alto - AGREGAR);
        tramo
    });
    std::iter::once(sin_fecha).chain(dias).collect()
}

/// El primer sitio de la columna sin fecha, bajo su nombre.
pub const BAJO_EL_NOMBRE: f32 = 41.0;

pub fn debajo_de_barras(filas: usize) -> f32 {
    55.0 + filas as f32 * 28.0 + 4.0
}

/// Una barra de la semana: del día `desde` al `hasta`, contando desde el lunes.
pub fn barra_de_semana(ancho: f32, desde: usize, hasta: usize, fila: usize) -> Caja {
    let suyo = (ancho - SEMANA - 1.0) / 7.0;
    Caja {
        x: SEMANA + desde as f32 * suyo + 4.0,
        y: 57.0 + fila as f32 * 28.0,
        ancho: (hasta + 1 - desde) as f32 * suyo - 8.0,
        alto: 25.0,
    }
}

/// Las cinco semanas del mes.
#[derive(Debug, Clone, Copy)]
pub struct Mes {
    pub ancho: f32,
    pub alto: f32,
}

impl Mes {
    fn celda(self) -> (f32, f32) {
        ((self.ancho - 2.0) / 7.0, (self.alto - 32.0) / 5.0)
    }

    pub fn barra(self, semana: usize, desde: usize, hasta: usize, fila: usize) -> Caja {
        let (ancho, _) = self.celda();
        Caja {
            x: 1.0 + desde as f32 * ancho + 5.0,
            y: self.fila(semana, fila),
            ancho: (hasta + 1 - desde) as f32 * ancho - 10.0,
            alto: 21.0,
        }
    }

    /// Cuántas líneas caben en un día.
    pub fn lineas(self) -> usize {
        let (_, alto) = self.celda();
        // La última no necesita aire debajo.
        (((alto - 1.0 - 28.0 + 3.0) / 24.0) as usize).clamp(1, 4)
    }

    /// Una tarea de un solo día. No llega a la raya de la derecha.
    pub fn tarea(self, semana: usize, dia: usize, fila: usize) -> Caja {
        let barra = self.barra(semana, dia, dia, fila);
        Caja {
            ancho: barra.ancho - 1.0,
            ..barra
        }
    }

    fn fila(self, semana: usize, fila: usize) -> f32 {
        let (_, alto) = self.celda();
        32.0 + semana as f32 * alto + 28.0 + fila as f32 * 24.0
    }

    /// El día debajo de un punto, contando desde el primero.
    pub fn dia_en(self, x: f32, y: f32) -> Option<u64> {
        let (ancho, alto) = self.celda();
        let (columna, semana) = ((x - 1.0) / ancho, (y - 31.0) / alto);
        let dentro = (0.0..7.0).contains(&columna) && (0.0..5.0).contains(&semana);
        dentro.then_some(semana as u64 * 7 + columna as u64)
    }
}

/// El día de una barra que quedó debajo del ratón al tomarla.
pub fn dia_de_barra(desde: NaiveDate, hasta: NaiveDate, parte: f32) -> NaiveDate {
    let dias = (hasta - desde).num_days().max(0) as f32 + 1.0;
    let cual = (parte * dias).floor().clamp(0.0, dias - 1.0);
    desde + Days::new(cual as u64)
}

#[cfg(test)]
mod pruebas {
    use nucleo::Estado;

    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    #[test]
    fn las_columnas_se_reparten_el_ancho_y_si_no_caben_se_corren() {
        let columnas: Vec<_> = Estado::TODOS
            .iter()
            .map(|e| (Destino::Estado(*e), vec![66.0, 61.0]))
            .collect();
        let anchas = tablero(1018.0, 750.0, false, 0.0, &columnas);
        assert_eq!(anchas[1].caja.x, anchas[0].caja.ancho + 10.0);
        assert_eq!(sobra(&anchas, 1018.0, 0.0), 0.0);
        let filas: Vec<_> = anchas[0].filas(&[66.0, 61.0]).collect();
        assert_eq!(filas, [43.0, 116.0]);
        assert_eq!(anchas[0].fondo, 42.0 + 66.0 + 7.0 + 61.0 + 2.0);

        let angostas = tablero(400.0, 750.0, true, 30.0, &columnas);
        assert_eq!(angostas[0].caja.x, -30.0);
        assert_eq!(sobra(&angostas, 400.0, 30.0), 3.0 * 164.0 + 16.0 - 400.0);
    }

    #[test]
    fn una_columna_llena_deja_sitio_para_agregar_y_se_desplaza() {
        let columnas = [(Destino::Estado(Estado::Hecha), vec![100.0; 5])];
        let tramo = &tablero(300.0, 300.0, false, 0.0, &columnas)[0];
        assert_eq!(tramo.fondo, 251.0);
        assert_eq!(tramo.desborda(), 530.0 - (251.0 - 42.0));
    }

    #[test]
    fn en_la_semana_ninguna_tarjeta_queda_cortada() {
        let altos = [60.0, 80.0, 60.0, 60.0, 100.0, 60.0];
        let armar = || {
            semana(
                1000.0,
                400.0,
                0,
                &[],
                &[(dia("2026-12-28"), None, altos.into())],
            )
        };
        for pide in [0.0_f32, 20.0, 70.0, 150.0, 1000.0] {
            let tramo = &mut armar()[1];
            let (corrido, faltan) = tramo.enteras(&altos, |tope| pide.min(tope));
            let cajas: Vec<_> = tramo
                .filas(&altos)
                .map(|y| y - corrido)
                .zip(altos)
                .collect();
            let enteras = cajas
                .iter()
                .filter(|(y, alto)| *y >= tramo.tope && y + alto <= tramo.fondo)
                .count();
            let tocan = cajas
                .iter()
                .filter(|(y, alto)| y + alto > tramo.tope && *y < tramo.fondo)
                .count();
            assert_eq!((enteras, faltan), (tocan, 6 - enteras), "con {pide}");
            assert!(enteras > 1 && tramo.fondo <= 400.0 - AGREGAR - FALTAN);
        }
        // Desplazada del todo se ve la última.
        let tramo = &mut armar()[1];
        let (corrido, _) = tramo.enteras(&altos, |tope| tope);
        let ultima = tramo.filas(&altos).last().unwrap() - corrido;
        assert!(ultima + 60.0 <= tramo.fondo);

        // Si caben todas no cambia nada.
        let mut tramos = semana(
            1000.0,
            800.0,
            0,
            &[],
            &[(dia("2026-12-28"), None, altos.into())],
        );
        let antes = tramos[1].clone();
        assert_eq!(tramos[1].enteras(&altos, |tope| tope), (0.0, 0));
        assert_eq!(tramos[1], antes);
    }

    #[test]
    fn el_mes_sabe_que_dia_hay_debajo() {
        let mes = Mes {
            ancho: 702.0,
            alto: 532.0,
        };
        let barra = mes.barra(1, 2, 3, 0);
        assert_eq!((barra.x, barra.ancho), (206.0, 190.0));
        assert_eq!(mes.dia_en(barra.x, barra.y), Some(9));
        assert_eq!(mes.dia_en(10.0, 10.0), None);
        assert_eq!(mes.dia_en(700.0, 530.0), Some(34));
    }

    #[test]
    fn una_barra_se_toma_por_el_dia_que_se_toca() {
        let (lunes, viernes) = (dia("2026-12-28"), dia("2027-01-01"));
        assert_eq!(dia_de_barra(lunes, viernes, 0.0), lunes);
        assert_eq!(dia_de_barra(lunes, viernes, 0.5), dia("2026-12-30"));
        assert_eq!(dia_de_barra(lunes, viernes, 1.0), viernes);
    }
}
