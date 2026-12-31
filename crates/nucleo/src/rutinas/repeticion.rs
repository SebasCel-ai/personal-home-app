//! Qué días se repite una rutina.

use std::ops::RangeInclusive;

use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::DiasSemana;
use crate::{Error, Resultado};

/// El lunes de la semana de ese día.
pub fn lunes(dia: NaiveDate) -> NaiveDate {
    dia - Days::new(dia.weekday().num_days_from_monday().into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeticion {
    /// Esos días, todas las semanas.
    Semana(DiasSemana),
    /// Esos días, cada tantas semanas desde la de `inicio`.
    Semanas {
        dias: DiasSemana,
        cada: u32,
        inicio: NaiveDate,
    },
    /// Cada tantos días desde `inicio`. Si uno se pasa, los demás no se corren.
    Dias { cada: u32, inicio: NaiveDate },
    /// Tantas veces por semana, de lunes a domingo, cualquier día.
    Veces(u32),
    /// Ese día del mes, o el último si el mes no lo tiene.
    Mes(u32),
    /// El primer lunes, el último viernes.
    MesSemana { cual: u32, dia: Weekday },
}

impl From<DiasSemana> for Repeticion {
    fn from(dias: DiasSemana) -> Self {
        Self::Semana(dias)
    }
}

impl Repeticion {
    pub const CADA_DIAS: RangeInclusive<u32> = 2..=60;
    pub const CADA_SEMANAS: RangeInclusive<u32> = 2..=12;
    /// Siete es todos los días.
    pub const VECES: RangeInclusive<u32> = 1..=6;
    pub const DEL_MES: RangeInclusive<u32> = 1..=31;
    /// De la primera a la cuarta, y [`ULTIMA`](Self::ULTIMA).
    pub const SEMANA_DEL_MES: RangeInclusive<u32> = 1..=5;
    pub const ULTIMA: u32 = 5;

    /// Si ese día es uno de los suyos. En las de tantas por semana, todos.
    pub fn incluye(self, dia: NaiveDate) -> bool {
        match self {
            Self::Semana(dias) => dias.incluye(dia.weekday()),
            Self::Semanas { dias, cada, inicio } => {
                let semanas = (lunes(dia) - lunes(inicio)).num_weeks();
                dias.incluye(dia.weekday()) && semanas >= 0 && semanas % i64::from(cada) == 0
            }
            Self::Dias { cada, inicio } => {
                let pasados = (dia - inicio).num_days();
                pasados >= 0 && pasados % i64::from(cada) == 0
            }
            Self::Veces(_) => true,
            Self::Mes(numero) => {
                let es_el_ultimo = (dia + Days::new(1)).day() == 1;
                dia.day() == numero || es_el_ultimo && dia.day() < numero
            }
            Self::MesSemana { cual, dia: suyo } => {
                dia.weekday() == suyo
                    && if cual == Self::ULTIMA {
                        (dia + Days::new(7)).month() != dia.month()
                    } else {
                        dia.day0() / 7 + 1 == cual
                    }
            }
        }
    }

    /// Los que vienen, contando `desde`.
    pub fn proximos(self, desde: NaiveDate) -> impl Iterator<Item = NaiveDate> {
        // Alcanza para tres de la más espaciada, aunque empiece en un año.
        let dias = desde.iter_days().take(1000);
        dias.filter(move |dia| self.incluye(*dia))
    }

    pub(super) fn revisar(self) -> Resultado<()> {
        let vale = match self {
            Self::Semana(dias) => !dias.vacio(),
            Self::Semanas { dias, cada, .. } => !dias.vacio() && Self::CADA_SEMANAS.contains(&cada),
            Self::Dias { cada, .. } => Self::CADA_DIAS.contains(&cada),
            Self::Veces(veces) => Self::VECES.contains(&veces),
            Self::Mes(numero) => Self::DEL_MES.contains(&numero),
            Self::MesSemana { cual, .. } => Self::SEMANA_DEL_MES.contains(&cual),
        };
        if vale {
            Ok(())
        } else {
            Err(Error::invalido("Elige al menos un día."))
        }
    }
}

/// Cómo se guarda, en columnas de `habitos_dias`.
pub(super) struct Columnas {
    pub tipo: String,
    pub dias: u8,
    pub cada: u32,
    pub inicio: Option<NaiveDate>,
    pub del_mes: Option<u32>,
}

impl From<Repeticion> for Columnas {
    fn from(repeticion: Repeticion) -> Self {
        let nueva = |tipo: &str, dias: DiasSemana, cada, inicio, del_mes| Self {
            tipo: tipo.into(),
            dias: dias.0,
            cada,
            inicio,
            del_mes,
        };
        let todos = DiasSemana::TODOS;
        match repeticion {
            Repeticion::Semana(dias) => nueva("semana", dias, 1, None, None),
            Repeticion::Semanas { dias, cada, inicio } => {
                nueva("semanas", dias, cada, Some(inicio), None)
            }
            Repeticion::Dias { cada, inicio } => nueva("dias", todos, cada, Some(inicio), None),
            Repeticion::Veces(veces) => nueva("veces", todos, veces, None, None),
            Repeticion::Mes(numero) => nueva("mes", todos, 1, None, Some(numero)),
            Repeticion::MesSemana { cual, dia } => {
                nueva("mes_semana", DiasSemana::de(&[dia]), 1, None, Some(cual))
            }
        }
    }
}

impl Columnas {
    /// `desde` es la fecha de su fila, por si falta la de inicio.
    pub fn leer(self, desde: NaiveDate) -> Repeticion {
        let dias = DiasSemana(self.dias);
        let cada = self.cada.max(1);
        let inicio = self.inicio.unwrap_or(desde);
        let del_mes = self.del_mes.unwrap_or(1);
        match self.tipo.as_str() {
            "semanas" => Repeticion::Semanas { dias, cada, inicio },
            "dias" => Repeticion::Dias { cada, inicio },
            "veces" => Repeticion::Veces(cada),
            "mes" => Repeticion::Mes(del_mes),
            "mes_semana" => Repeticion::MesSemana {
                cual: del_mes,
                dia: dias.lista().next().unwrap_or(Weekday::Mon),
            },
            _ => Repeticion::Semana(dias),
        }
    }
}
