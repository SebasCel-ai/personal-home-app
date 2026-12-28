mod comun;

use comun::*;

#[test]
fn el_tiempo_se_suma_por_dominio_y_dia() {
    let mut a = almacen();
    a.sumar_sitio("github.com", 40, &manana()).unwrap();
    a.sumar_sitio("github.com", 20, &noche()).unwrap();
    a.sumar_sitio("docs.rs", 90, &noche()).unwrap();
    a.sumar_sitio("docs.rs", 5, &momento("2026-03-11T08:00:00-05:00"))
        .unwrap();

    let sitios = a.sitios_del_dia(manana().dia).unwrap();
    let resumen: Vec<_> = sitios
        .iter()
        .map(|s| (s.dominio.as_str(), s.segundos))
        .collect();
    assert_eq!(resumen, [("docs.rs", 90), ("github.com", 60)]);
}

#[test]
fn volver_a_cerrar_el_dia_no_renueva_el_cupo() {
    let mut a = almacen();
    a.cerrar_dia(&noche()).unwrap();
    a.sumar_instagram(20 * 60, &noche()).unwrap();
    assert!(a.cerrar_dia(&noche()).is_err());
    let hoy = a.registro_de_hoy(&noche()).unwrap();
    assert_eq!(hoy.segundos_instagram, 20 * 60);

    // El día siguiente empieza sin cerrar y con el cupo completo.
    let siguiente = a
        .registro_de_hoy(&momento("2026-03-11T00:00:01-05:00"))
        .unwrap();
    assert!(!siguiente.cerrado());
    assert_eq!(siguiente.segundos_instagram, 0);
}
