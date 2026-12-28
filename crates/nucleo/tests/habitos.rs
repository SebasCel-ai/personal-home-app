mod comun;

use chrono::Weekday;
use comun::*;
use nucleo::{DiasSemana, Error, habitos::EstadoDia};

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

#[test]
fn solo_un_dia_que_tocaba_cuenta_como_no_cumplido() {
    let mut a = almacen();
    let inicio = momento("2026-03-02T09:00:00-05:00"); // lunes
    let hoy = manana().dia; // martes 10
    let dias = DiasSemana::de(&[Weekday::Mon, Weekday::Tue]);
    let id = a.crear_habito("Leer", dias, &inicio).unwrap();
    a.marcar_habito(id, inicio.dia, true, &manana()).unwrap();

    let habito = a.habitos().unwrap().remove(0);
    let estado = |dia: &str| habito.estado(dia.parse().unwrap(), hoy);
    assert_eq!(estado("2026-02-24"), EstadoDia::NoTocaba); // aún no existía
    assert_eq!(estado("2026-03-02"), EstadoDia::Cumplido);
    assert_eq!(estado("2026-03-03"), EstadoDia::NoCumplido);
    assert_eq!(estado("2026-03-04"), EstadoDia::NoTocaba);
    assert_eq!(estado("2026-03-10"), EstadoDia::Pendiente);
    assert_eq!(estado("2026-03-11"), EstadoDia::Futuro);
}

#[test]
fn cambiar_los_dias_no_reescribe_el_pasado() {
    let mut a = almacen();
    let lunes = momento("2026-03-02T09:00:00-05:00");
    let solo_lunes = DiasSemana::de(&[Weekday::Mon]);
    let id = a.crear_habito("Leer", solo_lunes, &lunes).unwrap();
    a.editar_habito(id, "Leer más", DiasSemana::TODOS, &manana())
        .unwrap();

    let habito = a.habitos().unwrap().remove(0);
    assert_eq!(habito.nombre, "Leer más");
    assert_eq!(habito.dias, DiasSemana::TODOS);
    assert!(habito.toca(lunes.dia));
    assert!(!habito.toca("2026-03-03".parse().unwrap()));
    assert!(habito.toca(manana().dia));
}

#[test]
fn se_corrige_el_pasado_pero_no_el_futuro() {
    let mut a = almacen();
    let ahora = manana();
    let id = a.crear_habito("Leer", DiasSemana::TODOS, &ahora).unwrap();
    let ayer = ahora.dia.pred_opt().unwrap();
    a.marcar_habito(id, ayer, true, &ahora).unwrap();
    assert!(a.habitos().unwrap()[0].cumplido(ayer));

    let futuro = ahora.dia.succ_opt().unwrap();
    assert!(a.marcar_habito(id, futuro, true, &ahora).is_err());
    assert!(!a.habitos().unwrap()[0].cumplido(futuro));

    a.borrar_habito(id, &ahora).unwrap();
    let borrado = a.marcar_habito(id, ayer, false, &ahora);
    assert!(matches!(borrado, Err(Error::NoExiste)));
}

#[test]
fn se_reordenan_y_se_archivan_sin_perder_el_historial() {
    let mut a = almacen();
    let ahora = manana();
    let [uno, dos, tres] =
        ["uno", "dos", "tres"].map(|n| a.crear_habito(n, DiasSemana::TODOS, &ahora).unwrap());
    let orden = |a: &nucleo::Almacen| -> Vec<_> {
        let habitos = a.habitos().unwrap();
        habitos.into_iter().map(|h| h.id).collect()
    };
    a.mover_habito(tres, 0, &ahora).unwrap();
    assert_eq!(orden(&a), [tres, uno, dos]);
    a.mover_habito(tres, 99, &ahora).unwrap();
    assert_eq!(orden(&a), [uno, dos, tres]);

    a.marcar_habito(uno, ahora.dia, true, &ahora).unwrap();
    a.archivar_habito(uno, true, &ahora).unwrap();
    assert_eq!(orden(&a), [dos, tres]);
    let archivado = a.habitos_archivados().unwrap().remove(0);
    assert!(archivado.archivado && archivado.cumplido(ahora.dia));
    assert!(a.mover_habito(uno, 0, &ahora).is_err());

    a.archivar_habito(uno, false, &ahora).unwrap();
    assert_eq!(orden(&a), [dos, tres, uno]);
    assert!(a.habitos_archivados().unwrap().is_empty());
}
