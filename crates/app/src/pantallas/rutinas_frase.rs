//! Lo que dice Rutinas con palabras: los días, y qué va a pasar al crear una.

use chrono::{Datelike, Days, NaiveDate, NaiveTime, Weekday};
use nucleo::{DiasSemana, plegar};

use super::tareas_selector::HoraEscrita;
use crate::formato;

pub const LETRAS: [&str; 7] = ["L", "M", "X", "J", "V", "S", "D"];
/// En el orden de sus botones.
pub const ATAJOS: [DiasSemana; 3] = [
    DiasSemana::TODOS,
    DiasSemana::LUNES_A_VIERNES,
    DiasSemana::FIN_DE_SEMANA,
];

/// El primero es el lunes.
pub fn dia_semana(indice: i32) -> Option<Weekday> {
    u8::try_from(indice).ok()?.try_into().ok()
}

/// Los días elegidos, por su número.
fn elegidos(dias: DiasSemana) -> impl Iterator<Item = usize> {
    (0..7).filter(move |i| dia_semana(*i as i32).is_some_and(|dia| dias.incluye(dia)))
}

/// "LMXJV", o nada si son todos.
pub fn cada(dias: DiasSemana) -> String {
    if dias == DiasSemana::TODOS {
        return String::new();
    }
    elegidos(dias).map(|i| LETRAS[i]).collect()
}

/// "de lunes a viernes", "los lunes, miércoles y viernes"
fn cuando(dias: DiasSemana) -> String {
    const NOMBRES: [&str; 7] = [
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábados",
        "domingos",
    ];
    if dias == DiasSemana::TODOS {
        return "todos los días".into();
    }
    if dias == DiasSemana::LUNES_A_VIERNES {
        return "de lunes a viernes".into();
    }
    if dias == DiasSemana::FIN_DE_SEMANA {
        return "los fines de semana".into();
    }
    let nombres: Vec<_> = elegidos(dias).map(|i| NOMBRES[i]).collect();
    match &nombres[..] {
        [] => String::new(),
        [uno] => format!("los {uno}"),
        [varios @ .., ultimo] => format!("los {} y {ultimo}", varios.join(", ")),
    }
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

/// `hora` falta si vale cualquiera.
pub fn anunciar<'a>(
    nombre: &str,
    dias: DiasSemana,
    hora: Option<HoraEscrita>,
    mut otras: impl Iterator<Item = &'a str>,
    hoy: NaiveDate,
) -> Anuncio {
    let error = |frase: &str| Anuncio {
        frase: frase.into(),
        es_error: true,
        se_puede: false,
    };
    // Como lo compara el almacén: los espacios de más no cuentan.
    let nombre = plegar(&nombre.split_whitespace().collect::<Vec<_>>().join(" "));
    if !nombre.is_empty() && otras.any(|otra| plegar(otra) == nombre) {
        return error("Ya tienes una rutina con ese nombre.");
    }
    if dias.vacio() {
        return error("Elige al menos un día.");
    }
    let leida = hora.map(leer);
    if leida == Some(Leida::Mal) {
        return error("Esa hora no existe. Prueba con 18:00.");
    }
    let a_las = match leida {
        Some(Leida::Hora(hora)) => format!(", a las {}", formato::hora(hora)),
        _ => String::new(),
    };
    let espera = (0..7).find(|i| dias.incluye((hoy + Days::new(*i)).weekday()));
    let empieza = match espera {
        Some(0) => "hoy".into(),
        Some(1) => "mañana".into(),
        otra => {
            let dia = hoy + Days::new(otra.unwrap_or_default());
            format!("el {}", formato::largo(dia).to_lowercase())
        }
    };
    Anuncio {
        frase: format!("Se repite {}{a_las}. Empieza {empieza}.", cuando(dias)),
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

    /// El lunes 28 de diciembre de 2026.
    fn anuncio(nombre: &str, dias: &[Weekday], hora: Option<HoraEscrita>) -> Anuncio {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        let otras = ["Inglés"].into_iter();
        anunciar(nombre, DiasSemana::de(dias), hora, otras, hoy)
    }

    #[test]
    fn la_frase_dice_los_dias_la_hora_y_cuando_empieza() {
        for (dias, escrita, dice) in [
            (
                &[Mon, Wed, Fri][..],
                Some("1800"),
                "Se repite los lunes, miércoles y viernes, a las 18:00. Empieza hoy.",
            ),
            (
                &[Mon, Tue, Wed, Thu, Fri, Sat, Sun],
                None,
                "Se repite todos los días. Empieza hoy.",
            ),
            (
                &[Mon, Tue, Wed, Thu, Fri],
                Some("7"),
                "Se repite de lunes a viernes, a las 07:00. Empieza hoy.",
            ),
            (
                &[Sat, Sun],
                None,
                "Se repite los fines de semana. Empieza el sábado 2.",
            ),
            (&[Tue], None, "Se repite los martes. Empieza mañana."),
            (
                &[Sun],
                None,
                "Se repite los domingos. Empieza el domingo 3.",
            ),
        ] {
            let suyo = anuncio("Leer", dias, escrita.map(hora));
            assert_eq!(suyo.frase, dice);
            assert!(suyo.se_puede && !suyo.es_error);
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
        assert_eq!(error(anuncio("Leer", &[], None)), "Elige al menos un día.");
        let mal = error(anuncio("Leer", &[Mon], Some(hora(":30"))));
        assert_eq!(mal, "Esa hora no existe. Prueba con 18:00.");
        // Sin nombre, o con la hora por escribir, espera sin reclamar.
        for a_medias in [
            anuncio(" ", &[Mon], None),
            anuncio("Leer", &[Mon], Some(hora(""))),
        ] {
            assert!(!a_medias.se_puede && !a_medias.es_error);
        }
    }

    #[test]
    fn los_dias_van_en_letras_si_no_son_todos() {
        assert_eq!(cada(DiasSemana::TODOS), "");
        assert_eq!(cada(DiasSemana::LUNES_A_VIERNES), "LMXJV");
        assert_eq!(cada(DiasSemana::de(&[Sun, Wed])), "XD");
    }
}
