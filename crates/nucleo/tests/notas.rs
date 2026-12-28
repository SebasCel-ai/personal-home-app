mod comun;

use comun::*;

#[test]
fn una_nota_se_crea_se_edita_y_se_borra() {
    let mut a = almacen();
    let id = a.crear_nota("Ideas", "Casa", "# Hola", &manana()).unwrap();
    a.guardar_nota(id, "Ideas", "", "[ ] pintar", &noche())
        .unwrap();

    let nota = a.notas().unwrap().remove(0);
    assert_eq!(
        (nota.carpeta.as_str(), nota.cuerpo.as_str()),
        ("", "[ ] pintar")
    );
    assert_eq!(nota.actualizado_en, noche().utc);

    a.borrar_nota(id, &noche()).unwrap();
    assert!(a.notas().unwrap().is_empty());
}
