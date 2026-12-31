//! Lo que dice Rutinas con palabras: los días, y qué va a pasar al crear una.

use chrono::{Datelike, NaiveDate, NaiveTime, Weekday};
use nucleo::{DiasSemana, Repeticion, Rutina, plegar};

use super::tareas_selector::HoraEscrita;
use crate::formato;

pub const LETRAS: [&str; 7] = ["L", "M", "X", "J", "V", "S", "D"];
pub const DIAS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
pub const ORDINALES: [&str; 5] = ["primer", "segundo", "tercer", "cuarto", "último"];

/// El primero es el lunes.
pub fn dia_semana(indice: i32) -> Option<Weekday> {
    u8::try_from(indice).ok()?.try_into().ok()
}

/// "LMXJV"
fn letras(dias: DiasSemana) -> String {
    let dias = dias.lista();
    dias.map(|dia| LETRAS[dia.num_days_from_monday() as usize])
        .collect()
}

fn el_dia(cual: u32, dia: Weekday) -> String {
    let ordinal = ORDINALES[(cual as usize).clamp(1, 5) - 1];
    format!("{ordinal} {}", DIAS[dia.num_days_from_monday() as usize])
}

/// Bajo el nombre, en la tabla: "LMXJV", "cada 2 días", o nada si son todos.
/// Las de tantas por semana dicen cuántas van en la de ese día.
pub fn cada(rutina: &Rutina, dia: NaiveDate) -> String {
    match rutina.repite {
        Repeticion::Semana(DiasSemana::TODOS) => String::new(),
        Repeticion::Semana(dias) => letras(dias),
        Repeticion::Semanas { dias, cada, .. } => format!("{} cada {cada} sem", letras(dias)),
        Repeticion::Dias { cada, .. } => format!("cada {cada} días"),
        Repeticion::Veces(veces) => match rutina.de_la_semana(dia) {
            Some((van, son)) => format!("{van}/{son} por semana"),
            None => format!("{veces} por semana"),
        },
        Repeticion::Mes(numero) => format!("día {numero}"),
        Repeticion::MesSemana { cual, dia } => el_dia(cual, dia),
    }
}

/// Su botón al editarla: "Día de por medio". Nada si son días de la semana,
/// que se ven como letras.
pub fn boton(repite: Repeticion) -> String {
    match repite {
        Repeticion::Semana(_) => String::new(),
        Repeticion::Semanas { dias, cada, .. } => format!("{} cada {cada} semanas", letras(dias)),
        Repeticion::Dias { cada: 2, .. } => "Día de por medio".into(),
        Repeticion::Dias { cada, .. } => format!("Cada {cada} días"),
        Repeticion::Veces(1) => "1 vez por semana".into(),
        Repeticion::Veces(veces) => format!("{veces} veces por semana"),
        _ => format!("{} de cada mes", del_mes(repite)),
    }
}

/// "El día 15", "El primer lunes"
pub fn del_mes(repite: Repeticion) -> String {
    match repite {
        Repeticion::Mes(numero) => format!("El día {numero}"),
        Repeticion::MesSemana { cual, dia } => format!("El {}", el_dia(cual, dia)),
        _ => String::new(),
    }
}

/// A la derecha de su nombre, fuera de la tabla: "2/3 18:00".
pub fn al_lado(rutina: &Rutina, hoy: NaiveDate) -> String {
    let cuenta = rutina.de_la_semana(hoy);
    let cuenta = cuenta.map(|(van, son)| format!("{van}/{son}"));
    let hora = rutina.hora.map(formato::hora);
    [cuenta, hora]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

/// "hoy", "mañana", "vie 1", "15 ene"
pub fn proximo(dia: NaiveDate, hoy: NaiveDate) -> String {
    let recorta = |nombre: &str| nombre.to_lowercase().chars().take(3).collect::<String>();
    match (dia - hoy).num_days() {
        0 => "hoy".into(),
        1 => "mañana".into(),
        2..14 => {
            let nombre = DIAS[dia.weekday().num_days_from_monday() as usize];
            format!("{} {}", recorta(nombre), dia.day())
        }
        _ => format!("{} {}", dia.day(), recorta(formato::mes(dia))),
    }
}

/// "Hoy, vie 1, dom 3"
pub fn proximos(repite: Repeticion, hoy: NaiveDate) -> String {
    if let Repeticion::Veces(veces) = repite {
        return format!("Cada día hasta cumplir {veces} por semana");
    }
    let dias = repite.proximos(hoy).take(3);
    let linea = dias.map(|dia| proximo(dia, hoy)).collect::<Vec<_>>();
    let linea = linea.join(", ");
    let mut letras = linea.chars();
    letras.next().map_or_else(String::new, |primera| {
        primera.to_uppercase().chain(letras).collect()
    })
}

/// Lo que se alcanzó a escribir de una hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leida {
    Nada,
    /// Minutos sin hora.
    Mal,
    /// Sin minutos es en punto.
    Hora(NaiveTime),
}

pub fn leer(escrita: HoraEscrita) -> Leida {
    let (hora, minuto) = escrita.partes();
    match (hora.parse(), minuto.parse::<u32>()) {
        (Ok(hora), minuto) => {
            NaiveTime::from_hms_opt(hora, minuto.unwrap_or(0), 0).map_or(Leida::Mal, Leida::Hora)
        }
        (Err(_), Ok(_)) => Leida::Mal,
        (Err(_), Err(_)) => Leida::Nada,
    }
}

/// Qué va a pasar con la rutina que se está creando.
#[derive(Debug, PartialEq, Eq)]
pub struct Anuncio {
    pub frase: String,
    pub es_error: bool,
    pub se_puede: bool,
}

/// `repite` falta si aún no se elige, y `hora` si vale cualquiera.
pub fn anunciar<'a>(
    nombre: &str,
    repite: Option<Repeticion>,
    hora: Option<HoraEscrita>,
    mut otras: impl Iterator<Item = &'a str>,
    hoy: NaiveDate,
) -> Anuncio {
    let falta = |frase: &str| Anuncio {
        frase: frase.into(),
        es_error: false,
        se_puede: false,
    };
    let error = |frase: &str| Anuncio {
        es_error: true,
        ..falta(frase)
    };
    // Como lo compara el almacén: los espacios de más no cuentan.
    let nombre = plegar(&nombre.split_whitespace().collect::<Vec<_>>().join(" "));
    if !nombre.is_empty() && otras.any(|otra| plegar(otra) == nombre) {
        return error("Ya tienes una rutina con ese nombre.");
    }
    let Some(repite) = repite else {
        return falta("Elige cada cuánto");
    };
    let linea = proximos(repite, hoy);
    if linea.is_empty() {
        return falta("Elige al menos un día");
    }
    let leida = hora.map(leer);
    if leida == Some(Leida::Mal) {
        return error("Esa hora no existe. Prueba con 18:00.");
    }
    Anuncio {
        frase: linea,
        es_error: false,
        se_puede: !nombre.is_empty() && leida != Some(Leida::Nada),
    }
}

#[cfg(test)]
mod pruebas {
    use Weekday::*;

    use super::*;

    fn hora(teclas: &str) -> HoraEscrita {
        let mut hora = HoraEscrita::default();
        for tecla in teclas.chars() {
            hora.tecla(&tecla.to_string());
        }
        hora
    }

    fn fecha(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    /// El miércoles 30 de diciembre de 2026.
    fn hoy() -> NaiveDate {
        fecha("2026-12-30")
    }

    fn anuncio(nombre: &str, dias: &[Weekday], hora: Option<HoraEscrita>) -> Anuncio {
        let otras = ["Inglés"].into_iter();
        let repite = Some(DiasSemana::de(dias).into());
        anunciar(nombre, repite, hora, otras, hoy())
    }

    #[test]
    fn la_linea_dice_los_proximos_dias() {
        let medio = |inicio| Repeticion::Dias {
            cada: 2,
            inicio: fecha(inicio),
        };
        for (repite, dice) in [
            (DiasSemana::TODOS.into(), "Hoy, mañana, vie 1"),
            (DiasSemana::LUNES_A_VIERNES.into(), "Hoy, mañana, vie 1"),
            (medio("2026-12-30"), "Hoy, vie 1, dom 3"),
            (medio("2026-12-31"), "Mañana, sáb 2, lun 4"),
            (Repeticion::Mes(31), "Mañana, 31 ene, 28 feb"),
            (
                Repeticion::MesSemana { cual: 1, dia: Mon },
                "Lun 4, 1 feb, 1 mar",
            ),
            (Repeticion::Veces(3), "Cada día hasta cumplir 3 por semana"),
        ] {
            assert_eq!(proximos(repite, hoy()), dice);
        }
    }

    #[test]
    fn dice_que_falta_para_crearla() {
        let error = |anuncio: Anuncio| {
            assert!(anuncio.es_error && !anuncio.se_puede);
            anuncio.frase
        };
        let repetida = error(anuncio("  ingles ", &[Mon], None));
        assert_eq!(repetida, "Ya tienes una rutina con ese nombre.");
        let mal = error(anuncio("Leer", &[Mon], Some(hora(":30"))));
        assert_eq!(mal, "Esa hora no existe. Prueba con 18:00.");
        // Lo que falta por escribir o elegir espera sin reclamar.
        for a_medias in [
            anuncio(" ", &[Mon], None),
            anuncio("Leer", &[Mon], Some(hora(""))),
            anuncio("Leer", &[], None),
            anunciar("Leer", None, None, [].into_iter(), hoy()),
        ] {
            assert!(!a_medias.se_puede && !a_medias.es_error);
            assert!(!a_medias.frase.is_empty());
        }
        assert!(anuncio("Leer", &[Mon], Some(hora("7"))).se_puede);
    }

    #[test]
    fn cada_repeticion_se_dice_corto() {
        for (repite, dice) in [
            (
                Repeticion::Dias {
                    cada: 2,
                    inicio: hoy(),
                },
                "Día de por medio",
            ),
            (
                Repeticion::Dias {
                    cada: 5,
                    inicio: hoy(),
                },
                "Cada 5 días",
            ),
            (
                Repeticion::Semanas {
                    dias: DiasSemana::de(&[Sun, Wed]),
                    cada: 2,
                    inicio: hoy(),
                },
                "XD cada 2 semanas",
            ),
            (Repeticion::Veces(3), "3 veces por semana"),
            (Repeticion::Mes(15), "El día 15 de cada mes"),
            (
                Repeticion::MesSemana { cual: 5, dia: Fri },
                "El último viernes de cada mes",
            ),
            (DiasSemana::TODOS.into(), ""),
        ] {
            assert_eq!(boton(repite), dice);
        }
    }
}
