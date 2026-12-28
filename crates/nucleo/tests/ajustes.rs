mod comun;

use comun::*;
use nucleo::{
    Ajustes, Almacen, Error, Letra, Momento,
    ajustes::{Cambio, reglas::dominio_de},
};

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
        minutos_enfoque: 50,
        minutos_instagram: 10,
        sitios_bloqueados: vec!["tiktok.com".into(), "youtube.com".into(), "x.com".into()],
        ..Ajustes::default()
    };
    a.guardar_ajustes(&ajustes, &manana()).unwrap();
    a.guardar_ajustes(&ajustes, &noche()).unwrap();
    assert_eq!(vigentes(&a, &noche()), ajustes);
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

fn vigentes(almacen: &Almacen, ahora: &Momento) -> Ajustes {
    almacen.ajustes_vigentes(ahora.dia).unwrap()
}

/// Cambia algo sobre lo vigente, como hace la pantalla.
fn guardar(almacen: &mut Almacen, ahora: &Momento, cambio: impl FnOnce(&mut Ajustes)) {
    let mut ajustes = vigentes(almacen, ahora);
    cambio(&mut ajustes);
    almacen.guardar_ajustes(&ajustes, ahora).unwrap();
}

fn dia(numero: u32) -> Momento {
    momento(&format!("2026-03-{numero:02}T09:00:00-05:00"))
}

fn sitios(lista: &[&str]) -> Vec<String> {
    lista.iter().map(|s| s.to_string()).collect()
}

#[test]
fn endurecer_vale_al_instante() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.minutos_instagram = 5;
        x.cerrar_desde = "22:00:00".parse().unwrap();
        x.sitios_bloqueados.push("x.com".into());
    });
    let hoy = vigentes(&a, &dia(10));
    assert_eq!(hoy.minutos_instagram, 5);
    assert_eq!(hoy.cerrar_desde.to_string(), "22:00:00");
    assert_eq!(
        hoy.sitios_bloqueados,
        ["tiktok.com", "youtube.com", "x.com"]
    );
    assert!(a.ajustes_pendientes(dia(10).dia).unwrap().is_empty());
}

#[test]
fn aflojar_vale_al_cambiar_el_dia() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.minutos_instagram = 30;
        x.cerrar_desde = "20:00:00".parse().unwrap();
        x.sitios_bloqueados = sitios(&["tiktok.com"]);
        x.sitios_tras_cierre.clear();
    });
    let casi_medianoche = momento("2026-03-10T23:59:59-05:00");
    assert_eq!(vigentes(&a, &casi_medianoche), Ajustes::default());
    let pendientes = a.ajustes_pendientes(dia(10).dia).unwrap();
    assert_eq!(pendientes.len(), 4);
    assert!(pendientes.iter().all(|p| p.desde == dia(11).dia));

    let medianoche = momento("2026-03-11T00:00:00-05:00");
    let despues = vigentes(&a, &medianoche);
    assert_eq!(despues.minutos_instagram, 30);
    assert_eq!(despues.cerrar_desde.to_string(), "20:00:00");
    assert_eq!(despues.sitios_bloqueados, ["tiktok.com"]);
    assert!(despues.sitios_tras_cierre.is_empty());
    assert!(a.ajustes_pendientes(medianoche.dia).unwrap().is_empty());
}

#[test]
fn en_un_mismo_guardado_cada_cambio_sigue_su_regla() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.letra = Letra::Geist;
        x.minutos_instagram = 10;
        x.cerrar_desde = "20:00:00".parse().unwrap();
        x.sitios_bloqueados = sitios(&["tiktok.com", "x.com"]);
    });
    let hoy = vigentes(&a, &dia(10));
    assert_eq!(hoy.letra, Letra::Geist);
    assert_eq!(hoy.minutos_instagram, 10);
    assert_eq!(hoy.cerrar_desde.to_string(), "21:00:00");
    assert_eq!(
        hoy.sitios_bloqueados,
        ["tiktok.com", "youtube.com", "x.com"]
    );
    let cambios: Vec<_> = a
        .ajustes_pendientes(dia(10).dia)
        .unwrap()
        .into_iter()
        .map(|p| p.cambio)
        .collect();
    assert_eq!(
        cambios,
        [
            Cambio::QuitarBloqueado("youtube.com".into()),
            Cambio::CerrarDesde("20:00:00".parse().unwrap()),
        ]
    );
}

#[test]
fn guardar_otra_cosa_conserva_lo_pendiente_y_su_fecha() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| x.minutos_instagram = 30);
    guardar(&mut a, &dia(10), |x| x.letra = Letra::Outfit);
    assert_eq!(a.ajustes_pendientes(dia(10).dia).unwrap().len(), 1);

    // Ya vigente, otro guardado no lo pierde.
    guardar(&mut a, &dia(12), |x| x.letra = Letra::Geist);
    assert_eq!(vigentes(&a, &dia(12)).minutos_instagram, 30);
}

#[test]
fn endurecer_descarta_lo_que_se_habia_aflojado() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| x.minutos_instagram = 30);
    guardar(&mut a, &dia(10), |x| x.minutos_instagram = 5);
    assert!(a.ajustes_pendientes(dia(10).dia).unwrap().is_empty());
    assert_eq!(vigentes(&a, &dia(11)).minutos_instagram, 5);
}

#[test]
fn se_puede_cancelar_lo_pendiente() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.minutos_instagram = 30;
        x.sitios_bloqueados = sitios(&["tiktok.com"]);
    });
    let pendientes = a.ajustes_pendientes(dia(10).dia).unwrap();
    for pendiente in &pendientes {
        a.cancelar_pendiente(pendiente.id, &dia(10)).unwrap();
    }
    assert_eq!(pendientes.len(), 2);
    assert_eq!(vigentes(&a, &dia(11)), Ajustes::default());
    let otra_vez = a.cancelar_pendiente(pendientes[0].id, &dia(10));
    assert!(matches!(otra_vez, Err(Error::NoExiste)));
}

#[test]
fn atrasar_el_reloj_no_adelanta_un_cambio() {
    let mut a = almacen();
    a.anotar_dia_visto(&dia(10)).unwrap();
    // Con el reloj en el 8, "mañana" sería el 9: ya habría pasado al volver.
    guardar(&mut a, &dia(8), |x| x.minutos_instagram = 30);
    assert_eq!(vigentes(&a, &dia(8)).minutos_instagram, 20);
    assert_eq!(vigentes(&a, &dia(10)).minutos_instagram, 20);
    assert_eq!(
        a.ajustes_pendientes(dia(10).dia).unwrap()[0].desde,
        dia(11).dia
    );
    assert_eq!(vigentes(&a, &dia(11)).minutos_instagram, 30);
}

#[test]
fn atrasar_el_reloj_devuelve_el_bloqueo_que_valia() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.sitios_bloqueados = sitios(&["tiktok.com"]);
    });
    assert_eq!(vigentes(&a, &dia(11)).sitios_bloqueados, ["tiktok.com"]);
    assert_eq!(vigentes(&a, &dia(10)), Ajustes::default());
    // Endurecer sigue valiendo al instante aunque el reloj esté atrasado.
    guardar(&mut a, &dia(9), |x| x.minutos_instagram = 0);
    assert_eq!(vigentes(&a, &dia(9)).minutos_instagram, 0);
}

#[test]
fn cambiar_un_sitio_por_su_subdominio_afloja_y_al_reves_no() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.sitios_bloqueados = sitios(&["tiktok.com", "m.youtube.com"]);
    });
    assert_eq!(
        vigentes(&a, &dia(10)).sitios_bloqueados,
        ["tiktok.com", "youtube.com", "m.youtube.com"]
    );
    assert_eq!(
        vigentes(&a, &dia(11)).sitios_bloqueados,
        ["tiktok.com", "m.youtube.com"]
    );
    guardar(&mut a, &dia(11), |x| {
        x.sitios_bloqueados = sitios(&["tiktok.com", "youtube.com"]);
    });
    assert_eq!(
        vigentes(&a, &dia(11)).sitios_bloqueados,
        ["tiktok.com", "youtube.com"]
    );
}

#[test]
fn pasar_instagram_a_siempre_bloqueado_vale_al_instante_y_al_reves_no() {
    let mut a = almacen();
    guardar(&mut a, &dia(10), |x| {
        x.sitios_bloqueados.push("instagram.com".into());
        x.sitios_tras_cierre.clear();
    });
    assert!(a.ajustes_pendientes(dia(10).dia).unwrap().is_empty());
    assert!(vigentes(&a, &dia(10)).sitios_tras_cierre.is_empty());

    guardar(&mut a, &dia(10), |x| *x = Ajustes::default());
    let hoy = vigentes(&a, &dia(10));
    assert!(hoy.sitios_bloqueados.contains(&"instagram.com".into()));
    assert_eq!(vigentes(&a, &dia(11)), Ajustes::default());
}

#[test]
fn de_una_direccion_pegada_queda_solo_el_dominio() {
    for (texto, dominio) in [
        ("https://www.YouTube.com/watch?v=abc#t=1", "youtube.com"),
        (" x.com ", "x.com"),
        (
            "http://yo:clave@m.ejemplo.com.co:8080/a@b",
            "m.ejemplo.com.co",
        ),
        ("reddit.com?x=http://otro.com", "reddit.com"),
        ("www.com", "www.com"),
        ("ejemplo.com.", "ejemplo.com"),
    ] {
        assert_eq!(dominio_de(texto).as_deref(), Some(dominio), "{texto}");
    }
    for texto in ["", "hola", "https://", "a b.com", "http://localhost:3000"] {
        assert_eq!(dominio_de(texto), None, "{texto}");
    }
}

#[test]
fn la_copia_tiene_todo_y_no_pisa_otro_archivo() {
    let carpeta = std::env::temp_dir().join(format!("quiet-home-{}", nucleo::Id::nuevo()));
    std::fs::create_dir(&carpeta).unwrap();
    let copia = carpeta.join("copia.db");
    let mut a = Almacen::abrir(&carpeta.join("original.db")).unwrap();
    guardar(&mut a, &dia(10), |x| x.letra = Letra::Outfit);

    a.copiar_en(&copia).unwrap();
    assert!(a.copiar_en(&copia).is_err());
    let abierta = Almacen::abrir(&copia).unwrap();
    assert_eq!(vigentes(&abierta, &dia(10)).letra, Letra::Outfit);
    drop((a, abierta));
    std::fs::remove_dir_all(&carpeta).unwrap();
}

#[test]
fn tiktok_no_se_puede_quitar() {
    let mut a = almacen();
    for lista in [&["youtube.com"][..], &["m.tiktok.com"], &[]] {
        let pedidos = Ajustes {
            sitios_bloqueados: sitios(lista),
            ..Ajustes::default()
        };
        let error = a.guardar_ajustes(&pedidos, &dia(10)).unwrap_err();
        assert!(error.to_string().contains("TikTok"));
    }
    assert!(a.ajustes_pendientes(dia(10).dia).unwrap().is_empty());
    assert_eq!(vigentes(&a, &dia(12)), Ajustes::default());
}

/// Una versión anterior sí dejaba quitarlo.
#[test]
fn tiktok_vuelve_si_una_version_anterior_lo_quito() {
    let ruta = std::env::temp_dir().join(format!("quiet-home-tiktok-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&ruta);
    let mut a = Almacen::abrir(&ruta).unwrap();
    guardar(&mut a, &dia(10), |x| x.minutos_instagram = 5);
    let cruda = rusqlite::Connection::open(&ruta).unwrap();
    cruda
        .execute_batch(
            "INSERT INTO ajustes_pendientes (id, tipo, valor, desde, actualizado_en)
             VALUES ('00000000-0000-0000-0000-000000000001', 'bloqueado', 'tiktok.com',
                '2026-03-11', '2026-03-10 14:00:00+00:00');",
        )
        .unwrap();
    assert!(a.ajustes_pendientes(dia(10).dia).unwrap().is_empty());
    let todos = ["tiktok.com", "youtube.com"];
    assert_eq!(vigentes(&a, &dia(12)).sitios_bloqueados, todos);
    cruda
        .execute("UPDATE ajustes SET sitios_bloqueados = 'youtube.com'", [])
        .unwrap();
    assert_eq!(vigentes(&a, &dia(12)).sitios_bloqueados, todos);
    drop((a, cruda));
    for resto in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{resto}", ruta.display()));
    }
}
