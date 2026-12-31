//! Las rutinas que no son de días fijos de la semana.

mod comun;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use comun::*;
use nucleo::{Almacen, DiasSemana, Id, Momento, Repeticion, Rutina, rutinas::EstadoDia::*};

fn fecha(texto: &str) -> NaiveDate {
    texto.parse().unwrap()
}

fn el(texto: &str) -> Momento {
    let antes = hoy();
    let dias = fecha(texto) - antes.dia;
    Momento {
        dia: fecha(texto),
        utc: antes.utc + dias,
        ..antes
    }
}

fn crear(a: &mut Almacen, repite: impl Into<Repeticion>, desde: &str) -> Id {
    a.crear_rutina("Correr", repite, None, &el(desde))
        .unwrap()
        .0
}

fn leer(a: &Almacen) -> Rutina {
    a.rutinas().unwrap().remove(0)
}

fn proximos(repite: Repeticion, desde: &str, cuantos: usize) -> Vec<String> {
    let dias = repite.proximos(fecha(desde)).take(cuantos);
    dias.map(|dia| dia.to_string()).collect()
}

#[test]
fn dia_de_por_medio_cruza_meses_anos_y_bisiestos() {
    let desde = |inicio: &str, cada| Repeticion::Dias {
        cada,
        inicio: fecha(inicio),
    };
    assert_eq!(
        proximos(desde("2026-12-28", 2), "2026-12-28", 4),
        ["2026-12-28", "2026-12-30", "2027-01-01", "2027-01-03"]
    );
    // 2028 es bisiesto y 2027 no.
    assert_eq!(
        proximos(desde("2028-02-27", 2), "2028-02-27", 3),
        ["2028-02-27", "2028-02-29", "2028-03-02"]
    );
    assert_eq!(
        proximos(desde("2027-02-27", 2), "2027-02-27", 3),
        ["2027-02-27", "2027-03-01", "2027-03-03"]
    );
    // Sigue contando desde el inicio, se mire desde donde se mire.
    assert_eq!(
        proximos(desde("2026-12-28", 3), "2027-01-01", 2),
        ["2027-01-03", "2027-01-06"]
    );
    // Antes de empezar no toca.
    assert_eq!(
        proximos(desde("2027-01-05", 2), "2026-12-28", 1),
        ["2027-01-05"]
    );
}

#[test]
fn si_un_dia_se_pasa_el_siguiente_no_se_corre() {
    let mut a = almacen();
    let inicio = fecha("2026-12-28");
    let id = crear(&mut a, Repeticion::Dias { cada: 2, inicio }, "2026-12-28");
    a.marcar_rutina(id, inicio, true, &el("2026-12-28"))
        .unwrap();
    let r = leer(&a);
    let hoy = fecha("2027-01-02");
    let estados: Vec<_> = inicio
        .iter_days()
        .take(7)
        .map(|dia| r.estado(dia, hoy))
        .collect();
    assert_eq!(
        estados,
        [Hecha, NoToca, SinHacer, NoToca, SinHacer, NoToca, Futuro]
    );
    assert!(r.toca(fecha("2027-01-03")));
    // Los días que no tocan no se cuentan ni se marcan.
    assert_eq!(r.del_mes(fecha("2026-12-31")), (1, 2));
    let ayer = a.marcar_rutina(id, fecha("2026-12-29"), true, &el("2027-01-02"));
    assert!(ayer.is_err());
}

#[test]
fn cada_dos_semanas_sigue_de_un_ano_al_otro() {
    let repite = |inicio: &str, cada| Repeticion::Semanas {
        dias: DiasSemana::de(&[Weekday::Mon, Weekday::Thu]),
        cada,
        inicio: fecha(inicio),
    };
    // La semana 53 de 2026 cruza enero.
    assert_eq!(
        proximos(repite("2026-12-28", 2), "2026-12-28", 5),
        [
            "2026-12-28",
            "2026-12-31",
            "2027-01-11",
            "2027-01-14",
            "2027-01-25"
        ]
    );
    // Cuenta la semana, no el día: empezar un miércoles incluye ese jueves.
    assert_eq!(
        proximos(repite("2026-12-30", 3), "2026-12-30", 3),
        ["2026-12-31", "2027-01-18", "2027-01-21"]
    );
}

#[test]
fn cada_mes_un_dia_fijo_o_el_ultimo_si_no_lo_tiene() {
    assert_eq!(
        proximos(Repeticion::Mes(31), "2027-12-31", 5),
        [
            "2027-12-31",
            "2028-01-31",
            "2028-02-29",
            "2028-03-31",
            "2028-04-30"
        ]
    );
    assert_eq!(
        proximos(Repeticion::Mes(29), "2027-02-01", 2),
        ["2027-02-28", "2027-03-29"]
    );
    assert_eq!(
        proximos(Repeticion::Mes(5), "2026-12-28", 2),
        ["2027-01-05", "2027-02-05"]
    );
}

#[test]
fn el_primer_lunes_y_el_ultimo_viernes() {
    let el = |cual, dia| Repeticion::MesSemana { cual, dia };
    assert_eq!(
        proximos(el(1, Weekday::Mon), "2026-12-28", 3),
        ["2027-01-04", "2027-02-01", "2027-03-01"]
    );
    // Enero de 2027 tiene cinco viernes, y febrero cuatro.
    assert_eq!(
        proximos(el(Repeticion::ULTIMA, Weekday::Fri), "2027-01-01", 3),
        ["2027-01-29", "2027-02-26", "2027-03-26"]
    );
    assert_eq!(
        proximos(el(4, Weekday::Fri), "2027-01-01", 2),
        ["2027-01-22", "2027-02-26"]
    );
    assert_eq!(
        proximos(el(Repeticion::ULTIMA, Weekday::Thu), "2026-12-01", 1),
        ["2026-12-31"]
    );
}

#[test]
fn tres_por_semana_sale_hasta_cumplirlas_aunque_la_semana_cruce_enero() {
    let mut a = almacen();
    // Del lunes 28 de diciembre al domingo 3 de enero.
    let id = crear(&mut a, Repeticion::Veces(3), "2026-12-21");
    for dia in ["2026-12-28", "2026-12-31"] {
        a.marcar_rutina(id, fecha(dia), true, &el(dia)).unwrap();
    }
    let viernes = fecha("2027-01-01");
    let r = leer(&a);
    assert_eq!(r.de_la_semana(viernes), Some((2, 3)));
    assert_eq!(r.estado(viernes, viernes), Pendiente);
    // Saltarse el martes no fue un fallo: quedaban días.
    assert_eq!(r.estado(fecha("2026-12-29"), viernes), NoToca);
    assert!(r.toca(fecha("2026-12-29")));

    a.marcar_rutina(id, viernes, true, &el("2027-01-01"))
        .unwrap();
    let r = leer(&a);
    assert_eq!(r.de_la_semana(viernes), Some((3, 3)));
    // Hoy sigue a la vista, hecha; mañana ya no toca y el lunes vuelve.
    assert!(r.toca(viernes) && !r.toca(fecha("2027-01-02")) && !r.toca(fecha("2027-01-03")));
    assert!(r.toca(fecha("2027-01-04")));
    assert_eq!(r.de_la_semana(fecha("2027-01-04")), Some((0, 3)));
    let cuarta = a.marcar_rutina(id, fecha("2027-01-02"), true, &el("2027-01-02"));
    assert!(cuarta.is_err());
}

#[test]
fn una_semana_sin_cumplir_falla_solo_en_los_ultimos_dias() {
    let mut a = almacen();
    // Empieza un jueves: esa semana no le exige nada.
    let id = crear(&mut a, Repeticion::Veces(3), "2026-12-17");
    a.marcar_rutina(id, fecha("2026-12-22"), true, &el("2026-12-22"))
        .unwrap();
    let r = leer(&a);
    let hoy = fecha("2026-12-28");
    let faltas = |desde: &str| -> Vec<u32> {
        let semana = fecha(desde).iter_days().take(7);
        semana
            .filter(|dia| r.estado(*dia, hoy) == SinHacer)
            .map(|dia| dia.day())
            .collect()
    };
    assert_eq!(faltas("2026-12-14"), Vec::<u32>::new());
    // Hizo una de tres: faltaron dos.
    assert_eq!(faltas("2026-12-21"), [26, 27]);
    assert_eq!(r.del_mes(hoy), (1, 3));
}

#[test]
fn cumplir_la_semana_con_un_dia_pasado_la_saca_de_en_proceso() {
    let mut a = almacen();
    let id = crear(&mut a, Repeticion::Veces(1), "2026-12-28");
    let hoy = el("2026-12-30");
    a.tomar(id, &hoy).unwrap();
    let cambio = a
        .marcar_rutina(id, fecha("2026-12-29"), true, &hoy)
        .unwrap();
    assert!(a.en_proceso(&hoy).unwrap().is_empty());
    a.deshacer(&cambio, &hoy).unwrap();
    assert_eq!(a.en_proceso(&hoy).unwrap().len(), 1);
}

#[test]
fn cambiar_la_repeticion_vale_desde_hoy_y_se_guarda() {
    let mut a = almacen();
    let id = crear(&mut a, DiasSemana::TODOS, "2026-12-21");
    let hoy = el("2026-12-28");
    a.marcar_rutina(id, hoy.dia, true, &hoy).unwrap();
    let inicio = fecha("2026-12-29");
    let antes = leer(&a);
    let mut cambio = None;
    for repite in [
        Repeticion::Semanas {
            dias: DiasSemana::FIN_DE_SEMANA,
            cada: 2,
            inicio,
        },
        Repeticion::Veces(4),
        Repeticion::Mes(31),
        Repeticion::MesSemana {
            cual: 2,
            dia: Weekday::Sun,
        },
        Repeticion::Dias { cada: 2, inicio },
    ] {
        cambio = Some(a.repetir_rutina(id, repite, &hoy).unwrap());
        assert_eq!(leer(&a).repite, repite);
    }
    let r = leer(&a);
    assert_eq!(r.historial.len(), 2);
    for atras in 1..=7 {
        let dia = hoy.dia - Days::new(atras);
        assert_eq!(r.estado(dia, hoy.dia), antes.estado(dia, hoy.dia));
    }
    // Lo hecho hoy no se pierde, aunque ya no toque.
    assert_eq!(r.estado(hoy.dia, hoy.dia), Hecha);
    assert!(!r.toca(hoy.dia) && r.toca(inicio));
    a.deshacer(&cambio.unwrap(), &hoy).unwrap();
    let vuelta = leer(&a).repite;
    assert!(matches!(vuelta, Repeticion::MesSemana { cual: 2, .. }));
}

#[test]
fn no_se_guarda_una_repeticion_imposible() {
    let mut a = almacen();
    let inicio = fecha("2026-12-28");
    let id = crear(&mut a, DiasSemana::TODOS, "2026-12-28");
    for repite in [
        Repeticion::Dias { cada: 0, inicio },
        Repeticion::Veces(0),
        Repeticion::Veces(8),
        Repeticion::Mes(32),
        Repeticion::MesSemana {
            cual: 0,
            dia: Weekday::Mon,
        },
        Repeticion::Semanas {
            dias: DiasSemana::de(&[]),
            cada: 2,
            inicio,
        },
    ] {
        assert!(a.repetir_rutina(id, repite, &hoy()).is_err());
    }
    assert_eq!(leer(&a).repite, DiasSemana::TODOS.into());
}
