use chrono::NaiveDate;
use nucleo::notas::fechas::{resolver, separar};

fn dia(texto: &str) -> NaiveDate {
    texto.parse().unwrap()
}

#[test]
fn reconoce_la_fecha_al_final() {
    for (linea, titulo, fecha) in [
        ("Comprar pan hoy", "Comprar pan", "hoy"),
        ("Comprar pan MAÑANA ", "Comprar pan", "manana"),
        ("Comprar pan, manana", "Comprar pan", "manana"),
        ("Llamar a Ana el viernes", "Llamar a Ana", "viernes"),
        ("Informe para el Miércoles", "Informe", "miercoles"),
        ("Informe para mañana", "Informe", "manana"),
        ("Regar este sabado", "Regar", "sabado"),
        ("Pagar 2026-03-10", "Pagar", "2026-03-10"),
        (
            "Preparar la reunión para el lunes",
            "Preparar la reunión",
            "lunes",
        ),
    ] {
        assert_eq!(separar(linea), (titulo, Some(fecha.into())), "{linea}");
    }
}

#[test]
fn lo_que_no_es_una_fecha_se_queda_en_el_titulo() {
    for linea in [
        "",
        "hoy",
        "el viernes",
        "para mañana",
        "Para el lunes",
        "Regar por la mañana",
        "Correr esta mañana",
        "Llamar pasado mañana",
        "Yoga cada lunes",
        "Yoga los martes",
        "Preparar la reunión del lunes",
        "Leer el periódico de hoy",
        "Reservar hotel hasta el domingo",
        "Llamar lunes o martes",
        "Hoy comprar pan",
        "Comprar pan mañanas",
        "Pagar 2026-02-30",
        "Pagar 2026-3-1",
        "Pagar 10/03/2026",
        "Pagar ٢٠٢٦-٠٣-١٠",
    ] {
        assert_eq!(separar(linea), (linea, None), "{linea}");
    }
}

#[test]
fn los_dias_de_la_semana_son_siempre_los_proximos() {
    // 2026-03-10 es martes.
    let martes = dia("2026-03-10");
    for (palabra, esperado) in [
        ("hoy", "2026-03-10"),
        ("manana", "2026-03-11"),
        ("miercoles", "2026-03-11"),
        ("domingo", "2026-03-15"),
        ("lunes", "2026-03-16"),
        ("martes", "2026-03-17"),
        ("2020-02-29", "2020-02-29"),
    ] {
        assert_eq!(resolver(palabra, martes), Some(dia(esperado)), "{palabra}");
    }
    assert_eq!(
        resolver("manana", dia("2026-12-31")),
        Some(dia("2027-01-01"))
    );
    assert_eq!(
        resolver("manana", dia("2028-02-28")),
        Some(dia("2028-02-29"))
    );
    assert_eq!(resolver("nunca", martes), None);
}
