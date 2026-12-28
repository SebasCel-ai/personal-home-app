//! Cuenta el tiempo del sitio que está al frente. No consulta el reloj: quien
//! llama aporta los instantes.

use std::time::{Duration, Instant};

use chrono::NaiveDate;

/// Se revisa cada segundo. Un hueco mayor es que el equipo estuvo suspendido
/// o congelado, y ese tiempo no fue de uso.
const HUECO_MAXIMO: Duration = Duration::from_secs(5);

/// Tiempo de uso de un dominio en un día.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uso {
    pub dia: NaiveDate,
    pub dominio: String,
    pub segundos: u32,
    /// Gasta los minutos que se abren al cerrar el día.
    pub con_cupo: bool,
}

/// El sitio que se está usando ahora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitio {
    pub dominio: String,
    pub con_cupo: bool,
}

#[derive(Debug, Default)]
pub struct Medicion {
    actual: Option<(Sitio, NaiveDate, Instant)>,
    acumulado: Vec<(Sitio, NaiveDate, Duration)>,
}

impl Medicion {
    /// Suma lo transcurrido al sitio que estaba al frente y pasa a `sitio`.
    pub fn avanzar(&mut self, sitio: Option<Sitio>, dia: NaiveDate, ahora: Instant) {
        if let Some((anterior, su_dia, desde)) = self.actual.take() {
            let pasado = ahora.saturating_duration_since(desde);
            if pasado <= HUECO_MAXIMO {
                self.sumar(anterior, su_dia, pasado);
            }
        }
        self.actual = sitio.map(|sitio| (sitio, dia, ahora));
    }

    fn sumar(&mut self, sitio: Sitio, dia: NaiveDate, tiempo: Duration) {
        let igual = |(s, d, _): &&mut (Sitio, NaiveDate, Duration)| *s == sitio && *d == dia;
        match self.acumulado.iter_mut().find(igual) {
            Some((_, _, total)) => *total += tiempo,
            None => self.acumulado.push((sitio, dia, tiempo)),
        }
    }

    /// Segundos de cupo medidos hoy que aún no se han entregado.
    pub fn cupo_sin_entregar(&self, dia: NaiveDate) -> u32 {
        let total: Duration = self
            .acumulado
            .iter()
            .filter(|(sitio, d, _)| sitio.con_cupo && *d == dia)
            .map(|(_, _, tiempo)| *tiempo)
            .sum();
        total.as_secs() as u32
    }

    /// Entrega los segundos completos; la fracción queda para la próxima vez.
    pub fn tomar(&mut self) -> Vec<Uso> {
        let mut usos = Vec::new();
        for (sitio, dia, tiempo) in &mut self.acumulado {
            let segundos = tiempo.as_secs() as u32;
            if segundos > 0 {
                *tiempo -= Duration::from_secs(segundos.into());
                usos.push(Uso {
                    dia: *dia,
                    dominio: sitio.dominio.clone(),
                    segundos,
                    con_cupo: sitio.con_cupo,
                });
            }
        }
        // Una fracción de un sitio que ya no está al frente no vale la memoria.
        if self.acumulado.len() > 64 {
            self.acumulado.clear();
        }
        usos
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sitio(dominio: &str, con_cupo: bool) -> Option<Sitio> {
        Some(Sitio {
            dominio: dominio.into(),
            con_cupo,
        })
    }

    fn dia(numero: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 3, numero).unwrap()
    }

    fn resumen(usos: Vec<Uso>) -> Vec<(NaiveDate, String, u32)> {
        usos.into_iter()
            .map(|u| (u.dia, u.dominio, u.segundos))
            .collect()
    }

    #[test]
    fn el_tiempo_es_del_sitio_que_estaba_al_frente() {
        let mut m = Medicion::default();
        let t = Instant::now();
        let s = |n| t + Duration::from_millis(n);
        m.avanzar(sitio("docs.rs", false), dia(10), s(0));
        m.avanzar(sitio("docs.rs", false), dia(10), s(1500));
        m.avanzar(sitio("github.com", false), dia(10), s(2500));
        m.avanzar(None, dia(10), s(5500));
        m.avanzar(None, dia(10), s(9500));
        assert_eq!(
            resumen(m.tomar()),
            [
                (dia(10), "docs.rs".into(), 2),
                (dia(10), "github.com".into(), 3)
            ]
        );
    }

    #[test]
    fn las_fracciones_no_se_pierden_entre_entregas() {
        let mut m = Medicion::default();
        let t = Instant::now();
        let mut total = 0;
        for i in 0..=10 {
            m.avanzar(
                sitio("docs.rs", false),
                dia(10),
                t + Duration::from_millis(i * 900),
            );
            total += m.tomar().iter().map(|u| u.segundos).sum::<u32>();
        }
        assert_eq!(total, 9);
    }

    #[test]
    fn la_suspension_del_equipo_no_cuenta() {
        let mut m = Medicion::default();
        let t = Instant::now();
        m.avanzar(sitio("instagram.com", true), dia(10), t);
        m.avanzar(
            sitio("instagram.com", true),
            dia(10),
            t + Duration::from_secs(1),
        );
        let despierta = t + Duration::from_secs(8 * 3600);
        m.avanzar(sitio("instagram.com", true), dia(11), despierta);
        m.avanzar(None, dia(11), despierta + Duration::from_secs(2));
        assert_eq!(
            resumen(m.tomar()),
            [
                (dia(10), "instagram.com".into(), 1),
                (dia(11), "instagram.com".into(), 2)
            ]
        );
    }

    #[test]
    fn a_medianoche_el_cupo_empieza_de_cero() {
        let mut m = Medicion::default();
        let t = Instant::now();
        m.avanzar(sitio("instagram.com", true), dia(10), t);
        m.avanzar(
            sitio("instagram.com", true),
            dia(11),
            t + Duration::from_secs(4),
        );
        assert_eq!(m.cupo_sin_entregar(dia(10)), 4);
        assert_eq!(m.cupo_sin_entregar(dia(11)), 0);
        m.tomar();
        assert_eq!(m.cupo_sin_entregar(dia(10)), 0);
    }
}
