mod comun;

use comun::*;
use nucleo::{Ajustes, Almacen};

fn error<T>(r: nucleo::Resultado<T>) -> String {
    r.err().unwrap().to_string()
}

fn sitios(a: &Almacen, mas: i64) -> Vec<String> {
    let bloqueo = a.bloqueo(dia(mas)).unwrap();
    bloqueo.sitios.into_iter().map(|s| s.dominio).collect()
}

#[test]
fn los_fijos_y_sus_subdominios_siempre_estan() {
    let mut a = almacen();
    let bloqueo = a.bloqueo(dia(0)).unwrap();
    assert!(bloqueo.bloquea("m.youtube.com") && bloqueo.bloquea("tiktok.com"));
    assert!(!bloqueo.bloquea("notyoutube.com"));
    assert!(a.alternar_sitio("tiktok.com", &hoy()).is_err());
}

#[test]
fn un_sitio_se_agrega_ya_y_se_quita_manana() {
    let mut a = almacen();
    let (dominio, _) = a
        .bloquear_sitio("https://www.X.com/inicio?a=1", &hoy())
        .unwrap();
    assert_eq!(dominio, "x.com");
    assert_eq!(
        error(a.bloquear_sitio("mobile.x.com", &hoy())),
        "Ya está bloqueado"
    );
    assert_eq!(
        error(a.bloquear_sitio("youtube.com", &hoy())),
        "Ya está bloqueado"
    );
    assert_eq!(
        error(a.bloquear_sitio("instagram.com", &hoy())),
        "Instagram se ajusta aquí abajo"
    );
    assert_eq!(
        error(a.bloquear_sitio("hola", &hoy())),
        "Escribe la dirección, como x.com"
    );

    a.alternar_sitio("x.com", &hoy()).unwrap();
    assert_eq!((sitios(&a, 0).len(), sitios(&a, 1).len()), (1, 0));
    a.alternar_sitio("x.com", &hoy()).unwrap();
    assert_eq!(sitios(&a, 1), ["x.com"]);

    a.alternar_sitio("x.com", &hoy()).unwrap();
    a.bloquear_sitio("reddit.com", &momento(2, 8, 0)).unwrap();
    a.bloquear_sitio("x.com", &momento(2, 9, 0)).unwrap();
    assert_eq!(sitios(&a, 2), ["reddit.com", "x.com"]);
}

#[test]
fn atrasar_el_reloj_no_acorta_la_espera() {
    let mut a = almacen();
    a.bloquear_sitio("x.com", &hoy()).unwrap();
    a.anotar_dia_visto(&momento(5, 8, 0)).unwrap();
    a.alternar_sitio("x.com", &hoy()).unwrap();
    assert_eq!(sitios(&a, 5), ["x.com"]);
    assert!(sitios(&a, 6).is_empty());
}

#[test]
fn instagram_se_afloja_una_vez_cada_dos_semanas() {
    let mut a = almacen();
    let instagram = |a: &Almacen| a.bloqueo(dia(0)).unwrap().instagram;
    assert_eq!((instagram(&a).minutos, instagram(&a).abre), (20, 19));
    a.cambiar_instagram(25, 19, &hoy()).unwrap();
    assert_eq!(instagram(&a).aflojar_desde, Some(dia(14)));
    // Endurecer sí se puede, y no alarga la espera.
    a.cambiar_instagram(10, 21, &momento(1, 8, 0)).unwrap();
    assert_eq!(instagram(&a).aflojar_desde, Some(dia(14)));
    assert!(a.cambiar_instagram(15, 21, &momento(13, 8, 0)).is_err());
    assert!(a.cambiar_instagram(10, 20, &momento(13, 8, 0)).is_err());
    a.cambiar_instagram(15, 20, &momento(14, 8, 0)).unwrap();
    assert_eq!(instagram(&a).aflojar_desde, Some(dia(28)));
    for (minutos, abre) in [(0, 20), (35, 20), (12, 20), (15, 24), (15, 11)] {
        assert!(
            a.cambiar_instagram(minutos, abre, &momento(40, 8, 0))
                .is_err()
        );
    }
    assert!(!instagram(&a).abierto(hora(19, 59)) && instagram(&a).abierto(hora(20, 0)));
}

#[test]
fn el_uso_se_suma_por_dia() {
    let mut a = almacen();
    a.sumar_instagram(60, &hoy()).unwrap();
    a.sumar_instagram(30, &hoy()).unwrap();
    assert_eq!(a.segundos_instagram(dia(0)).unwrap(), 90);
    assert_eq!(a.segundos_instagram(dia(1)).unwrap(), 0);
    a.sumar_sitio("b.com", 5, &hoy()).unwrap();
    a.sumar_sitio("a.com", 5, &hoy()).unwrap();
    a.sumar_sitio("a.com", 5, &hoy()).unwrap();
    let uso = a.sitios_del_dia(dia(0)).unwrap();
    assert_eq!((uso[0].dominio.as_str(), uso[0].segundos), ("a.com", 10));
}

#[test]
fn los_ajustes_respetan_sus_limites() {
    let mut a = almacen();
    let base = a.ajustes().unwrap();
    assert_eq!((base.en_proceso, base.trabajo, base.descanso), (3, 25, 5));
    let bueno = Ajustes {
        trabajo: 50,
        descanso: 10,
        ..base
    };
    a.guardar_ajustes(bueno, &hoy()).unwrap();
    assert_eq!(a.ajustes().unwrap(), bueno);
    for malo in [
        Ajustes {
            en_proceso: 0,
            ..base
        },
        Ajustes {
            en_proceso: 6,
            ..base
        },
        Ajustes {
            trabajo: 95,
            ..base
        },
        Ajustes {
            trabajo: 27,
            ..base
        },
        Ajustes {
            descanso: 0,
            ..base
        },
    ] {
        assert!(a.guardar_ajustes(malo, &hoy()).is_err());
    }
}

#[test]
fn las_direcciones_cortas_cuentan_y_las_parecidas_no() {
    let mut a = almacen();
    let bloqueo = a.bloqueo(dia(0)).unwrap();
    for dominio in ["youtu.be", "vm.tiktok.com", "vt.tiktok.com"] {
        assert!(bloqueo.bloquea(dominio), "{dominio}");
    }
    for dominio in ["miyoutu.be", "youtu.be.com", "mitiktok.com", "tiktok.co"] {
        assert!(!bloqueo.bloquea(dominio), "{dominio}");
    }
    assert_eq!(
        error(a.bloquear_sitio("https://youtu.be/abc", &hoy())),
        "Ya está bloqueado"
    );
    assert_eq!(
        error(a.bloquear_sitio("instagr.am", &hoy())),
        "Instagram se ajusta aquí abajo"
    );
}

#[test]
fn lo_gastado_sobrevive_a_cerrar_la_app() {
    let carpeta = std::env::temp_dir().join(format!("moon-uso-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let ruta = carpeta.join("moon.db");
    let mut a = Almacen::abrir(&ruta).unwrap();
    a.sumar_instagram(700, &hoy()).unwrap();
    drop(a);
    let mut a = Almacen::abrir(&ruta).unwrap();
    a.sumar_instagram(500, &hoy()).unwrap();
    assert_eq!(a.segundos_instagram(dia(0)).unwrap(), 1200);
    assert_eq!(a.segundos_instagram(dia(1)).unwrap(), 0);
    drop(a);
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn lo_que_se_puede_agregar_es_lo_que_se_bloquea() {
    let mut a = almacen();
    for (escrito, guardado) in [
        ("https://www.Ñandú.es/página", "ñandú.es"),
        ("xn--and-6ma2c.com", "ñandú.com"),
        // La tilde escrita aparte, como la dejan algunos teclados.
        ("cafe\u{301}.co:8080", "café.co"),
    ] {
        let (dominio, _) = a.bloquear_sitio(escrito, &hoy()).unwrap();
        assert_eq!(dominio, guardado, "{escrito}");
        assert!(a.bloqueo(dia(0)).unwrap().bloquea(guardado), "{escrito}");
    }
    assert_eq!(
        error(a.bloquear_sitio("xn--and-6ma2c.es", &hoy())),
        "Ya está bloqueado"
    );
    for malo in ["192.168.0.1", "http://10.0.0.2:8080/x", "x .com", "a..com"] {
        assert_eq!(
            error(a.bloquear_sitio(malo, &hoy())),
            "Escribe la dirección, como x.com",
            "{malo}"
        );
    }
}
