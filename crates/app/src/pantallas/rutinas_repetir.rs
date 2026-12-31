//! El menú de cada cuánto se repite una rutina: qué está elegido, qué se puede
//! mover y qué queda al tocar cada cosa. Sin interfaz.

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{DiasSemana, Repeticion, rutinas::lunes};

use super::rutinas_frase::{DIAS, ORDINALES, proximo};

/// Un año: más lejos no se empieza.
const LEJOS: Days = Days::new(365);

// Los botones de arriba, en su orden.
const TODOS: i32 = 0;
const ENTRE_SEMANA: i32 = 1;
const DE_POR_MEDIO: i32 = 2;
const CIERTOS_DIAS: i32 = 3;
const OTRA: i32 = 4;

// Los de «Otra…».
const CADA_DIAS: i32 = 0;
const CADA_SEMANAS: i32 = 1;
const VECES: i32 = 2;
const CADA_MES: i32 = 3;

/// Qué botones están elegidos. No sale solo de la repetición: al quitar y poner
/// días se puede pasar por «Entre semana» sin que el menú cambie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elegido {
    pub comun: i32,
    /// El de «Otra…», o -1.
    pub otra: i32,
}

impl Elegido {
    pub fn de(repite: Repeticion) -> Self {
        let (comun, otra) = match repite {
            Repeticion::Semana(DiasSemana::TODOS) => (TODOS, -1),
            Repeticion::Semana(DiasSemana::LUNES_A_VIERNES) => (ENTRE_SEMANA, -1),
            Repeticion::Semana(_) => (CIERTOS_DIAS, -1),
            Repeticion::Dias { cada: 2, .. } => (DE_POR_MEDIO, -1),
            Repeticion::Dias { .. } => (OTRA, CADA_DIAS),
            Repeticion::Semanas { .. } => (OTRA, CADA_SEMANAS),
            Repeticion::Veces(_) => (OTRA, VECES),
            Repeticion::Mes(_) | Repeticion::MesSemana { .. } => (OTRA, CADA_MES),
        };
        Self { comun, otra }
    }

    /// Se abrió «Otra…» y aún no se elige cuál.
    pub fn falta(self) -> bool {
        self.comun == OTRA && self.otra < 0
    }

    /// Las letras de la semana se pueden tocar.
    pub fn con_letras(self) -> bool {
        self.comun == CIERTOS_DIAS || self.otra == CADA_SEMANAS
    }
}

fn solo(dia: NaiveDate) -> DiasSemana {
    DiasSemana::de(&[dia.weekday()])
}

/// Lo que queda al tocar un botón de arriba. Nada si solo muestra más opciones.
pub fn comun(cual: i32, antes: Repeticion, es_nueva: bool, hoy: NaiveDate) -> Option<Repeticion> {
    match cual {
        TODOS => Some(DiasSemana::TODOS.into()),
        ENTRE_SEMANA => Some(DiasSemana::LUNES_A_VIERNES.into()),
        DE_POR_MEDIO => Some(Repeticion::Dias {
            cada: 2,
            inicio: hoy,
        }),
        CIERTOS_DIAS => match antes {
            // Prender dos es más corto que apagar cinco.
            Repeticion::Semana(DiasSemana::TODOS) if es_nueva => Some(solo(hoy).into()),
            Repeticion::Semana(_) => None,
            Repeticion::Semanas { dias, .. } => Some(dias.into()),
            _ => Some(solo(hoy).into()),
        },
        _ => None,
    }
}

/// Lo que queda al tocar uno de «Otra…».
pub fn otra(cual: i32, antes: Repeticion, hoy: NaiveDate) -> Option<Repeticion> {
    match cual {
        CADA_DIAS => Some(Repeticion::Dias {
            cada: 3,
            inicio: hoy,
        }),
        CADA_SEMANAS => {
            let dias = match antes {
                Repeticion::Semana(dias) if dias != DiasSemana::TODOS && !dias.vacio() => dias,
                _ => solo(hoy),
            };
            let primero = Repeticion::from(dias).proximos(hoy).next();
            Some(Repeticion::Semanas {
                dias,
                cada: 2,
                inicio: primero.unwrap_or(hoy),
            })
        }
        VECES => Some(Repeticion::Veces(3)),
        CADA_MES => Some(Repeticion::Mes(hoy.day())),
        _ => None,
    }
}

/// Las dos formas de cada mes, el día fijo primero, según el próximo que toca.
/// Nada si no es de cada mes.
pub fn formas(repite: Repeticion, hoy: NaiveDate) -> Option<[Repeticion; 2]> {
    let dia = repite.proximos(hoy).next().unwrap_or(hoy);
    let (mut fijo, mut suelto) = (
        Repeticion::Mes(dia.day()),
        Repeticion::MesSemana {
            // El quinto lunes no existe todos los meses: es el último.
            cual: dia.day0() / 7 + 1,
            dia: dia.weekday(),
        },
    );
    match repite {
        Repeticion::Mes(_) => fijo = repite,
        Repeticion::MesSemana { .. } => suelto = repite,
        _ => return None,
    }
    Some([fijo, suelto])
}

/// Con ese día de la semana, o sin él.
pub fn alternar(repite: Repeticion, dia: chrono::Weekday) -> Option<Repeticion> {
    match repite {
        Repeticion::Semana(dias) => Some(dias.alternar(dia).into()),
        Repeticion::Semanas { dias, cada, inicio } => Some(Repeticion::Semanas {
            dias: dias.alternar(dia),
            cada,
            inicio,
        }),
        _ => None,
    }
}

/// Los días de la semana elegidos.
pub fn letras(repite: Repeticion) -> Option<DiasSemana> {
    match repite {
        Repeticion::Semana(dias) | Repeticion::Semanas { dias, .. } => Some(dias),
        _ => None,
    }
}

/// Una línea con − y +, y lo que queda al tocar cada uno.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paso {
    pub texto: &'static str,
    pub valor: String,
    pub menos: Option<Repeticion>,
    pub mas: Option<Repeticion>,
}

/// El siguiente y el anterior de un número que da la vuelta.
fn vuelta(numero: u32, hasta: u32) -> (u32, u32) {
    let menos = if numero <= 1 { hasta } else { numero - 1 };
    (menos, numero % hasta + 1)
}

/// `empieza` es cómo se llama el primer día que toca.
pub fn pasos(
    repite: Repeticion,
    elegido: Elegido,
    empieza: &'static str,
    hoy: NaiveDate,
) -> Vec<Paso> {
    let Some(proxima) = repite.proximos(hoy).next() else {
        return Vec::new();
    };
    let si = |rango: std::ops::RangeInclusive<u32>, numero: u32, nueva: Repeticion| {
        rango.contains(&numero).then_some(nueva)
    };
    let no_lejos = proxima < hoy + LEJOS;
    match repite {
        Repeticion::Semana(_) => Vec::new(),
        Repeticion::Dias { cada, .. } => {
            let con = |cada| {
                let nueva = Repeticion::Dias {
                    cada,
                    inicio: proxima,
                };
                si(Repeticion::CADA_DIAS, cada, nueva)
            };
            let desde = |inicio| Repeticion::Dias { cada, inicio };
            let mut pasos = vec![Paso {
                texto: empieza,
                valor: proximo(proxima, hoy),
                menos: (proxima > hoy).then(|| desde(proxima - Days::new(1))),
                mas: no_lejos.then(|| desde(proxima + Days::new(1))),
            }];
            // «Día de por medio» ya dice cada cuánto.
            if elegido.otra == CADA_DIAS {
                let paso = Paso {
                    texto: "Cada",
                    valor: format!("{cada} días"),
                    menos: con(cada - 1),
                    mas: con(cada + 1),
                };
                pasos.insert(0, paso);
            }
            pasos
        }
        Repeticion::Semanas { dias, cada, .. } => {
            let con = |cada, inicio| Repeticion::Semanas { dias, cada, inicio };
            let antes = con(cada, lunes(proxima) - Days::new(7));
            let se_adelanta = antes.proximos(hoy).next().is_some_and(|dia| dia < proxima);
            let semanas = |cada| si(Repeticion::CADA_SEMANAS, cada, con(cada, proxima));
            vec![
                Paso {
                    texto: "Cada",
                    valor: format!("{cada} semanas"),
                    menos: semanas(cada - 1),
                    mas: semanas(cada + 1),
                },
                Paso {
                    texto: empieza,
                    valor: proximo(proxima, hoy),
                    menos: se_adelanta.then_some(antes),
                    mas: no_lejos.then(|| con(cada, lunes(proxima) + Days::new(7))),
                },
            ]
        }
        Repeticion::Veces(veces) => {
            let con = |veces| si(Repeticion::VECES, veces, Repeticion::Veces(veces));
            vec![Paso {
                texto: "Por semana",
                valor: if veces == 1 {
                    "1 vez".into()
                } else {
                    format!("{veces} veces")
                },
                menos: con(veces - 1),
                mas: con(veces + 1),
            }]
        }
        Repeticion::Mes(numero) => {
            let (menos, mas) = vuelta(numero, *Repeticion::DEL_MES.end());
            vec![Paso {
                texto: "Día",
                valor: numero.to_string(),
                menos: Some(Repeticion::Mes(menos)),
                mas: Some(Repeticion::Mes(mas)),
            }]
        }
        Repeticion::MesSemana { cual, dia } => {
            let con = |cual, dia| Some(Repeticion::MesSemana { cual, dia });
            let (menos, mas) = vuelta(cual, Repeticion::ULTIMA);
            vec![
                Paso {
                    texto: "Cuál",
                    valor: ORDINALES[cual as usize - 1].into(),
                    menos: con(menos, dia),
                    mas: con(mas, dia),
                },
                Paso {
                    texto: "Día",
                    valor: DIAS[dia.num_days_from_monday() as usize].into(),
                    menos: con(cual, dia.pred()),
                    mas: con(cual, dia.succ()),
                },
            ]
        }
    }
}

#[cfg(test)]
mod pruebas {
    use chrono::Weekday::*;

    use super::*;

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    /// Un miércoles.
    fn hoy() -> NaiveDate {
        fecha("2026-12-30")
    }

    fn mover(repite: Repeticion, linea: usize, cuanto: i32) -> Option<Repeticion> {
        let paso = &pasos(repite, Elegido::de(repite), "Empieza", hoy())[linea];
        if cuanto < 0 { paso.menos } else { paso.mas }
    }

    fn valores(repite: Repeticion) -> Vec<String> {
        let pasos = pasos(repite, Elegido::de(repite), "Empieza", hoy());
        pasos.into_iter().map(|p| p.valor).collect()
    }

    #[test]
    fn cada_boton_deja_algo_que_se_reconoce() {
        let todos = Repeticion::from(DiasSemana::TODOS);
        for cual in [TODOS, ENTRE_SEMANA, DE_POR_MEDIO] {
            let queda = comun(cual, todos, true, hoy()).unwrap();
            assert_eq!(Elegido::de(queda).comun, cual);
        }
        for cual in 0..4 {
            let queda = otra(cual, todos, hoy()).unwrap();
            assert_eq!(
                Elegido::de(queda),
                Elegido {
                    comun: OTRA,
                    otra: cual
                }
            );
            assert_eq!(queda.proximos(hoy()).next(), Some(hoy()));
        }
        // Al editarla, mostrar sus días no la cambia.
        assert_eq!(comun(CIERTOS_DIAS, todos, false, hoy()), None);
        let solo_hoy = Some(DiasSemana::de(&[Wed]).into());
        assert_eq!(comun(CIERTOS_DIAS, todos, true, hoy()), solo_hoy);
        let veces = Repeticion::Veces(2);
        assert_eq!(comun(CIERTOS_DIAS, veces, false, hoy()), solo_hoy);
    }

    #[test]
    fn el_primer_dia_se_corre_desde_hoy() {
        let hoy = hoy();
        let medio = Repeticion::Dias {
            cada: 2,
            inicio: hoy,
        };
        assert_eq!(valores(medio), ["hoy"]);
        assert_eq!(mover(medio, 0, -1), None);
        let manana = mover(medio, 0, 1).unwrap();
        assert_eq!(valores(manana), ["mañana"]);
        assert_eq!(mover(manana, 0, -1), Some(medio));
        // Cambiar cada cuánto conserva el próximo día.
        let tres = Repeticion::Dias {
            cada: 3,
            inicio: fecha("2026-12-28"),
        };
        assert_eq!(valores(tres), ["3 días", "mañana"]);
        assert_eq!(valores(mover(tres, 0, 1).unwrap()), ["4 días", "mañana"]);
    }

    #[test]
    fn las_semanas_se_corren_de_una_en_una() {
        let dias = DiasSemana::de(&[Mon]);
        let lunes = otra(CADA_SEMANAS, dias.into(), hoy()).unwrap();
        assert_eq!(valores(lunes), ["2 semanas", "lun 4"]);
        assert_eq!(mover(lunes, 1, -1), None);
        let otra = mover(lunes, 1, 1).unwrap();
        assert_eq!(valores(otra), ["2 semanas", "lun 11"]);
        assert_eq!(valores(mover(otra, 1, -1).unwrap()), ["2 semanas", "lun 4"]);
        assert_eq!(mover(lunes, 0, -1), None);
    }

    #[test]
    fn el_mes_da_la_vuelta() {
        assert_eq!(mover(Repeticion::Mes(1), 0, -1), Some(Repeticion::Mes(31)));
        assert_eq!(mover(Repeticion::Mes(31), 0, 1), Some(Repeticion::Mes(1)));
        let [fijo, suelto] = formas(Repeticion::Mes(30), hoy()).unwrap();
        assert_eq!(fijo, Repeticion::Mes(30));
        assert_eq!(suelto, Repeticion::MesSemana { cual: 5, dia: Wed });
        assert_eq!(valores(suelto), ["último", "miércoles"]);
        let primero = mover(suelto, 0, 1).unwrap();
        assert_eq!(primero, Repeticion::MesSemana { cual: 1, dia: Wed });
        // El 6 de enero es el primer miércoles.
        assert_eq!(formas(primero, hoy()).unwrap()[0], Repeticion::Mes(6));
        assert_eq!(formas(Repeticion::Veces(3), hoy()), None);
    }

    #[test]
    fn las_veces_no_pasan_de_seis() {
        assert_eq!(mover(Repeticion::Veces(1), 0, -1), None);
        assert_eq!(mover(Repeticion::Veces(6), 0, 1), None);
        assert_eq!(valores(Repeticion::Veces(1)), ["1 vez"]);
    }

    #[test]
    fn sin_dias_no_hay_que_mover() {
        let vacia = Repeticion::Semanas {
            dias: DiasSemana::de(&[]),
            cada: 2,
            inicio: hoy(),
        };
        assert!(valores(vacia).is_empty());
    }
}
