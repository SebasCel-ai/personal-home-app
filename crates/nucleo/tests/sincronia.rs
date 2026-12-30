//! En una tarea, cada casilla del texto y su subtarea son lo mismo.

mod comun;

use comun::*;
use nucleo::{Almacen, Detalles, Estado, Fecha, Friccion, Id};

const TEXTO: &str = "Que se pueda usar un día.\n\n## Pantallas\n\n- [x] Pantalla Home\n- [ ] Pantalla Tareas\n\n## Para no distraerme\n\n- [ ] Bloqueo";

fn titulos(a: &Almacen, madre: Id) -> Vec<String> {
    hijas(a, madre).into_iter().map(|e| e.titulo).collect()
}

/// Cada casilla con texto tiene su subtarea, igual y en el mismo orden.
fn cuadra(a: &Almacen, madre: Id) {
    let texto = texto(a, madre);
    let cajas: Vec<_> = nucleo::elementos::casillas::casillas(&texto)
        .into_iter()
        .enumerate()
        .filter(|(_, c)| !c.titulo.is_empty())
        .map(|(i, c)| (Some(i), c.titulo, c.subtitulo, c.hecha))
        .collect();
    let suyas: Vec<_> = hijas(a, madre)
        .into_iter()
        .map(|e| (e.casilla, e.titulo, e.subtitulo, e.estado == Estado::Hecha))
        .collect();
    assert_eq!(suyas, cajas, "no cuadra:\n{texto}");
}

#[test]
fn las_casillas_nacen_como_subtareas_con_su_subtitulo() {
    let mut a = almacen();
    let casa = a.crear_proyecto("Moon", &hoy()).unwrap().0;
    let id = tarea(&mut a, "MVP");
    a.poner_proyecto(id, Some(casa), &hoy()).unwrap();
    a.guardar_texto(id, TEXTO, &hoy()).unwrap();
    let suyas = hijas(&a, id);
    let resumen: Vec<_> = suyas
        .iter()
        .map(|e| (e.titulo.as_str(), e.subtitulo.as_str(), e.estado))
        .collect();
    assert_eq!(
        resumen,
        [
            ("Pantalla Home", "Pantallas", Estado::Hecha),
            ("Pantalla Tareas", "Pantallas", Estado::Pendiente),
            ("Bloqueo", "Para no distraerme", Estado::Pendiente),
        ]
    );
    assert!(suyas.iter().all(|e| e.proyecto == Some(casa)));
    cuadra(&a, id);
}

#[test]
fn marcar_de_un_lado_marca_el_otro() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", TEXTO);
    let tareas = hijas(&a, id)[1].id;
    a.cambiar_estado(tareas, Estado::Hecha, &hoy()).unwrap();
    assert!(texto(&a, id).contains("- [x] Pantalla Tareas"));
    cuadra(&a, id);

    let sin_marcar = texto(&a, id).replace("[x]", "[ ]");
    a.guardar_texto(id, &sin_marcar, &hoy()).unwrap();
    assert!(hijas(&a, id).iter().all(|e| e.estado == Estado::Pendiente));
    assert!(hijas(&a, id).iter().all(|e| e.hecha_dia.is_none()));
    cuadra(&a, id);
}

#[test]
fn editar_mover_y_reescribir_una_linea_conserva_su_subtarea() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n- [ ] Dos\n- [ ] Tres");
    let ids: Vec<Id> = hijas(&a, id).iter().map(|e| e.id).collect();
    a.poner_fecha(ids[1], Fecha::Entrega(dia(2)), &hoy())
        .unwrap();

    a.guardar_texto(id, "- [ ] Uno\n- [ ] Dos veces\n- [ ] Tres", &hoy())
        .unwrap();
    assert_eq!(hijas(&a, id)[1].id, ids[1]);
    a.guardar_texto(
        id,
        "- [ ] Tres\n- [ ] Uno\n\n## Luego\n- [ ] Dos veces",
        &hoy(),
    )
    .unwrap();
    let movidas: Vec<Id> = hijas(&a, id).iter().map(|e| e.id).collect();
    assert_eq!(movidas, [ids[2], ids[0], ids[1]]);
    assert_eq!(hijas(&a, id)[2].subtitulo, "Luego");
    a.guardar_texto(
        id,
        "- [ ] Tres\n- [ ] Uno\n\n## Luego\n- [ ] Algo distinto",
        &hoy(),
    )
    .unwrap();
    let ultima = &hijas(&a, id)[2];
    assert_eq!((ultima.id, ultima.fecha), (ids[1], Fecha::Entrega(dia(2))));
    cuadra(&a, id);
}

#[test]
fn borrar_una_linea_y_devolverla_recupera_la_subtarea() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n- [ ] Dos\n- [ ] Tres");
    let dos = hijas(&a, id)[1].id;
    a.poner_friccion(dos, Some(Friccion::Dificil), &hoy())
        .unwrap();
    a.guardar_texto(id, "- [ ] Uno\n- [ ] Tres", &hoy())
        .unwrap();
    assert_eq!(titulos(&a, id), ["Uno", "Tres"]);
    cuadra(&a, id);
    a.guardar_texto(id, "- [ ] Uno\n- [ ] Tres\n- [ ] Dos", &hoy())
        .unwrap();
    let vuelta = &hijas(&a, id)[2];
    assert_eq!((vuelta.id, vuelta.friccion), (dos, Some(Friccion::Dificil)));
    cuadra(&a, id);
}

#[test]
fn escribir_letra_por_letra_no_multiplica_ni_pierde() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n- [ ] ");
    assert_eq!(titulos(&a, id), ["Uno"]);
    let mut escrito = String::from("- [ ] Uno\n- [ ] ");
    for letra in "Comprar la pintura".chars() {
        escrito.push(letra);
        a.guardar_texto(id, &escrito, &hoy()).unwrap();
        cuadra(&a, id);
    }
    let nueva = hijas(&a, id)[1].id;
    a.poner_fecha(nueva, Fecha::Entrega(dia(1)), &hoy())
        .unwrap();
    // Borra todo el texto de la línea y escribe otra cosa.
    while !escrito.ends_with("] ") {
        escrito.pop();
        a.guardar_texto(id, &escrito, &hoy()).unwrap();
        cuadra(&a, id);
    }
    assert_eq!(titulos(&a, id), ["Uno"]);
    a.guardar_texto(id, "- [ ] Uno\n- [ ] Otra", &hoy())
        .unwrap();
    let vuelta = &hijas(&a, id)[1];
    assert_eq!((vuelta.id, vuelta.fecha), (nueva, Fecha::Entrega(dia(1))));
}

#[test]
fn una_subtarea_nueva_va_despues_de_la_ultima_casilla() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "## Hoy\n- [ ] Uno\n\nUn párrafo.");
    a.crear_subtarea(id, "Dos", &hoy()).unwrap();
    assert_eq!(texto(&a, id), "## Hoy\n- [ ] Uno\n- [ ] Dos\n\nUn párrafo.");
    assert_eq!(hijas(&a, id)[1].subtitulo, "Hoy");
    cuadra(&a, id);

    let vacia = tarea(&mut a, "Aseo");
    a.crear_subtarea(vacia, "Trapear", &hoy()).unwrap();
    a.crear_subtarea(vacia, "Barrer", &hoy()).unwrap();
    assert_eq!(texto(&a, vacia), "- [ ] Trapear\n- [ ] Barrer");
    let con_prosa = con_texto(&mut a, "Exposición", "Diez minutos.\n\n");
    a.crear_subtarea(con_prosa, "Guion", &hoy()).unwrap();
    assert_eq!(texto(&a, con_prosa), "Diez minutos.\n\n- [ ] Guion");
}

#[test]
fn una_casilla_vacia_en_medio_no_desordena_las_demas() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n- [ ] Dos\n- [ ] Tres");
    a.guardar_texto(id, "- [ ] Uno\n- [ ] \n- [ ] Tres", &hoy())
        .unwrap();
    cuadra(&a, id);
    a.crear_subtarea(id, "Cuatro", &hoy()).unwrap();
    cuadra(&a, id);
    a.borrar(hijas(&a, id)[0].id, &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] \n- [ ] Tres\n- [ ] Cuatro");
    cuadra(&a, id);
}

#[test]
fn renombrar_cambia_su_linea_y_respeta_lo_demas() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] **Uno** ya\n  * [x] Dos\r\nFin");
    assert_eq!(titulos(&a, id), ["Uno ya", "Dos"]);
    let suyas = hijas(&a, id);
    a.renombrar(suyas[1].id, "Dos y medio", &hoy()).unwrap();
    assert_eq!(
        texto(&a, id),
        "- [ ] **Uno** ya\n  * [x] Dos y medio\r\nFin"
    );
    a.renombrar(suyas[0].id, "Otro", &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Otro\n  * [x] Dos y medio\r\nFin");
    assert!(a.renombrar(suyas[0].id, " ", &hoy()).is_err());
    cuadra(&a, id);
}

#[test]
fn borrar_y_sacar_quitan_su_linea_y_se_deshacen() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", TEXTO);
    let antes = a.elementos().unwrap();
    let suyas = hijas(&a, id);
    let borrada = a.borrar(suyas[0].id, &hoy()).unwrap();
    assert!(!texto(&a, id).contains("Home"));
    cuadra(&a, id);
    a.deshacer(&borrada, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    a.guardar_texto(suyas[1].id, "- [ ] Tablero\n- [x] Mes", &hoy())
        .unwrap();
    assert!(hijas(&a, suyas[1].id).is_empty(), "dos niveles como mucho");
    a.sacar(suyas[1].id, &hoy()).unwrap();
    assert!(!texto(&a, id).contains("Pantalla Tareas"));
    assert_eq!(titulos(&a, suyas[1].id), ["Tablero", "Mes"]);
    cuadra(&a, id);
    cuadra(&a, suyas[1].id);
}

#[test]
fn meter_escribe_la_linea_y_hereda_el_proyecto() {
    let mut a = almacen();
    let uni = a.crear_proyecto("Universidad", &hoy()).unwrap().0;
    let madre = tarea(&mut a, "Parcial");
    a.poner_proyecto(madre, Some(uni), &hoy()).unwrap();
    let suelta = tarea(&mut a, "Repasar");
    a.tomar(suelta, &hoy()).unwrap();
    a.meter(suelta, madre, &hoy()).unwrap();
    let hija = &hijas(&a, madre)[0];
    assert_eq!((hija.proyecto, hija.estado), (Some(uni), Estado::Pendiente));
    assert_eq!(texto(&a, madre), "- [ ] Repasar");

    let error = |r: nucleo::Resultado<nucleo::Deshacer>| r.unwrap_err().to_string();
    let otra = tarea(&mut a, "Otra");
    assert_eq!(
        error(a.meter(suelta, madre, &hoy())),
        "Ya está dentro de “Parcial”"
    );
    assert_eq!(
        error(a.meter(otra, suelta, &hoy())),
        "“Repasar” ya es una subtarea: no lleva otras adentro"
    );
    assert_eq!(
        error(a.meter(madre, otra, &hoy())),
        "“Parcial” tiene subtareas: no puede ir dentro de otra"
    );
    a.cambiar_estado(madre, Estado::Hecha, &hoy()).unwrap();
    assert_eq!(
        error(a.meter(otra, madre, &hoy())),
        "“Parcial” ya está hecha"
    );
}

#[test]
fn en_una_nota_las_casillas_son_solo_casillas_hasta_que_es_tarea() {
    let mut a = almacen();
    let id = a.crear_nota("Mudanza", None, None, &hoy()).unwrap().0;
    a.guardar_texto(id, "- [ ] Cajas\n- [x] Libros", &hoy())
        .unwrap();
    assert!(hijas(&a, id).is_empty());
    a.volver_tarea(id, Detalles::default(), &hoy()).unwrap();
    assert_eq!(titulos(&a, id), ["Cajas", "Libros"]);
    let cajas = hijas(&a, id)[0].id;
    a.poner_fecha(cajas, Fecha::Entrega(dia(3)), &hoy())
        .unwrap();
    a.tomar(cajas, &hoy()).unwrap();

    a.volver_nota(id, &hoy()).unwrap();
    assert!(a.en_proceso(&hoy()).unwrap().is_empty());
    a.guardar_texto(id, "- [x] Cajas\n- [x] Libros\n- [ ] Ropa", &hoy())
        .unwrap();
    a.volver_tarea(id, Detalles::default(), &hoy()).unwrap();
    let suyas = hijas(&a, id);
    assert_eq!(titulos(&a, id), ["Cajas", "Libros", "Ropa"]);
    assert_eq!(
        (suyas[0].id, suyas[0].fecha),
        (cajas, Fecha::Entrega(dia(3)))
    );
    assert_eq!(suyas[0].estado, Estado::Hecha);
    cuadra(&a, id);
}

#[test]
fn terminar_la_tarea_termina_sus_subtareas_y_se_deshace() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", TEXTO);
    let antes = a.elementos().unwrap();
    let (tambien, deshacer) = a.cambiar_estado(id, Estado::Hecha, &hoy()).unwrap();
    assert_eq!(tambien, 2);
    assert!(!texto(&a, id).contains("[ ]"));
    cuadra(&a, id);
    a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
}

#[test]
fn el_codigo_no_tiene_casillas() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "```\n- [ ] ejemplo\n```\n- [ ] De verdad");
    assert_eq!(titulos(&a, id), ["De verdad"]);
}

/// Cambios al azar por los dos lados: el texto y las subtareas siempre cuadran.
#[test]
fn siempre_cuadra() {
    for semilla in 1..40u64 {
        let mut azar = semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut dado = move |lados: usize| {
            azar ^= azar << 13;
            azar ^= azar >> 7;
            azar ^= azar << 17;
            (azar % lados as u64) as usize
        };
        let mut a = almacen();
        let id = con_texto(&mut a, "MVP", TEXTO);
        for paso in 0..40 {
            let suyas = hijas(&a, id);
            let una = (!suyas.is_empty()).then(|| suyas[dado(suyas.len())].id);
            let mut lineas: Vec<String> = texto(&a, id).split('\n').map(Into::into).collect();
            let i = dado(lineas.len());
            match (dado(9), una) {
                (0, Some(una)) => drop(a.cambiar_estado(una, Estado::Hecha, &hoy()).unwrap()),
                (1, Some(una)) => drop(a.cambiar_estado(una, Estado::Pendiente, &hoy()).unwrap()),
                (2, Some(una)) => drop(a.renombrar(una, &format!("T{paso}"), &hoy()).unwrap()),
                (3, Some(una)) => drop(a.borrar(una, &hoy()).unwrap()),
                (4, _) => drop(a.crear_subtarea(id, &format!("N{paso}"), &hoy()).unwrap()),
                (accion, _) => {
                    match accion {
                        5 => drop(lineas.remove(i)),
                        6 => lineas.insert(i, format!("- [ ] L{paso}")),
                        7 => lineas[i] = "- [ ] ".into(),
                        _ => lineas[i].push('x'),
                    }
                    a.guardar_texto(id, &lineas.join("\n"), &hoy()).unwrap();
                }
            }
            cuadra(&a, id);
        }
    }
}

#[test]
fn deshacer_conserva_lo_escrito_despues() {
    let mut a = almacen();
    let id = con_texto(&mut a, "Mercado", "Hoy\n- [ ] pan\n- [ ] leche");
    let pan = hijas(&a, id)[0].id;

    // Se marca, se escribe en otras líneas y en la misma, y se deshace.
    let (_, cambio) = a.cambiar_estado(pan, Estado::Hecha, &hoy()).unwrap();
    assert_eq!(texto(&a, id), "Hoy\n- [x] pan\n- [ ] leche");
    a.guardar_texto(
        id,
        "Hoy sin falta\n- [x] pan integral\n- [ ] leche\n- [ ] café",
        &hoy(),
    )
    .unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(
        texto(&a, id),
        "Hoy sin falta\n- [ ] pan integral\n- [ ] leche\n- [ ] café"
    );
    let quedan = hijas(&a, id);
    let titulos: Vec<_> = quedan.iter().map(|h| h.titulo.as_str()).collect();
    assert_eq!(titulos, ["pan integral", "leche", "café"]);
    assert!(quedan.iter().all(|h| h.estado == Estado::Pendiente));
    assert_eq!(quedan[0].id, pan);

    // Lo mismo al borrar una subtarea: vuelve a su sitio.
    let leche = quedan[1].id;
    let cambio = a.borrar(leche, &hoy()).unwrap();
    let escrito = "Título\n".to_owned() + &texto(&a, id) + "\nfin";
    a.guardar_texto(id, &escrito, &hoy()).unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(
        texto(&a, id),
        "Título\nHoy sin falta\n- [ ] pan integral\n- [ ] leche\n- [ ] café\nfin"
    );
    let quedan = hijas(&a, id);
    assert_eq!(quedan.len(), 3);
    assert_eq!(quedan[1].id, leche);
}

#[test]
fn deshacer_el_paso_a_nota_o_a_tarea_conserva_lo_escrito() {
    let mut a = almacen();
    let id = con_texto(&mut a, "Mudanza", "- [ ] cajas");
    let cajas = hijas(&a, id)[0].id;
    let cambio = a.volver_nota(id, &hoy()).unwrap();
    a.guardar_texto(id, "- [x] cajas\n- [ ] camión", &hoy())
        .unwrap();
    a.renombrar(id, "Mudanza de enero", &hoy()).unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    let tarea = a.elemento(id).unwrap();
    assert!(!tarea.es_nota);
    assert_eq!(tarea.titulo, "Mudanza de enero");
    assert_eq!(tarea.texto, "- [x] cajas\n- [ ] camión");
    let quedan = hijas(&a, id);
    assert_eq!(quedan.len(), 2);
    assert_eq!((quedan[0].id, quedan[0].estado), (cajas, Estado::Hecha));

    let nota = a.crear_nota("Ideas", None, None, &hoy()).unwrap().0;
    let cambio = a.volver_tarea(nota, Detalles::default(), &hoy()).unwrap();
    a.guardar_texto(nota, "escrito", &hoy()).unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    let nota = a.elemento(nota).unwrap();
    assert!(nota.es_nota);
    assert_eq!(nota.texto, "escrito");
}
