//! La franja de «Tu día»: un punto por minuto, diez por columna, desde las 00:00
//! hasta las 04:00 del día siguiente.

use chrono::{NaiveTime, Timelike};
use nucleo::pomodoro::Tramo;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

pub const MINUTOS: i32 = 28 * 60;
/// El ancho del dibujo del diseño: diez unidades por columna, y diez puntos de
/// alto.
const ANCHO: f32 = MINUTOS as f32;

pub const fn columna(minuto: i32) -> f32 {
    (minuto / 10 * 10 + 5) as f32
}

pub fn minuto(hora: NaiveTime) -> i32 {
    hora.num_seconds_from_midnight() as i32 / 60
}

/// Un rato de pomodoros con las mismas tareas.
#[derive(Debug, Clone, PartialEq)]
pub struct Bloque {
    pub desde: i32,
    pub hasta: i32,
    pub nombres: Vec<String>,
    /// En fracciones del ancho.
    pub x: f32,
    pub ancho: f32,
}

/// Una tarea o rutina con hora, que aún no llega.
#[derive(Debug, Clone, PartialEq)]
pub struct Cita {
    pub minuto: i32,
    pub nombre: String,
    /// Su nombre se pone antes que los demás.
    pub elegida: bool,
}

/// El nombre de una cita, en la fila donde cabe.
#[derive(Debug, Clone, PartialEq)]
pub struct Etiqueta {
    pub minuto: i32,
    pub nombre: String,
    pub fila: i32,
    pub x: f32,
    pub ancho: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Franja {
    /// Nada si el día que se mira no es hoy.
    pub ahora: Option<i32>,
    ratos: Vec<(i32, i32, Vec<String>)>,
    citas: Vec<Cita>,
    pub bloques: Vec<Bloque>,
    pub etiquetas: Vec<Etiqueta>,
    /// Cuántas filas de nombres hay encima de los puntos.
    pub filas: i32,
    /// Los minutos en pomodoro.
    pub total: i32,
}

impl Franja {
    /// `citas` y `tramos` son los del día que se mira.
    pub fn nueva(ahora: Option<i32>, tramos: &[Tramo], mut citas: Vec<Cita>) -> Self {
        let desde = ahora.unwrap_or(0);
        citas.retain(|cita| cita.minuto > desde);
        citas.sort_by_key(|cita| cita.minuto);
        let ratos: Vec<_> = tramos
            .iter()
            .map(|tramo| {
                let inicio = tramo.desde.num_seconds_from_midnight() as i32;
                let fin = (inicio + tramo.segundos as i32) / 60;
                let nombres = if tramo.nombres.is_empty() {
                    vec!["Pomodoro".to_owned()]
                } else {
                    tramo.nombres.clone()
                };
                (inicio / 60, fin.min(MINUTOS), nombres)
            })
            .collect();
        let segundos: u32 = tramos.iter().map(|tramo| tramo.segundos).sum();
        let etiquetas = poner_etiquetas(&citas);
        let bloques = poner_bloques(&ratos, &etiquetas);
        let filas = etiquetas.iter().map(|e| e.fila + 1).max().unwrap_or(0);
        Self {
            ahora,
            filas: filas.max(i32::from(!ratos.is_empty())),
            total: segundos as i32 / 60,
            ratos,
            citas,
            bloques,
            etiquetas,
        }
    }

    /// Qué hay en ese minuto. Una cita ocupa su columna entera.
    pub fn quien(&self, minuto: i32) -> Option<String> {
        if self.ahora == Some(minuto) {
            return Some("Ahora".into());
        }
        let cita = self
            .citas
            .iter()
            .rev()
            .find(|c| c.minuto / 10 == minuto / 10);
        if let Some(cita) = cita {
            return Some(format!("{}, {}", cita.nombre, reloj(cita.minuto)));
        }
        let rato = self.ratos.iter().rev();
        rato.clone()
            .find(|(desde, hasta, _)| (*desde..*hasta).contains(&minuto))
            .map(|(_, _, nombres)| nombres.join(", "))
    }

    /// El dibujo, en pixeles de la pantalla. Con un trazo por punto habría que
    /// calcular 1680 círculos en cada cuadro de una animación.
    pub fn dibujar(&self, ancho: u32, alto: u32) -> Image {
        let mut imagen = SharedPixelBuffer::<Rgba8Pixel>::new(ancho, alto);
        let escala = ancho as f32 / ANCHO;
        let mut lienzo = Lienzo {
            puntos: imagen.make_mut_slice(),
            ancho: ancho as usize,
            alto: alto as usize,
        };
        for minuto in (0..MINUTOS).filter(|m| self.ahora != Some(*m)) {
            let vivido = self
                .ratos
                .iter()
                .any(|(a, b, _)| (*a..*b).contains(&minuto));
            let (color, grueso) = if vivido {
                ([0xBF, 0xC3, 0xD0], 6.6)
            } else if minuto < self.ahora.unwrap_or(0) {
                ([0x2B, 0x35, 0x61], 5.6)
            } else {
                ([0x26, 0x26, 0x26], 5.6)
            };
            let y = (minuto % 10 * 10 + 5) as f32;
            lienzo.punto(
                columna(minuto) * escala,
                y * escala,
                grueso / 2.0 * escala,
                color,
            );
        }
        for cita in &self.citas {
            let x = columna(cita.minuto) * escala;
            lienzo.barra(x, 11.0 * escala, [0x0A; 3]);
            lienzo.barra(x, 2.4 * escala, [0xB0; 3]);
        }
        Image::from_rgba8(imagen)
    }
}

/// "14:00". Después de medianoche sigue desde cero.
pub fn reloj(minuto: i32) -> String {
    format!("{:02}:{:02}", minuto / 60 % 24, minuto % 60)
}

/// "1 h 40 min"
pub fn dura(minutos: i32) -> String {
    let (horas, resto) = (minutos / 60, minutos % 60);
    match (horas, resto) {
        (0, _) => format!("{resto} min"),
        (_, 0) => format!("{horas} h"),
        _ => format!("{horas} h {resto} min"),
    }
}

/// Lo que ocupa un nombre, más o menos, en fracciones del ancho.
fn ancho(nombre: &str) -> f32 {
    (nombre.chars().count() as f32 * 0.37 + 1.0) / 100.0
}

/// Cada nombre va en la primera de tres filas donde no tapa a otro. Si no cabe
/// en ninguna, queda solo su raya.
fn poner_etiquetas(citas: &[Cita]) -> Vec<Etiqueta> {
    let mut orden: Vec<&Cita> = citas.iter().collect();
    orden.sort_by_key(|cita| (!cita.elegida, cita.minuto));
    let mut puestas: Vec<Etiqueta> = Vec::new();
    for cita in orden {
        let (x, suyo) = (columna(cita.minuto) / ANCHO, ancho(&cita.nombre));
        let choca = |fila: &i32| {
            puestas
                .iter()
                .any(|o| o.fila == *fila && x < o.x + ancho(&o.nombre) && o.x < x + suyo)
        };
        if let Some(fila) = (0..3).find(|fila| !choca(fila)) {
            puestas.push(Etiqueta {
                minuto: cita.minuto,
                nombre: cita.nombre.clone(),
                fila,
                x,
                ancho: (suyo + 0.02).min(1.0 - x),
            });
        }
    }
    puestas.sort_by_key(|etiqueta| etiqueta.minuto);
    puestas
}

/// Junta los ratos seguidos con las mismas tareas. Su nombre llega hasta donde
/// empieza el siguiente; si no cabe, no se pone.
fn poner_bloques(ratos: &[(i32, i32, Vec<String>)], etiquetas: &[Etiqueta]) -> Vec<Bloque> {
    let mut bloques: Vec<Bloque> = Vec::new();
    for (desde, hasta, nombres) in ratos {
        match bloques.last_mut() {
            Some(b) if b.nombres == *nombres && desde - b.hasta <= 20 => b.hasta = *hasta,
            _ => bloques.push(Bloque {
                desde: *desde,
                hasta: *hasta,
                nombres: nombres.clone(),
                x: (desde / 10 * 10) as f32 / ANCHO,
                ancho: 0.0,
            }),
        }
    }
    let mut topes: Vec<f32> = bloques.iter().map(|b| b.x).collect();
    topes.extend(etiquetas.iter().map(|e| e.x));
    topes.push(1.0);
    for bloque in &mut bloques {
        let siguientes = topes.iter().filter(|tope| **tope > bloque.x + 0.0001);
        bloque.ancho = siguientes.fold(1.0f32, |a, b| a.min(*b)) - bloque.x - 0.003;
    }
    bloques.retain(|bloque| bloque.ancho > 0.019);
    bloques
}

struct Lienzo<'a> {
    puntos: &'a mut [Rgba8Pixel],
    ancho: usize,
    alto: usize,
}

impl Lienzo<'_> {
    fn punto(&mut self, x: f32, y: f32, radio: f32, color: [u8; 3]) {
        let hasta = |c: f32, tope: usize| ((c + radio + 1.0).ceil().max(0.0) as usize).min(tope);
        let desde = |c: f32| (c - radio - 1.0).floor().max(0.0) as usize;
        for fila in desde(y)..hasta(y, self.alto) {
            for columna in desde(x)..hasta(x, self.ancho) {
                let (dx, dy) = (columna as f32 + 0.5 - x, fila as f32 + 0.5 - y);
                let cubre = (radio + 0.5 - dx.hypot(dy)).clamp(0.0, 1.0);
                self.poner(columna, fila, cubre, color);
            }
        }
    }

    /// De arriba abajo.
    fn barra(&mut self, x: f32, ancho: f32, color: [u8; 3]) {
        let (desde, hasta) = (x - ancho / 2.0, x + ancho / 2.0);
        for columna in desde.max(0.0) as usize..(hasta.ceil() as usize).min(self.ancho) {
            let c = columna as f32;
            let cubre = (hasta.min(c + 1.0) - desde.max(c)).clamp(0.0, 1.0);
            for fila in 0..self.alto {
                self.poner(columna, fila, cubre, color);
            }
        }
    }

    fn poner(&mut self, x: usize, y: usize, cubre: f32, color: [u8; 3]) {
        if cubre <= 0.0 {
            return;
        }
        let punto = &mut self.puntos[y * self.ancho + x];
        let antes = f32::from(punto.a) / 255.0;
        let total = cubre + antes * (1.0 - cubre);
        let mezcla = |nuevo: u8, viejo: u8| {
            let suma = f32::from(nuevo) * cubre + f32::from(viejo) * antes * (1.0 - cubre);
            (suma / total).round() as u8
        };
        *punto = Rgba8Pixel {
            r: mezcla(color[0], punto.r),
            g: mezcla(color[1], punto.g),
            b: mezcla(color[2], punto.b),
            a: (total * 255.0).round() as u8,
        };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tramo(hora: u32, minuto: u32, minutos: u32, nombres: &[&str]) -> Tramo {
        Tramo {
            dia: "2026-12-28".parse().unwrap(),
            desde: NaiveTime::from_hms_opt(hora, minuto, 0).unwrap(),
            segundos: minutos * 60,
            nombres: nombres.iter().map(|n| n.to_string()).collect(),
        }
    }

    fn cita(minuto: i32, nombre: &str) -> Cita {
        Cita {
            minuto,
            nombre: nombre.into(),
            elegida: false,
        }
    }

    #[test]
    fn junta_los_pomodoros_seguidos_y_suma_su_tiempo() {
        let tramos = [
            tramo(7, 5, 25, &["Lectura"]),
            tramo(7, 35, 25, &["Lectura"]),
            tramo(8, 50, 25, &["Redes"]),
            tramo(9, 50, 25, &["Caché", "Informe"]),
        ];
        let franja = Franja::nueva(Some(637), &tramos, vec![cita(840, "Medicamento")]);
        let nombres: Vec<_> = franja
            .bloques
            .iter()
            .map(|b| b.nombres[0].clone())
            .collect();
        assert_eq!(nombres, ["Lectura", "Redes", "Caché"]);
        assert_eq!(
            (franja.bloques[0].desde, franja.bloques[0].hasta),
            (425, 480)
        );
        assert_eq!(
            (franja.total, dura(franja.total).as_str()),
            (100, "1 h 40 min")
        );
        assert_eq!(franja.filas, 1);
        assert_eq!(franja.quien(600).as_deref(), Some("Caché, Informe"));
        assert_eq!(franja.quien(845).as_deref(), Some("Medicamento, 14:00"));
        assert_eq!(franja.quien(637).as_deref(), Some("Ahora"));
        assert_eq!(franja.quien(700), None);
    }

    #[test]
    fn las_citas_que_chocan_van_en_otra_fila() {
        let citas = vec![
            cita(840, "Medicamento"),
            cita(850, "Llamar al dentista"),
            cita(860, "Salir"),
            cita(870, "No cabe"),
            cita(600, "Ya pasó"),
        ];
        let franja = Franja::nueva(Some(637), &[], citas);
        let filas: Vec<_> = franja.etiquetas.iter().map(|e| e.fila).collect();
        assert_eq!(filas, [0, 1, 2]);
        assert_eq!(franja.filas, 3);
        // Su raya se dibuja aunque el nombre no quepa.
        assert_eq!(franja.quien(870).as_deref(), Some("No cabe, 14:30"));
        assert_eq!(franja.quien(600), None);
    }

    #[test]
    fn el_dibujo_deja_libre_el_minuto_de_ahora() {
        let franja = Franja::nueva(Some(15), &[], Vec::new());
        let imagen = franja.dibujar(1680, 100).to_rgba8().unwrap();
        let color = |minuto: i32| {
            let (x, y) = (columna(minuto) as usize, (minuto % 10 * 10 + 5) as usize);
            let punto = imagen.as_slice()[y * 1680 + x];
            (punto.r, punto.a)
        };
        assert_eq!(color(14), (0x2B, 255));
        assert_eq!(color(15).1, 0);
        assert_eq!(color(16), (0x26, 255));
    }
}
