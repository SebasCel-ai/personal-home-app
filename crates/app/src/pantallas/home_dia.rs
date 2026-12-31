//! Qué tareas salen en cada día de la tira de Home. Funciones puras.

use chrono::NaiveDate;
use nucleo::{Elemento, Estado, Fecha, elementos::reglas::Familia};

/// En la tira, hoy es 0, los seis días que siguen son 1 a 6 y al final van las
/// que no tienen fecha.
pub const SIN_FECHA: usize = 7;
const LUGARES: usize = SIN_FECHA + 1;

#[derive(Debug, Default)]
pub struct Dias<'a> {
    /// Sin terminar, en «Mi orden». Hoy incluye lo que está en proceso.
    por_dia: [Vec<&'a Elemento>; LUGARES],
    /// Las que se terminaron hoy.
    pub hechas: Vec<&'a Elemento>,
}

impl<'a> Dias<'a> {
    pub fn de(elementos: &'a [Elemento], hoy: NaiveDate) -> Self {
        let familia = Familia::de(elementos);
        let mut dias = Self::default();
        for tarea in elementos {
            let madres: Vec<&Elemento> = familia.madres(tarea).collect();
            if tarea.es_nota || madres.iter().any(|m| m.es_nota) {
                continue;
            }
            if tarea.estado == Estado::Hecha {
                if madres.is_empty() && tarea.hecha_dia == Some(hoy) {
                    dias.hechas.push(tarea);
                }
                continue;
            }
            for lugar in lugares(tarea, &madres, hoy) {
                dias.por_dia[lugar].push(tarea);
            }
        }
        dias
    }

    /// Todo lo de ese lugar, también lo que está en proceso.
    pub fn todas(&self, lugar: usize) -> &[&'a Elemento] {
        self.por_dia.get(lugar).map_or(&[], Vec::as_slice)
    }

    /// Lo que falta empezar, primero lo que quedó de ayer. Por fricción, lo más
    /// fácil arriba.
    pub fn por_hacer(&self, lugar: usize, hoy: NaiveDate, por_friccion: bool) -> Vec<&'a Elemento> {
        let en_curso = |t: &Elemento| lugar == 0 && t.estado == Estado::Proceso;
        let mut lista: Vec<_> = self.todas(lugar).to_vec();
        lista.retain(|t| !en_curso(t));
        lista.sort_by_key(|t| {
            // Sin indicar cuenta como normal.
            let friccion = t.friccion.map_or(2, |f| f.nivel());
            (!t.vencida(hoy), if por_friccion { friccion } else { 0 })
        });
        lista
    }
}

/// Dónde sale una tarea sin terminar. La de varios días sale en todos.
fn lugares(tarea: &Elemento, madres: &[&Elemento], hoy: NaiveDate) -> Vec<usize> {
    let en_curso = tarea.estado == Estado::Proceso;
    // Una subtarea sin fecha va con su tarea.
    if !madres.is_empty() && tarea.fecha == Fecha::Sin && !en_curso {
        return Vec::new();
    }
    let faltan = |dia: NaiveDate| (dia - hoy).num_days();
    let primero = match tarea.fecha.primer_dia() {
        _ if tarea.para_hoy(hoy) => Some(0),
        None => Some(SIN_FECHA),
        Some(dia) => usize::try_from(faltan(dia)).ok().filter(|d| *d < SIN_FECHA),
    };
    // Tampoco se repite el mismo día en que ya se ve una que la contiene.
    if let (Some(lugar), false) = (primero, en_curso) {
        let dia = hoy + chrono::Days::new(lugar as u64);
        let se_ve = |madre: &&Elemento| {
            let toca = if lugar == 0 {
                madre.para_hoy(hoy)
            } else {
                madre.toca(dia, dia)
            };
            madre.estado != Estado::Hecha && toca
        };
        if madres.iter().any(se_ve) {
            return Vec::new();
        }
    }
    let mut lugares: Vec<usize> = primero.into_iter().collect();
    if let Fecha::Rango { inicio, fin } = tarea.fecha {
        let ultimo = faltan(fin).min(SIN_FECHA as i64 - 1);
        let siguen = (faltan(inicio).max(1)..=ultimo).map(|dia| dia as usize);
        lugares.extend(siguen.filter(|dia| Some(*dia) != primero));
    }
    lugares
}

#[cfg(test)]
mod pruebas {
    use chrono::{Days, Local, TimeZone};
    use nucleo::{Almacen, Detalles, Friccion, Id, Momento};

    use super::*;

    fn ahora() -> Momento {
        Momento::desde(Local.with_ymd_and_hms(2026, 12, 28, 10, 37, 0).unwrap())
    }

    fn dia(mas: i64) -> NaiveDate {
        ahora().dia + chrono::TimeDelta::days(mas)
    }

    fn crear(almacen: &mut Almacen, titulo: &str, fecha: Fecha) -> Id {
        let detalles = Detalles {
            fecha,
            ..Detalles::default()
        };
        almacen.crear_tarea(titulo, detalles, &ahora()).unwrap().0
    }

    fn titulos(lista: &[&Elemento]) -> Vec<String> {
        lista.iter().map(|t| t.titulo.clone()).collect()
    }

    #[test]
    fn cada_tarea_sale_en_sus_dias() {
        let mut a = Almacen::en_memoria().unwrap();
        crear(&mut a, "Hoy", Fecha::Entrega(dia(0)));
        crear(&mut a, "De ayer", Fecha::Entrega(dia(-1)));
        crear(&mut a, "Rango", Fecha::rango(dia(-1), dia(2)));
        crear(&mut a, "Sin fecha", Fecha::Sin);
        crear(&mut a, "Lejos", Fecha::Entrega(dia(7)));
        let elementos = a.elementos().unwrap();
        let dias = Dias::de(&elementos, dia(0));
        assert_eq!(titulos(dias.todas(0)), ["Hoy", "De ayer", "Rango"]);
        assert_eq!(
            titulos(&dias.por_hacer(0, dia(0), false)),
            ["De ayer", "Hoy", "Rango"]
        );
        assert_eq!(titulos(dias.todas(1)), ["Rango"]);
        assert_eq!(titulos(dias.todas(2)), ["Rango"]);
        assert!(dias.todas(3).is_empty() && dias.todas(6).is_empty());
        assert_eq!(titulos(dias.todas(SIN_FECHA)), ["Sin fecha"]);
    }

    #[test]
    fn lo_que_esta_en_proceso_cuenta_hoy_pero_no_esta_por_hacer() {
        let mut a = Almacen::en_memoria().unwrap();
        let id = crear(&mut a, "Rango", Fecha::rango(dia(1), dia(3)));
        a.tomar(id, &ahora()).unwrap();
        let elementos = a.elementos().unwrap();
        let dias = Dias::de(&elementos, dia(0));
        assert_eq!(dias.todas(0).len(), 1);
        assert!(dias.por_hacer(0, dia(0), false).is_empty());
        assert_eq!(dias.por_hacer(1, dia(0), false).len(), 1);
    }

    #[test]
    fn una_subtarea_solo_sale_si_no_se_ve_su_tarea() {
        let mut a = Almacen::en_memoria().unwrap();
        let madre = crear(&mut a, "Madre", Fecha::Entrega(dia(2)));
        let suelta = a.crear_subtarea(madre, "Sin día", &ahora()).unwrap().0;
        let otra = a.crear_subtarea(madre, "Mañana", &ahora()).unwrap().0;
        let misma = a.crear_subtarea(madre, "El mismo", &ahora()).unwrap().0;
        for (id, mas) in [(otra, 1), (misma, 2)] {
            a.poner_fecha(id, Fecha::Entrega(dia(0) + Days::new(mas)), &ahora())
                .unwrap();
        }
        let elementos = a.elementos().unwrap();
        let dias = Dias::de(&elementos, dia(0));
        assert_eq!(titulos(dias.todas(1)), ["Mañana"]);
        assert_eq!(titulos(dias.todas(2)), ["Madre"]);
        assert!(dias.todas(SIN_FECHA).is_empty());

        a.tomar(suelta, &ahora()).unwrap();
        let elementos = a.elementos().unwrap();
        assert_eq!(titulos(Dias::de(&elementos, dia(0)).todas(0)), ["Sin día"]);
    }

    #[test]
    fn por_friccion_va_primero_lo_facil() {
        let mut a = Almacen::en_memoria().unwrap();
        for (titulo, friccion) in [
            ("Difícil", Some(Friccion::Dificil)),
            ("Sin indicar", None),
            ("Fácil", Some(Friccion::Facil)),
        ] {
            let id = crear(&mut a, titulo, Fecha::Entrega(dia(0)));
            a.poner_friccion(id, friccion, &ahora()).unwrap();
        }
        let elementos = a.elementos().unwrap();
        let lista = Dias::de(&elementos, dia(0)).por_hacer(0, dia(0), true);
        assert_eq!(titulos(&lista), ["Fácil", "Sin indicar", "Difícil"]);
    }
}
