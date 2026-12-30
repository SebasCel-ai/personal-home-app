mod comun;

use comun::*;
use nucleo::{
    Ajustes, Almacen, Detalles, DiasSemana, Elemento, Error, Estado, Fecha, Id, elementos::reglas,
};

fn con_fecha(a: &mut Almacen, titulo: &str, fecha: Fecha) -> Id {
    let detalles = Detalles {
        fecha,
        ..Detalles::default()
    };
    a.crear_tarea(titulo, detalles, &hoy()).unwrap().0
}

fn leer(a: &Almacen, id: Id) -> Elemento {
    a.elemento(id).unwrap()
}

#[test]
fn solo_el_titulo_es_obligatorio() {
    let mut a = almacen();
    assert!(matches!(
        a.crear_tarea("  ", Detalles::default(), &hoy()),
        Err(Error::TextoVacio)
    ));
    let id = tarea(&mut a, " Comprar\npan ");
    let t = leer(&a, id);
    assert_eq!(t.titulo, "Comprar pan");
    assert_eq!((t.fecha, t.friccion, t.proyecto), (Fecha::Sin, None, None));
    assert_eq!(t.estado, Estado::Pendiente);
}

#[test]
fn una_hora_sin_fecha_es_de_hoy_y_quitar_la_fecha_quita_la_hora() {
    let mut a = almacen();
    let id = tarea(&mut a, "Dentista");
    a.poner_hora(id, Some(hora(16, 0)), &hoy()).unwrap();
    assert_eq!(leer(&a, id).fecha, Fecha::Entrega(dia(0)));
    a.poner_fecha(id, Fecha::rango(dia(5), dia(2)), &hoy())
        .unwrap();
    let t = leer(&a, id);
    assert_eq!(
        (t.fecha.inicio(), t.fecha.fin()),
        (Some(dia(2)), Some(dia(5)))
    );
    assert_eq!(t.hora, Some(hora(16, 0)));
    a.poner_fecha(id, Fecha::Sin, &hoy()).unwrap();
    assert_eq!(leer(&a, id).hora, None);
}

#[test]
fn mover_un_rango_lo_corre_entero() {
    let mut a = almacen();
    let id = con_fecha(&mut a, "Exposición", Fecha::rango(dia(1), dia(3)));
    a.mover_a_dia(id, Some(dia(6)), dia(2), &hoy()).unwrap();
    assert_eq!(leer(&a, id).fecha, Fecha::rango(dia(5), dia(7)));
    a.mover_a_dia(id, None, dia(5), &hoy()).unwrap();
    assert_eq!(leer(&a, id).fecha, Fecha::Sin);
}

#[test]
fn mover_a_otro_dia_lo_que_esta_en_proceso_lo_devuelve() {
    let mut a = almacen();
    let id = con_fecha(&mut a, "Informe", Fecha::Entrega(dia(0)));
    a.tomar(id, &hoy()).unwrap();
    let deshacer = a.mover_a_dia(id, Some(dia(1)), dia(0), &hoy()).unwrap();
    assert_eq!(leer(&a, id).estado, Estado::Pendiente);
    a.deshacer(&deshacer, &hoy()).unwrap();
    let t = leer(&a, id);
    assert_eq!(
        (t.estado, t.fecha),
        (Estado::Proceso, Fecha::Entrega(dia(0)))
    );
}

#[test]
fn que_toca_hoy_y_que_quedo_de_ayer() {
    let mut a = almacen();
    let ayer = con_fecha(&mut a, "Ayer", Fecha::Entrega(dia(-1)));
    let rango = con_fecha(&mut a, "Rango", Fecha::rango(dia(-1), dia(2)));
    let luego = con_fecha(&mut a, "Luego", Fecha::Entrega(dia(3)));
    let sin = tarea(&mut a, "Sin fecha");
    let para_hoy = |a: &Almacen, id| leer(a, id).para_hoy(dia(0));
    assert!(leer(&a, ayer).vencida(dia(0)) && para_hoy(&a, ayer));
    assert!(!leer(&a, rango).vencida(dia(0)) && para_hoy(&a, rango));
    assert!(!para_hoy(&a, luego) && !para_hoy(&a, sin));
    a.tomar(sin, &hoy()).unwrap();
    assert!(para_hoy(&a, sin));
    a.cambiar_estado(ayer, Estado::Hecha, &hoy()).unwrap();
    let hecha = leer(&a, ayer);
    assert!(!hecha.vencida(dia(0)) && hecha.toca(dia(0), dia(0)) && !hecha.toca(dia(-1), dia(-1)));
}

#[test]
fn una_subtarea_puede_pasarse_de_su_tarea() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Bloqueo");
    a.poner_fecha(id, Fecha::rango(dia(0), dia(4)), &hoy())
        .unwrap();
    let hija = hijas(&a, id)[0].id;
    a.poner_fecha(hija, Fecha::Entrega(dia(6)), &hoy()).unwrap();
    assert!(leer(&a, hija).se_pasa_de(&leer(&a, id)));
    a.poner_fecha(hija, Fecha::Entrega(dia(4)), &hoy()).unwrap();
    assert!(!leer(&a, hija).se_pasa_de(&leer(&a, id)));
}

#[test]
fn en_proceso_tiene_un_limite_entre_tareas_y_rutinas() {
    let mut a = almacen();
    let ids = ["Uno", "Dos", "Tres"].map(|n| tarea(&mut a, n));
    let rutina = a
        .crear_rutina("Inglés", DiasSemana::TODOS, None, &hoy())
        .unwrap()
        .0;
    a.tomar(ids[1], &momento(0, 9, 0)).unwrap();
    a.tomar(rutina, &momento(0, 9, 5)).unwrap();
    a.tomar(ids[0], &momento(0, 9, 10)).unwrap();
    let orden: Vec<Id> = a.en_proceso(&hoy()).unwrap().iter().map(|e| e.id).collect();
    assert_eq!(orden, [ids[1], rutina, ids[0]]);
    let error = a.tomar(ids[2], &hoy()).unwrap_err().to_string();
    assert_eq!(error, "Ya tienes 3 en proceso. Termina o devuelve una");
    assert!(a.cambiar_estado(ids[2], Estado::Proceso, &hoy()).is_err());
    // Tomar otra vez lo que ya está no cuenta.
    assert!(a.tomar(ids[0], &hoy()).unwrap().vacio());
    let detalles = Detalles {
        estado: Estado::Proceso,
        ..Detalles::default()
    };
    assert!(a.crear_tarea("Cuatro", detalles, &hoy()).is_err());
    assert_eq!(a.elementos().unwrap().len(), 3, "o todo o nada");

    let ajustes = Ajustes {
        en_proceso: 4,
        ..a.ajustes().unwrap()
    };
    a.guardar_ajustes(ajustes, &hoy()).unwrap();
    a.tomar(ids[2], &hoy()).unwrap();
    // La rutina deja de estar en proceso al día siguiente.
    assert_eq!(a.en_proceso(&momento(1, 8, 0)).unwrap().len(), 3);
}

#[test]
fn deshacer_no_se_pasa_del_limite() {
    let mut a = almacen();
    let ajustes = Ajustes {
        en_proceso: 1,
        ..a.ajustes().unwrap()
    };
    a.guardar_ajustes(ajustes, &hoy()).unwrap();
    let (uno, dos) = (tarea(&mut a, "Uno"), tarea(&mut a, "Dos"));
    a.tomar(uno, &hoy()).unwrap();
    let devuelta = a.devolver(uno, &hoy()).unwrap();
    a.tomar(dos, &hoy()).unwrap();
    a.deshacer(&devuelta, &hoy()).unwrap();
    let orden: Vec<Id> = a.en_proceso(&hoy()).unwrap().iter().map(|e| e.id).collect();
    assert_eq!(orden, [dos]);
}

#[test]
fn volver_nota_y_volver_tarea_no_pierde_nada() {
    let mut a = almacen();
    let id = con_fecha(&mut a, "Arriendo", Fecha::Entrega(dia(7)));
    a.guardar_texto(id, "Texto", &hoy()).unwrap();
    a.volver_nota(id, &hoy()).unwrap();
    let nota = leer(&a, id);
    assert!(nota.es_nota && nota.fecha == Fecha::Entrega(dia(7)));
    let todos = a.elementos().unwrap();
    assert_eq!(reglas::tareas(&todos).count(), 0);
    assert_eq!(reglas::notas(&todos).count(), 1);
    let detalles = Detalles {
        fecha: nota.fecha,
        ..Detalles::default()
    };
    a.volver_tarea(id, detalles, &hoy()).unwrap();
    let vuelta = leer(&a, id);
    assert!(!vuelta.es_nota && vuelta.en_notas);
    assert_eq!((vuelta.texto.as_str(), vuelta.fecha), ("Texto", nota.fecha));
    let todos = a.elementos().unwrap();
    assert_eq!(
        (
            reglas::tareas(&todos).count(),
            reglas::notas(&todos).count()
        ),
        (1, 1)
    );
}

#[test]
fn ordenar_pone_antes_o_despues_aunque_no_quede_espacio() {
    let mut a = almacen();
    let ids: Vec<Id> = (0..4).map(|i| tarea(&mut a, &format!("T{i}"))).collect();
    let orden = |a: &Almacen| -> Vec<Id> { a.elementos().unwrap().iter().map(|e| e.id).collect() };
    a.ordenar(ids[3], ids[0], false, &hoy()).unwrap();
    assert_eq!(orden(&a), [ids[3], ids[0], ids[1], ids[2]]);
    a.ordenar(ids[3], ids[2], true, &hoy()).unwrap();
    assert_eq!(orden(&a), ids);
    for vuelta in 0..60 {
        let (movida, fija) = (ids[1 + vuelta % 2], ids[2 - vuelta % 2]);
        a.ordenar(movida, fija, false, &hoy()).unwrap();
        assert_eq!(orden(&a), [ids[0], movida, fija, ids[3]]);
    }
}

#[test]
fn borrar_se_lleva_las_subtareas_y_se_deshace() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n- [ ] Dos");
    let antes = a.elementos().unwrap();
    let deshacer = a.borrar(id, &hoy()).unwrap();
    assert!(a.elementos().unwrap().is_empty());
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
}

#[test]
fn deshacer_dos_cambios_a_la_vez() {
    let mut a = almacen();
    let id = tarea(&mut a, "Uno");
    let antes = a.elementos().unwrap();
    let uno = a.poner_fecha(id, Fecha::Entrega(dia(1)), &hoy()).unwrap();
    let dos = a.poner_hora(id, Some(hora(8, 0)), &hoy()).unwrap();
    a.deshacer(&uno.y(dos), &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
}

#[test]
fn las_vacias_se_van_solas() {
    let mut a = almacen();
    a.crear_nota("", None, None, &hoy()).unwrap();
    let con = a.crear_nota("", None, None, &hoy()).unwrap().0;
    a.guardar_texto(con, "algo", &hoy()).unwrap();
    a.borrar_vacias(None, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap().len(), 1);
}

#[test]
fn buscar_encuentra_sin_tildes_y_sin_signos() {
    let mut a = almacen();
    let nota = |a: &mut Almacen, titulo: &str, texto: &str| {
        let id = a.crear_nota(titulo, None, None, &hoy()).unwrap().0;
        a.guardar_texto(id, texto, &hoy()).unwrap();
        id
    };
    let texto = "# Título\n\n- [ ] Una **función** que recuerda dónde nació, aunque pase mucho tiempo desde entonces.\n| a | b |\n|---|---|";
    let closures = nota(&mut a, "Closures", texto);
    let titulo = nota(&mut a, "Funciones", "Otra cosa");
    tarea(&mut a, "Función que no es nota");
    let halladas = a.buscar_notas("FUNCION").unwrap();
    let ids: Vec<Id> = halladas.iter().map(|h| h.id).collect();
    assert_eq!(ids, [titulo, closures]);
    assert_eq!(
        halladas[1].fragmento,
        "Título Una función que recuerda dónde nació, aunque pase mu…"
    );
    let lejos = &a.buscar_notas("nacio").unwrap()[0].fragmento;
    assert_eq!(
        lejos,
        "…ción que recuerda dónde nació, aunque pase mucho tiempo desde entonces. …"
    );
    assert!(a.buscar_notas("  ").unwrap().is_empty());
}

#[test]
fn buscar_corta_por_letras_aunque_haya_emojis_y_tildes_sueltas() {
    let mut a = almacen();
    let id = a.crear_nota("Viaje", None, None, &hoy()).unwrap().0;
    let relleno = "🌙ñ ".repeat(20);
    let texto = format!("{relleno}Cancio\u{301}n del NIÑO ==y== ~~el~~ `mar` {relleno}");
    a.guardar_texto(id, &texto, &hoy()).unwrap();
    let hallado = |a: &Almacen, busca: &str| {
        let halladas = a.buscar_notas(busca).unwrap();
        halladas.first().map(|h| h.fragmento.clone())
    };
    let luna = "🌙ñ ";
    assert_eq!(
        hallado(&a, "canción").unwrap(),
        format!(
            "…{}Cancio\u{301}n del NIÑO y el mar {}…",
            luna.repeat(8),
            luna.repeat(7)
        )
    );
    assert_eq!(
        hallado(&a, "nino y el").unwrap(),
        hallado(&a, "Niño y EL").unwrap()
    );
    // Si está en el título, el comienzo del texto: 70 letras.
    assert_eq!(
        hallado(&a, "viaje").unwrap(),
        format!("{relleno}Cancio\u{301}n d…")
    );
    assert_eq!(hallado(&a, "sol"), None);
}

#[test]
fn borrar_un_proyecto_deja_sus_tareas() {
    let mut a = almacen();
    let moon = a.crear_proyecto("Moon", &hoy()).unwrap().0;
    assert_eq!(
        a.crear_proyecto(" moon ", &hoy()).unwrap_err().to_string(),
        "Ya hay un proyecto con ese nombre"
    );
    a.editar_proyecto(moon, "Moon", "Mi app", &hoy()).unwrap();
    let id = tarea(&mut a, "MVP");
    a.poner_proyecto(id, Some(moon), &hoy()).unwrap();
    let deshacer = a.borrar_proyecto(moon, &hoy()).unwrap();
    assert_eq!(leer(&a, id).proyecto, None);
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!(leer(&a, id).proyecto, Some(moon));
    assert_eq!(a.proyectos().unwrap()[0].descripcion, "Mi app");
}

#[test]
fn borrar_una_carpeta_sube_lo_que_tenia() {
    let mut a = almacen();
    let prog = a.crear_carpeta("Programación", None, &hoy()).unwrap().0;
    let js = a.crear_carpeta("JavaScript", Some(prog), &hoy()).unwrap().0;
    let react = a.crear_carpeta("React", Some(js), &hoy()).unwrap().0;
    assert!(a.crear_carpeta("javascript", Some(prog), &hoy()).is_err());
    a.crear_carpeta("JavaScript", None, &hoy()).unwrap();
    let nota = a.crear_nota("Promesas", Some(js), None, &hoy()).unwrap().0;
    let deshacer = a.borrar_carpeta(js, &hoy()).unwrap();
    let padre = |a: &Almacen| {
        let carpetas = a.carpetas().unwrap();
        carpetas.iter().find(|c| c.id == react).unwrap().padre
    };
    assert_eq!(
        (leer(&a, nota).carpeta, padre(&a)),
        (Some(prog), Some(prog))
    );
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!((leer(&a, nota).carpeta, padre(&a)), (Some(js), Some(js)));
}

#[test]
fn la_carga_de_un_dia_cuenta_lo_que_falta_y_en_los_pasados_lo_hecho() {
    let mut a = almacen();
    con_fecha(&mut a, "De ayer", Fecha::Entrega(dia(-1)));
    let curso = con_fecha(&mut a, "Curso", Fecha::rango(dia(0), dia(2)));
    let hecha = con_fecha(&mut a, "Pan", Fecha::Entrega(dia(0)));
    a.cambiar_estado(hecha, Estado::Hecha, &momento(-1, 9, 0))
        .unwrap();
    let (una, _) = a.crear_subtarea(curso, "Leer", &hoy()).unwrap();
    a.crear_subtarea(curso, "Sin fecha", &hoy()).unwrap();
    a.poner_fecha(una, Fecha::Entrega(dia(1)), &hoy()).unwrap();

    let elementos = a.elementos().unwrap();
    let con_dia = reglas::con_dia(&elementos);
    let carga = |d| reglas::carga(&con_dia, dia(d), dia(0));
    assert_eq!([carga(-1), carga(0), carga(1), carga(3)], [1, 2, 2, 0]);
}
