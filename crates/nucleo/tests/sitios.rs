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
