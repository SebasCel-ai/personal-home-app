mod comun;

use comun::*;
use nucleo::{Ajustes, Letra};

#[test]
fn sin_guardar_nada_valen_los_predeterminados() {
    let ajustes = almacen().ajustes().unwrap();
    assert_eq!(ajustes, Ajustes::default());
    assert_eq!((ajustes.minutos_enfoque, ajustes.minutos_descanso), (25, 5));
    assert_eq!(ajustes.cerrar_desde.to_string(), "21:00:00");
    assert_eq!(ajustes.minutos_instagram, 20);
}

#[test]
fn se_guardan_y_se_leen_iguales() {
    let mut a = almacen();
    let ajustes = Ajustes {
        letra: Letra::Outfit,
        minutos_instagram: 30,
        sitios_bloqueados: vec!["tiktok.com".into(), "x.com".into()],
        sitios_tras_cierre: vec![],
        ..Ajustes::default()
    };
    a.guardar_ajustes(&ajustes, &manana()).unwrap();
    a.guardar_ajustes(&ajustes, &noche()).unwrap();
    assert_eq!(a.ajustes().unwrap(), ajustes);
}

#[test]
fn rechaza_mas_de_30_minutos_y_lo_que_no_es_un_dominio() {
    let mut a = almacen();
    let demasiado = Ajustes {
        minutos_instagram: 31,
        ..Ajustes::default()
    };
    assert!(a.guardar_ajustes(&demasiado, &manana()).is_err());

    for sitio in [
        "",
        "localhost",
        "https://x.com",
        "x.com/a",
        "x.com\n",
        "a b.com",
    ] {
        let ajustes = Ajustes {
            sitios_bloqueados: vec![sitio.into()],
            ..Ajustes::default()
        };
        assert!(a.guardar_ajustes(&ajustes, &manana()).is_err(), "{sitio:?}");
    }
    assert_eq!(a.ajustes().unwrap(), Ajustes::default());
}
