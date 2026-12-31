//! En una tarea, cada casilla del texto y su subtarea son lo mismo.

mod comun;

use comun::*;
use nucleo::{Almacen, Detalles, Estado, Fecha, Friccion, Id, elementos::reglas};

const TEXTO: &str = "Que se pueda usar un día.\n\n## Pantallas\n\n- [x] Pantalla Home\n- [ ] Pantalla Tareas\n\n## Para no distraerme\n\n- [ ] Bloqueo";

fn titulos(a: &Almacen, madre: Id) -> Vec<String> {
    hijas(a, madre).into_iter().map(|e| e.titulo).collect()
}

/// Todas las de abajo, con su nivel: 0 las suyas.
fn arbol(a: &Almacen, madre: Id) -> Vec<(usize, String)> {
    let elementos = a.elementos().unwrap();
    let todas = reglas::arbol(&elementos, madre).into_iter();
    todas.map(|(nivel, e)| (nivel, e.titulo.clone())).collect()
}

fn buscar(a: &Almacen, titulo: &str) -> Id {
    let elementos = a.elementos().unwrap();
    let suyo = elementos.iter().find(|e| e.titulo == titulo);
    suyo.unwrap_or_else(|| panic!("no está «{titulo}»")).id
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
    assert_eq!(arbol(&a, id), [(0, "Uno ya".into()), (1, "Dos".into())]);
    let suyas = hijas(&a, id);
    let dos = buscar(&a, "Dos");
    a.renombrar(dos, "Dos y medio", &hoy()).unwrap();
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
    assert_eq!(titulos(&a, suyas[1].id), ["Tablero", "Mes"]);
    let tablero = buscar(&a, "Tablero");
    a.guardar_texto(tablero, "- [ ] Arrastrar", &hoy()).unwrap();
    assert!(hijas(&a, tablero).is_empty(), "tres niveles como mucho");
    a.sacar(suyas[1].id, &hoy()).unwrap();
    assert!(!texto(&a, id).contains("Pantalla Tareas"));
    assert_eq!(titulos(&a, suyas[1].id), ["Tablero", "Mes"]);
    cuadra(&a, id);
    cuadra(&a, suyas[1].id);
}

#[test]
fn unir_solo_dice_de_que_tarea_es_parte() {
    let mut a = almacen();
    let uni = a.crear_proyecto("Universidad", &hoy()).unwrap().0;
    let casa = a.crear_carpeta("Casa", None, &hoy()).unwrap().0;
    let escrito = "- [ ] Leer\n  - [ ] Capítulo 1\n\nEs el martes.  \n";
    let madre = con_texto(&mut a, "Parcial", escrito);
    a.poner_proyecto(madre, Some(uni), &hoy()).unwrap();
    let suelta = con_texto(
        &mut a,
        "**Repasar** todo",
        "Con *Leo*.\n- [ ] Guía\n- [x] Quiz",
    );
    a.poner_carpeta(suelta, Some(casa), &hoy()).unwrap();
    a.poner_friccion(suelta, Some(Friccion::Dificil), &hoy())
        .unwrap();
    a.poner_fecha(suelta, Fecha::Entrega(dia(2)), &hoy())
        .unwrap();
    a.poner_hora(suelta, Some(hora(9, 30)), &hoy()).unwrap();
    a.tomar(suelta, &hoy()).unwrap();
    let antes = a.elementos().unwrap();

    let unida = a.meter(suelta, madre, &hoy()).unwrap();
    let mut esperado = antes.clone();
    let suya = esperado.iter_mut().find(|e| e.id == suelta).unwrap();
    suya.padre = Some(madre);
    assert_eq!(a.elementos().unwrap(), esperado, "nada más cambia");
    assert_eq!(a.en_proceso(&hoy()).unwrap().len(), 1);
    // Primero las del texto, en su orden, y luego las unidas.
    assert_eq!(titulos(&a, madre), ["Leer", "**Repasar** todo"]);
    cuadra(&a, madre);
    a.crear_subtarea(madre, "Dormir", &hoy()).unwrap();
    assert_eq!(titulos(&a, madre), ["Leer", "Dormir", "**Repasar** todo"]);
    assert!(texto(&a, madre).contains("Capítulo 1\n- [ ] Dormir\n"));
    a.borrar(buscar(&a, "Dormir"), &hoy()).unwrap();

    // Sacarla quita solo eso, y cada una se deshace.
    let sacada = a.sacar(suelta, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
    a.deshacer(&sacada, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), esperado);
    a.deshacer(&unida, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    // Marcar la de arriba la termina, y su nombre no pasa a ningún texto.
    a.meter(suelta, madre, &hoy()).unwrap();
    a.renombrar(suelta, "Repasar", &hoy()).unwrap();
    let (cuantas, _) = a.cambiar_estado(madre, Estado::Hecha, &hoy()).unwrap();
    assert_eq!(cuantas, 4);
    assert!(!texto(&a, madre).contains("Repasar"));
    a.cambiar_estado(madre, Estado::Pendiente, &hoy()).unwrap();
    cuadra(&a, madre);

    let error = |r: nucleo::Resultado<nucleo::Deshacer>| r.unwrap_err().to_string();
    let otra = tarea(&mut a, "Otra");
    assert_eq!(
        error(a.meter(suelta, madre, &hoy())),
        "Ya está dentro de “Parcial”"
    );
    assert_eq!(
        error(a.meter(madre, suelta, &hoy())),
        "“Repasar” ya está dentro de “Parcial”"
    );
    // Solo como nota no lleva a nadie: la unida queda por su cuenta.
    let cambio = a.volver_nota(madre, &hoy()).unwrap();
    assert_eq!(a.elemento(suelta).unwrap().padre, None);
    assert_eq!(titulos(&a, madre), ["Leer"]);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(titulos(&a, madre), ["Leer", "Repasar"]);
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
fn una_tarea_con_subtareas_va_dentro_de_otra() {
    let mut a = almacen();
    let casa = a.crear_proyecto("Moon", &hoy()).unwrap().0;
    let version = con_texto(&mut a, "Moon v0.1.0", "La primera.");
    a.poner_proyecto(version, Some(casa), &hoy()).unwrap();
    let escrito = "Lo que falta.\n\n- [ ] Unir\n- [x] Cursor";
    let parches = con_texto(&mut a, "Parches", escrito);
    let antes = a.elementos().unwrap();
    let cambio = a.meter(parches, version, &hoy()).unwrap();
    assert_eq!(texto(&a, version), "La primera.", "el de arriba tampoco");
    assert_eq!(texto(&a, parches), escrito, "su texto no cambia");
    let todas = [
        (0, "Parches".into()),
        (1, "Unir".into()),
        (1, "Cursor".into()),
    ];
    assert_eq!(arbol(&a, version), todas);
    let elementos = a.elementos().unwrap();
    let con_proyecto = elementos.iter().filter(|e| e.proyecto == Some(casa));
    assert_eq!(con_proyecto.count(), 1);
    cuadra(&a, version);

    // Marcar una de abajo cambia el texto de Parches y no el de la versión.
    let unir = buscar(&a, "Unir");
    a.cambiar_estado(unir, Estado::Hecha, &hoy()).unwrap();
    assert!(texto(&a, parches).contains("- [x] Unir"));
    cuadra(&a, version);
    a.cambiar_estado(unir, Estado::Pendiente, &hoy()).unwrap();
    // Terminar la de arriba termina todo.
    let (cuantas, hecho) = a.cambiar_estado(version, Estado::Hecha, &hoy()).unwrap();
    assert_eq!(cuantas, 2);
    assert!(!texto(&a, parches).contains("[ ]"));
    cuadra(&a, version);
    a.deshacer(&hecho, &hoy()).unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
}

#[test]
fn nunca_hay_un_ciclo_ni_mas_de_tres_niveles_y_dice_por_que() {
    let mut a = almacen();
    let arriba = con_texto(&mut a, "Arriba", "- [ ] Medio\n  - [ ] Abajo");
    let (medio, abajo) = (buscar(&a, "Medio"), buscar(&a, "Abajo"));
    let suelta = tarea(&mut a, "Suelta");
    let con_una = con_texto(&mut a, "Con una", "- [ ] Suya");
    let antes = a.elementos().unwrap();
    let mut error = |id, en| a.meter(id, en, &hoy()).unwrap_err().to_string();
    assert_eq!(error(arriba, arriba), "Eso ya no existe");
    assert_eq!(error(arriba, medio), "“Medio” ya está dentro de “Arriba”");
    assert_eq!(error(arriba, abajo), "“Abajo” ya está dentro de “Arriba”");
    let lleno = "“Abajo” ya está en el tercer nivel: no lleva subtareas";
    assert_eq!(error(suelta, abajo), lleno);
    assert_eq!(
        error(con_una, medio),
        "“Con una” trae subtareas: dentro de “Medio” serían cuatro niveles, y caben tres"
    );
    assert_eq!(
        error(arriba, buscar_en(&antes, "Suya")),
        "“Arriba” trae subtareas: dentro de “Suya” serían cinco niveles, y caben tres"
    );
    assert_eq!(
        error(arriba, suelta),
        "“Arriba” trae subtareas: dentro de “Suelta” serían cuatro niveles, y caben tres"
    );
    let nueva = a.crear_subtarea(abajo, "Otra", &hoy()).unwrap_err();
    assert_eq!(nueva.to_string(), lleno);
    assert_eq!(a.elementos().unwrap(), antes);
}

fn buscar_en(elementos: &[nucleo::Elemento], titulo: &str) -> Id {
    elementos.iter().find(|e| e.titulo == titulo).unwrap().id
}

#[test]
fn la_sangria_dice_de_quien_es_cada_casilla() {
    let mut a = almacen();
    let escrito = "## Antes\n- [ ] Maleta\n  - [ ] Ropa\n    - [ ] Medias\n\n  Con calma.\n  - [ ] Cables\nOtra cosa.\n  - [ ] Suelta\n- [ ] Tiquetes";
    let id = con_texto(&mut a, "Viaje", escrito);
    let esperado = |lista: &[(usize, &str)]| -> Vec<(usize, String)> {
        lista.iter().map(|(n, t)| (*n, (*t).into())).collect()
    };
    // Medias quedaría en un cuarto nivel: es hermana de Ropa.
    let todas = [
        (0, "Maleta"),
        (1, "Ropa"),
        (1, "Medias"),
        (1, "Cables"),
        (0, "Suelta"),
        (0, "Tiquetes"),
    ];
    assert_eq!(arbol(&a, id), esperado(&todas));
    cuadra(&a, id);
    let maleta = buscar(&a, "Maleta");
    assert_eq!(a.elemento(maleta).unwrap().subtitulo, "Antes");
    assert_eq!(a.elemento(buscar(&a, "Ropa")).unwrap().subtitulo, "");

    // Una nueva de Maleta va con sus hermanas, y una del viaje, al final.
    a.crear_subtarea(maleta, "Cepillo", &hoy()).unwrap();
    a.crear_subtarea(id, "Taxi", &hoy()).unwrap();
    let agregadas = escrito.replace("Cables", "Cables\n  - [ ] Cepillo") + "\n- [ ] Taxi";
    assert_eq!(texto(&a, id), agregadas);
    cuadra(&a, id);
    // La primera de Tiquetes estrena sangría.
    let tiquetes = buscar(&a, "Tiquetes");
    a.crear_subtarea(tiquetes, "Pagar", &hoy()).unwrap();
    assert!(texto(&a, id).ends_with("- [ ] Tiquetes\n  - [ ] Pagar\n- [ ] Taxi"));
    cuadra(&a, id);

    // Quitar la sangría la sube de nivel; ponerla, la baja. Es la misma tarea.
    let cables = buscar(&a, "Cables");
    a.poner_fecha(cables, Fecha::Entrega(dia(2)), &hoy())
        .unwrap();
    let con = texto(&a, id);
    a.guardar_texto(id, &con.replace("  - [ ] Cables", "- [ ] Cables"), &hoy())
        .unwrap();
    let suya = a.elemento(cables).unwrap();
    assert_eq!((suya.padre, suya.fecha), (Some(id), Fecha::Entrega(dia(2))));
    cuadra(&a, id);
    a.guardar_texto(id, &con, &hoy()).unwrap();
    assert_eq!(a.elemento(cables).unwrap().padre, Some(maleta));
    cuadra(&a, id);
}

#[test]
fn sacar_se_lleva_lo_que_cuelga_y_volver_a_meter_lo_conserva() {
    let mut a = almacen();
    let escrito =
        "- [ ] Uno\n- [x] Maleta\n\n  Con calma.\n  - [ ] **Ropa**\n  - [x] Cables\n- [ ] Dos";
    let id = con_texto(&mut a, "Viaje", escrito);
    let (maleta, ropa) = (buscar(&a, "Maleta"), buscar(&a, "Ropa"));
    a.guardar_texto(maleta, "La azul.\n", &hoy()).unwrap();
    a.poner_friccion(ropa, Some(Friccion::Dificil), &hoy())
        .unwrap();
    let antes = a.elementos().unwrap();
    let cambio = a.sacar(maleta, &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Uno\n- [ ] Dos");
    assert_eq!(
        texto(&a, maleta),
        "La azul.\n\nCon calma.\n- [ ] **Ropa**\n- [x] Cables"
    );
    assert_eq!(titulos(&a, maleta), ["Ropa", "Cables"]);
    let suya = a.elemento(ropa).unwrap();
    assert_eq!((suya.id, suya.friccion), (ropa, Some(Friccion::Dificil)));
    assert_eq!(a.elemento(maleta).unwrap().padre, None);
    cuadra(&a, id);
    cuadra(&a, maleta);

    // Vuelve a entrar con todo, y las suyas siguen en su propio texto.
    a.meter(maleta, id, &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Uno\n- [ ] Dos");
    assert_eq!(titulos(&a, id), ["Uno", "Dos", "Maleta"]);
    assert_eq!(titulos(&a, maleta), ["Ropa", "Cables"]);
    cuadra(&a, id);
    a.sacar(maleta, &hoy()).unwrap();
    a.deshacer(&cambio, &hoy()).unwrap();
    let vueltas = a.elementos().unwrap();
    assert_eq!(vueltas, antes);

    // Una del último nivel no se lleva a sus hermanas.
    let hondo = "- [ ] A\n  - [ ] B\n    - [ ] C\n  - [ ] D";
    let otra = con_texto(&mut a, "Hondo", hondo);
    a.sacar(buscar(&a, "B"), &hoy()).unwrap();
    assert_eq!(titulos(&a, buscar(&a, "A")), ["C", "D"]);
    cuadra(&a, otra);
}

#[test]
fn quitar_y_devolver_la_linea_de_una_con_subtareas_no_pierde_ninguna() {
    let mut a = almacen();
    let id = con_texto(&mut a, "Versión", "- [ ] Otra\n- [ ] Parches");
    let parches = buscar(&a, "Parches");
    a.guardar_texto(parches, "- [ ] Unir\n- [x] Cursor", &hoy())
        .unwrap();
    let unir = buscar(&a, "Unir");
    a.poner_fecha(unir, Fecha::Entrega(dia(1)), &hoy()).unwrap();
    let con = texto(&a, id);
    a.guardar_texto(id, "- [ ] Otra", &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap().len(), 5, "queda unida");
    assert_eq!(titulos(&a, id), ["Otra", "Parches"]);
    assert_eq!(titulos(&a, parches), ["Unir", "Cursor"]);
    assert_eq!(texto(&a, id), "- [ ] Otra");
    cuadra(&a, id);
    // Vuelve aunque ahora cuelgue de otra: trae las suyas y no cabe más adentro.
    a.guardar_texto(id, &con.replace("- [ ] P", "  - [ ] P"), &hoy())
        .unwrap();
    let suya = a.elemento(parches).unwrap();
    assert_eq!((suya.id, suya.padre), (parches, Some(id)));
    assert_eq!(titulos(&a, parches), ["Unir", "Cursor"]);
    let vuelta = a.elemento(unir).unwrap();
    assert_eq!(vuelta.fecha, Fecha::Entrega(dia(1)));
    cuadra(&a, id);

    // Borrar el nombre para escribir otro tampoco.
    a.guardar_texto(id, "- [ ] Otra\n- [ ] ", &hoy()).unwrap();
    assert_eq!(titulos(&a, id), ["Otra", "Parches"]);
    a.guardar_texto(id, "- [ ] Otra\n- [ ] Arreglos", &hoy())
        .unwrap();
    assert_eq!(a.elemento(parches).unwrap().titulo, "Arreglos");
    assert_eq!(titulos(&a, parches), ["Unir", "Cursor"]);
    cuadra(&a, id);
}

#[test]
fn borrar_una_con_subtareas_y_volver_nota_llegan_hasta_abajo() {
    let mut a = almacen();
    let escrito = "- [ ] Maleta\n  - [ ] Ropa\n- [ ] Dos";
    let id = con_texto(&mut a, "Viaje", escrito);
    let parches = con_texto(&mut a, "Parches", "- [ ] Unir");
    a.meter(parches, id, &hoy()).unwrap();
    let antes = a.elementos().unwrap();
    let cambio = a.borrar(buscar(&a, "Maleta"), &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Dos");
    assert_eq!(titulos(&a, id), ["Dos", "Parches"]);
    cuadra(&a, id);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
    let cambio = a.borrar(id, &hoy()).unwrap();
    let quedan = a.elementos().unwrap();
    let quedan: Vec<_> = quedan.iter().map(|e| e.titulo.as_str()).collect();
    assert_eq!(quedan, ["Parches", "Unir"], "solo se va lo de su texto");
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    // Lo de su texto deja de estar en proceso; lo de la unida sigue.
    let unir = buscar(&a, "Unir");
    a.tomar(buscar(&a, "Ropa"), &hoy()).unwrap();
    a.tomar(unir, &hoy()).unwrap();
    a.volver_nota(id, &hoy()).unwrap();
    let siguen = a.en_proceso(&hoy()).unwrap();
    assert!(siguen.len() == 1 && siguen[0].id == unir);
    // La unida no se esconde con ella: sigue por su cuenta, con lo suyo.
    let elementos = a.elementos().unwrap();
    let quedan: Vec<_> = reglas::tareas(&elementos)
        .map(|e| e.titulo.as_str())
        .collect();
    assert_eq!(quedan, ["Parches", "Unir"]);
    a.volver_tarea(id, Detalles::default(), &hoy()).unwrap();
    assert_eq!(arbol(&a, id).len(), 3);
    cuadra(&a, id);
}

#[test]
fn borrar_la_de_arriba_deja_aparte_las_unidas() {
    let mut a = almacen();
    let casa = a.crear_carpeta("Casa", None, &hoy()).unwrap().0;
    let madre = con_texto(
        &mut a,
        "Versión",
        "- [ ] Publicar\n  - [ ] Notas\n- [x] Probar",
    );
    let publicar = buscar(&a, "Publicar");
    // Una con nota y subtareas unida a la de arriba, y otra a una de su texto.
    let parches = con_texto(&mut a, "Parches", "Con *calma*.\n- [ ] Unir\n- [x] Cursor");
    a.abrir_nota(parches, &hoy()).unwrap();
    a.poner_carpeta(parches, Some(casa), &hoy()).unwrap();
    a.poner_fecha(parches, Fecha::Entrega(dia(2)), &hoy())
        .unwrap();
    a.tomar(parches, &hoy()).unwrap();
    let sueltas = a.elementos().unwrap();
    a.meter(parches, madre, &hoy()).unwrap();
    // En el último nivel, su casilla es solo una casilla.
    let guion = tarea(&mut a, "Guion");
    a.guardar_texto(guion, "Tres actos.", &hoy()).unwrap();
    a.meter(guion, publicar, &hoy()).unwrap();
    a.guardar_texto(guion, "Tres actos.\n- [ ] Final", &hoy())
        .unwrap();
    let antes = a.elementos().unwrap();

    let cambio = a.borrar(madre, &hoy()).unwrap();
    let quedan = a.elementos().unwrap();
    for se_va in ["Versión", "Publicar", "Notas", "Probar"] {
        assert!(quedan.iter().all(|e| e.titulo != se_va), "sigue {se_va}");
    }
    // Igual que antes de unirla: su nota, su carpeta, su fecha y su estado.
    for id in [parches, buscar(&a, "Unir"), buscar(&a, "Cursor")] {
        let de = |lista: &[nucleo::Elemento]| lista.iter().find(|e| e.id == id).cloned();
        assert_eq!(de(&quedan), de(&sueltas));
    }
    assert!(reglas::notas(&quedan).any(|e| e.id == parches));
    assert_eq!(a.en_proceso(&hoy()).unwrap().len(), 1);
    // La que estaba en el último nivel sube, y su casilla ya es subtarea.
    assert_eq!(a.elemento(guion).unwrap().padre, None);
    assert_eq!(titulos(&a, guion), ["Final"]);
    cuadra(&a, guion);
    cuadra(&a, parches);

    // Un solo Deshacer devuelve todo, también de quién era parte cada una.
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
    cuadra(&a, madre);

    // Una unida a otra unida no se separa de ella.
    a.sacar(guion, &hoy()).unwrap();
    let suelta = tarea(&mut a, "Suelta");
    a.meter(suelta, parches, &hoy()).unwrap();
    a.borrar(madre, &hoy()).unwrap();
    assert_eq!(a.elemento(suelta).unwrap().padre, Some(parches));
}

#[test]
fn borrar_la_de_arriba_no_borra_una_nota_que_nacio_de_su_texto() {
    let mut a = almacen();
    let escrito = "- [ ] Fase\n  - [ ] Guion\n    Con calma.\n  - [ ] Suelta\n- [ ] Maleta\n  - [ ] Ropa\n- [ ] Dos";
    let id = con_texto(&mut a, "Viaje", escrito);
    let (maleta, guion, ropa) = (
        buscar(&a, "Maleta"),
        buscar(&a, "Guion"),
        buscar(&a, "Ropa"),
    );
    a.guardar_texto(maleta, "La azul.", &hoy()).unwrap();
    a.guardar_texto(guion, "Tres actos.", &hoy()).unwrap();
    let antes = a.elementos().unwrap();
    let titulos_de_todas = |a: &Almacen| -> Vec<String> {
        let todas = a.elementos().unwrap();
        todas.into_iter().map(|e| e.titulo).collect()
    };

    // Una de en medio: se van su línea y sus casillas, no la nota de adentro.
    let cambio = a.borrar(buscar(&a, "Fase"), &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Maleta\n  - [ ] Ropa\n- [ ] Dos");
    assert_eq!(a.elemento(guion).unwrap().padre, None);
    assert_eq!(texto(&a, guion), "Tres actos.\n\nCon calma.");
    assert!(!titulos_de_todas(&a).contains(&"Suelta".into()));
    cuadra(&a, id);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    // La de arriba: quedan las dos notas, y Ropa sigue en su maleta.
    let cambio = a.borrar(id, &hoy()).unwrap();
    let mut quedan = titulos_de_todas(&a);
    quedan.sort();
    assert_eq!(quedan, ["Guion", "Maleta", "Ropa"]);
    assert_eq!(texto(&a, maleta), "La azul.\n\n- [ ] Ropa");
    assert_eq!(a.elemento(ropa).unwrap().padre, Some(maleta));
    cuadra(&a, maleta);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);
    cuadra(&a, id);
}

#[test]
fn lo_que_se_agrega_no_se_mete_en_lo_que_cuelga_de_la_ultima() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", "- [ ] Uno\n  Un detalle.\n\nFin.");
    a.crear_subtarea(id, "Dos", &hoy()).unwrap();
    assert_eq!(texto(&a, id), "- [ ] Uno\n  Un detalle.\n- [ ] Dos\n\nFin.");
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
            let elementos = a.elementos().unwrap();
            let suyas = reglas::arbol(&elementos, id);
            let una = (!suyas.is_empty()).then(|| suyas[dado(suyas.len())].1.id);
            // A veces se escribe en el texto de una subtarea.
            let hoja = una.filter(|_| dado(4) == 0).unwrap_or(id);
            let mut lineas: Vec<String> = texto(&a, hoja).split('\n').map(Into::into).collect();
            let i = dado(lineas.len());
            match (dado(16), una) {
                (0, Some(una)) => drop(a.cambiar_estado(una, Estado::Hecha, &hoy()).unwrap()),
                (1, Some(una)) => drop(a.cambiar_estado(una, Estado::Pendiente, &hoy()).unwrap()),
                (2, Some(una)) => drop(a.renombrar(una, &format!("T{paso}"), &hoy()).unwrap()),
                (3, Some(una)) => {
                    let cambio = a.borrar(una, &hoy()).unwrap();
                    // Las unidas y las que tienen nota nunca se van con otra.
                    let quedan = a.elementos().unwrap();
                    let unida = |e: &nucleo::Elemento| e.padre.is_some() && e.hoja.is_none();
                    let otras = elementos.iter().filter(|e| e.id != una);
                    for e in otras.filter(|e| unida(e) || e.tiene_nota()) {
                        assert!(quedan.iter().any(|otra| otra.id == e.id));
                        cuadra(&a, e.id);
                    }
                    if dado(2) == 0 {
                        a.deshacer(&cambio, &hoy()).unwrap();
                        assert_eq!(a.elementos().unwrap(), elementos);
                    }
                }
                (4, _) => drop(a.crear_subtarea(id, &format!("N{paso}"), &hoy()).unwrap()),
                // En el último nivel no se puede, y no cambia nada.
                (9, Some(una)) => drop(a.crear_subtarea(una, &format!("S{paso}"), &hoy())),
                (10, Some(una)) => drop(a.meter(una, suyas[dado(suyas.len())].1.id, &hoy())),
                (11, Some(una)) => {
                    let sacada = a.sacar(una, &hoy()).unwrap();
                    cuadra(&a, una);
                    cuadra(&a, id);
                    if dado(2) == 0 {
                        a.deshacer(&sacada, &hoy()).unwrap();
                        assert_eq!(a.elementos().unwrap(), elementos);
                    } else {
                        drop(a.meter(una, id, &hoy()));
                    }
                }
                (accion, _) => {
                    match accion {
                        5 => drop(lineas.remove(i)),
                        6 => lineas.insert(i, format!("- [ ] L{paso}")),
                        7 => lineas[i] = "- [ ] ".into(),
                        12 | 13 => lineas[i].insert_str(0, "  "),
                        14 => lineas[i] = lineas[i].trim_start().into(),
                        15 => lineas.insert(i, format!("  - [ ] H{paso}")),
                        _ => lineas[i].push('x'),
                    }
                    a.guardar_texto(hoja, &lineas.join("\n"), &hoy()).unwrap();
                    // Ninguna con nota propia se va por cambiar otro texto.
                    let otras = suyas.iter().map(|(_, e)| e).filter(|e| e.id != hoja);
                    for suya in otras.filter(|e| e.tiene_nota()) {
                        assert_eq!(texto(&a, suya.id), suya.texto);
                    }
                }
            }
            cuadra(&a, id);
            // Leer otra vez el mismo texto no cambia nada.
            let quieto = a.elementos().unwrap();
            a.guardar_texto(id, &texto(&a, id), &hoy()).unwrap();
            assert_eq!(a.elementos().unwrap(), quieto);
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

#[test]
fn marcar_en_el_texto_termina_lo_de_abajo_como_en_la_lista() {
    let escrito = "- [ ] Casa\n  - [ ] cocina\n  - [x] baño\n- [ ] Patio";
    let mut a = almacen();
    let id = con_texto(&mut a, "Arreglos", escrito);
    let marcado = escrito.replacen("[ ]", "[x]", 1) + "\nfin";
    let (cuantas, cambio) = a.escribir_texto(id, &marcado, &hoy()).unwrap();
    assert_eq!((cuantas.hechas, cuantas.pendientes), (1, 0));
    let todo = "- [x] Casa\n  - [x] cocina\n  - [x] baño\n- [ ] Patio\nfin";
    assert_eq!(texto(&a, id), todo);
    cuadra(&a, id);

    // Deshacer devuelve cada una a como estaba, y no lo escrito.
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(texto(&a, id), escrito.to_owned() + "\nfin");
    cuadra(&a, id);
    // Lo que ya estaba marcado no vuelve a terminar nada.
    a.guardar_texto(id, &marcado, &hoy()).unwrap();
    let (cuantas, cambio) = a.escribir_texto(id, &(marcado + "."), &hoy()).unwrap();
    assert!(cuantas == Default::default() && cambio.vacio());

    // En una nota son solo casillas.
    let nota = a.crear_nota("Ideas", None, None, &hoy()).unwrap().0;
    a.guardar_texto(nota, escrito, &hoy()).unwrap();
    let marcado = escrito.replacen("[ ]", "[x]", 1);
    let (cuantas, _) = a.escribir_texto(nota, &marcado, &hoy()).unwrap();
    assert_eq!(cuantas, Default::default());
    assert_eq!(texto(&a, nota), marcado);
}

#[test]
fn una_nota_con_casillas_pasa_entera_a_tarea() {
    let escrito = "- [ ] Casa\n\n## Obra\n\n- [x] Pintar\n  - [ ] comprar\n    - [x] rodillo";
    let mut a = almacen();
    let nota = a.crear_nota("Mudanza", None, None, &hoy()).unwrap().0;
    a.guardar_texto(nota, escrito, &hoy()).unwrap();
    a.volver_tarea(nota, Detalles::default(), &hoy()).unwrap();
    let elementos = a.elementos().unwrap();
    let ver: Vec<_> = reglas::arbol(&elementos, nota)
        .into_iter()
        .map(|(nivel, e)| (nivel, e.titulo.as_str(), e.subtitulo.as_str(), e.estado))
        .collect();
    let (falta, hecha) = (Estado::Pendiente, Estado::Hecha);
    let espera = [
        (0, "Casa", "", falta),
        (0, "Pintar", "Obra", hecha),
        (1, "comprar", "", falta),
        (1, "rodillo", "", hecha),
    ];
    assert_eq!(ver, espera);
    assert_eq!(texto(&a, nota), escrito);
}

const PARCHES: &str = "- [ ] Cursor\n- [ ] Unir\n- [x] Vidrio\n- [ ] Pie\n- [ ] Ampliar\n- [ ] Volver\n- [ ] Colores\n- [ ] Botones\n- [ ] Ajustes\n\nLo que vi al usarla un día entero.\n\nEl **cursor** salta al abrir.  \nFalta la luna.\n";

/// Dos notas que son tareas, y una entra en la otra.
fn nota_dentro_de_otra(a: &mut Almacen) -> (Id, Id) {
    let carpeta = a.crear_carpeta("Versiones", None, &hoy()).unwrap().0;
    let mut nota = |titulo, texto, carpeta| {
        let id = a.crear_nota(titulo, carpeta, None, &hoy()).unwrap().0;
        a.guardar_texto(id, texto, &hoy()).unwrap();
        a.volver_tarea(id, Detalles::default(), &hoy()).unwrap();
        id
    };
    let version = nota("v0.1.X Moon App", "Lo que sale en enero.", None);
    let parches = nota("Parches", PARCHES, Some(carpeta));
    a.meter(parches, version, &hoy()).unwrap();
    (version, parches)
}

#[test]
fn una_nota_dentro_de_otra_tarea_sigue_en_notas() {
    let mut a = almacen();
    let (version, parches) = nota_dentro_de_otra(&mut a);
    let en_notas = |a: &Almacen| -> Vec<Id> {
        let todos = a.elementos().unwrap();
        reglas::notas(&todos).map(|e| e.id).collect()
    };
    assert_eq!(en_notas(&a), [version, parches]);
    let nota = a.elemento(parches).unwrap();
    assert_eq!(nota.texto, PARCHES);
    assert!(nota.carpeta.is_some() && nota.padre == Some(version));
    assert_eq!(hijas(&a, parches).len(), 9);

    // Se encuentra por una frase de sus párrafos, y se escribe.
    let halladas = a.buscar_notas("vi al USARLA un dia").unwrap();
    assert_eq!(halladas.len(), 1);
    assert_eq!(halladas[0].id, parches);
    let escrito = PARCHES.to_owned() + "Y algo más.";
    a.escribir_texto(parches, &escrito, &hoy()).unwrap();
    assert_eq!(texto(&a, parches), escrito);
    cuadra(&a, version);

    // La tarea de arriba queda solo como nota, y la de adentro se sigue viendo.
    a.volver_nota(version, &hoy()).unwrap();
    assert_eq!(en_notas(&a), [version, parches]);
}

#[test]
fn una_casilla_entra_en_notas_cuando_se_le_escribe() {
    let mut a = almacen();
    let id = con_texto(&mut a, "MVP", TEXTO);
    let bloqueo = buscar(&a, "Bloqueo");
    let cuantas = |a: &Almacen| reglas::notas(&a.elementos().unwrap()).count();
    // Abrirla vacía no la agrega.
    a.abrir_nota(bloqueo, &hoy()).unwrap();
    a.escribir_texto(bloqueo, "\n ", &hoy()).unwrap();
    assert_eq!(cuantas(&a), 0);
    a.escribir_texto(bloqueo, "Con una lista de sitios.", &hoy())
        .unwrap();
    assert_eq!(cuantas(&a), 1);
    // Una con texto de antes entra al abrirla.
    let home = buscar(&a, "Pantalla Home");
    a.guardar_texto(home, "Tres columnas.", &hoy()).unwrap();
    assert_eq!(cuantas(&a), 1);
    a.abrir_nota(home, &hoy()).unwrap();
    assert_eq!(cuantas(&a), 2);
    cuadra(&a, id);
}

/// Cinco hijas: dos hechas de antes, una en proceso y una con una nieta en su
/// propia nota.
fn con_cinco(a: &mut Almacen) -> Id {
    let texto = "- [ ] uno\n- [ ] dos\n- [ ] tres\n- [ ] cuatro\n- [ ] cinco\n\nCon calma.";
    let id = con_texto(a, "Madre", texto);
    let cinco = buscar(a, "cinco");
    a.guardar_texto(cinco, "Su nota.\n- [ ] nieta", &hoy())
        .unwrap();
    for titulo in ["uno", "dos"] {
        let una = buscar(a, titulo);
        a.cambiar_estado(una, Estado::Hecha, &momento(-3, 9, 0))
            .unwrap();
    }
    a.tomar(buscar(a, "tres"), &hoy()).unwrap();
    id
}

fn estados(a: &Almacen, id: Id) -> Vec<Estado> {
    let elementos = a.elementos().unwrap();
    let todas = reglas::arbol(&elementos, id).into_iter();
    todas.map(|(_, e)| e.estado).collect()
}

#[test]
fn desmarcar_desmarca_todo_lo_de_abajo_y_se_deshace_de_una_vez() {
    let (falta, sigue, hecha) = (Estado::Pendiente, Estado::Proceso, Estado::Hecha);
    let mut a = almacen();
    let id = con_cinco(&mut a);
    let antes = a.elementos().unwrap();
    assert_eq!(estados(&a, id), [hecha, hecha, sigue, falta, falta, falta]);

    let (cuantas, marcar) = a.cambiar_estado(id, hecha, &hoy()).unwrap();
    assert_eq!(cuantas, 4);
    assert_eq!(estados(&a, id), [hecha; 6]);
    // Las de antes conservan su día.
    let uno = a.elemento(buscar(&a, "uno")).unwrap();
    assert_eq!(uno.hecha_dia, Some(dia(-3)));
    let marcadas = a.elementos().unwrap();

    let (cuantas, desmarcar) = a.cambiar_estado(id, falta, &hoy()).unwrap();
    assert_eq!(cuantas, 6);
    assert_eq!(estados(&a, id), [falta; 6]);
    let todas = a.elementos().unwrap();
    assert!(todas.iter().all(|e| e.hecha_dia.is_none()));
    assert!(todas.iter().all(|e| !e.texto.contains("[x]")));
    assert!(a.en_proceso(&hoy()).unwrap().is_empty());
    cuadra(&a, id);

    a.deshacer(&desmarcar, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), marcadas);
    a.deshacer(&marcar, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    // Tomar una hecha también la desmarca.
    a.cambiar_estado(id, hecha, &hoy()).unwrap();
    let cambio = a.tomar(id, &hoy()).unwrap();
    assert_eq!(a.elemento(id).unwrap().estado, sigue);
    assert_eq!(estados(&a, id), [falta; 6]);
    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(estados(&a, id), [hecha; 6]);

    // Pasar de en proceso a pendiente no es desmarcar.
    a.deshacer(&marcar, &hoy()).unwrap();
    a.cambiar_estado(id, sigue, &hoy()).unwrap();
    let (cuantas, _) = a.cambiar_estado(id, falta, &hoy()).unwrap();
    assert_eq!(cuantas, 0);
    assert_eq!(estados(&a, id)[..2], [hecha, hecha]);
}

#[test]
fn desmarcar_en_el_texto_llega_a_otra_nota_y_se_deshace_sin_perder_lo_escrito() {
    let mut a = almacen();
    let id = con_texto(
        &mut a,
        "Mudanza",
        "- [ ] Cocina\n  - [x] platos\n- [ ] Sala",
    );
    let sala = buscar(&a, "Sala");
    a.guardar_texto(sala, "- [x] mesa\n- [ ] silla", &hoy())
        .unwrap();
    a.cambiar_estado(id, Estado::Hecha, &hoy()).unwrap();
    let antes = a.elementos().unwrap();
    let marcado = texto(&a, id);

    let escrito = marcado.replace("[x] Sala", "[ ] Sala") + "\nCon Leo.";
    let (cuantas, cambio) = a.escribir_texto(id, &escrito, &hoy()).unwrap();
    assert_eq!((cuantas.hechas, cuantas.pendientes), (0, 2));
    assert_eq!(texto(&a, sala), "- [ ] mesa\n- [ ] silla");
    assert_eq!(texto(&a, id), escrito);
    // La madre hecha sigue hecha, como antes de esta regla.
    assert_eq!(a.elemento(id).unwrap().estado, Estado::Hecha);
    cuadra(&a, id);

    a.deshacer(&cambio, &hoy()).unwrap();
    assert_eq!(texto(&a, id), marcado.clone() + "\nCon Leo.");
    a.guardar_texto(id, &marcado, &hoy()).unwrap();
    assert_eq!(a.elementos().unwrap(), antes);

    // Dentro del mismo texto.
    let escrito = marcado.replace("[x] Cocina", "[ ] Cocina");
    a.escribir_texto(id, &escrito, &hoy()).unwrap();
    assert!(texto(&a, id).starts_with("- [ ] Cocina\n  - [ ] platos\n- [x] Sala"));
    cuadra(&a, id);
}

#[test]
fn borrar_una_linea_nunca_borra_una_nota_ni_lo_que_tiene_subtareas() {
    let mut a = almacen();
    let escrito =
        "- [ ] Con nota\n- [ ] Madre\n  - [ ] Honda\n- [ ] Simple\n  - [ ] Suya\n- [ ] Con unida";
    let id = con_texto(&mut a, "MVP", escrito);
    let con_nota = buscar(&a, "Con nota");
    let (madre, honda) = (buscar(&a, "Madre"), buscar(&a, "Honda"));
    a.guardar_texto(con_nota, "Un párrafo.", &hoy()).unwrap();
    a.guardar_texto(honda, "Otro.", &hoy()).unwrap();
    a.tomar(con_nota, &hoy()).unwrap();
    let aparte = tarea(&mut a, "Aparte");
    let con_unida = buscar(&a, "Con unida");
    a.meter(aparte, con_unida, &hoy()).unwrap();

    a.guardar_texto(id, "Ya nada.", &hoy()).unwrap();
    // Se van solo las que eran una casilla y nada más, también con las suyas.
    let quedan = [
        (0, "Con nota".to_owned()),
        (0, "Madre".into()),
        (1, "Honda".into()),
        (0, "Con unida".into()),
        (1, "Aparte".into()),
    ];
    let mut hay = arbol(&a, id);
    hay.sort();
    let mut debe = quedan.to_vec();
    debe.sort();
    assert_eq!(hay, debe);
    assert_eq!(texto(&a, con_nota), "Un párrafo.");
    assert_eq!(a.elemento(con_nota).unwrap().estado, Estado::Proceso);
    assert_eq!(a.elemento(honda).unwrap().padre, Some(madre));
    cuadra(&a, id);

    // Pegarla en otra parte es la misma, como estaba.
    a.guardar_texto(id, "- [ ] Con nota\n\nYa nada.", &hoy())
        .unwrap();
    assert_eq!(arbol(&a, id).len(), 5);
    let suya = a.elemento(con_nota).unwrap();
    assert_eq!((suya.hoja, suya.estado), (Some(id), Estado::Proceso));
    cuadra(&a, id);

    // Si su madre baja de nivel a la vez, sube con sus subtareas a donde quepa.
    let otra = con_texto(&mut a, "Otra", "- [ ] A\n- [ ] B\n  - [ ] C");
    let c = buscar(&a, "C");
    a.guardar_texto(c, "Suyo.", &hoy()).unwrap();
    a.guardar_texto(otra, "- [ ] A\n  - [ ] B", &hoy()).unwrap();
    assert_eq!(a.elemento(c).unwrap().padre, Some(otra));
    cuadra(&a, otra);
}
