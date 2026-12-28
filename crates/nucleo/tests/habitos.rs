mod comun;

use chrono::Weekday;
use comun::*;
use nucleo::{DiasSemana, Error};

#[test]
fn un_habito_toca_solo_en_sus_dias_y_se_puede_desmarcar() {
    let mut a = almacen();
    let ahora = manana(); // martes
    let dias = DiasSemana::de(&[Weekday::Tue, Weekday::Sun]);
    let id = a.crear_habito("Caminar", dias, &ahora).unwrap();

    a.marcar_habito(id, ahora.dia, true, &ahora).unwrap();
    a.marcar_habito(id, ahora.dia, true, &ahora).unwrap();
    let habito = a.habitos().unwrap().remove(0);
    assert!(habito.toca(ahora.dia));
    assert!(!habito.toca(ahora.dia.succ_opt().unwrap()));
    assert_eq!(habito.cumplidos.len(), 1);

    a.marcar_habito(id, ahora.dia, false, &ahora).unwrap();
    assert!(!a.habitos().unwrap()[0].cumplido(ahora.dia));

    a.borrar_habito(id, &ahora).unwrap();
    assert!(a.habitos().unwrap().is_empty());
}

#[test]
fn un_habito_necesita_nombre_y_algun_dia() {
    let mut a = almacen();
    let sin_nombre = a.crear_habito(" ", DiasSemana::TODOS, &manana());
    assert!(matches!(sin_nombre, Err(Error::TextoVacio)));
    let sin_dias = a.crear_habito("Leer", DiasSemana::de(&[]), &manana());
    assert!(matches!(sin_dias, Err(Error::AjusteInvalido(_))));
}
