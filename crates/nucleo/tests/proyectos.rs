mod comun;

use comun::{almacen, hoy, tarea};
use nucleo::{Almacen, Elemento, Estado, Id, proyectos::tareas_de};

fn proyecto(a: &mut Almacen, nombre: &str) -> Id {
    a.crear_proyecto(nombre, &hoy()).unwrap().0
}

fn titulos(a: &Almacen, proyecto: Id) -> Vec<String> {
    let elementos = a.elementos().unwrap();
    let suyas = tareas_de(&elementos, proyecto).into_iter();
    suyas.map(|t| t.titulo.clone()).collect()
}

/// Dos proyectos, cada uno con una tarea que tiene una subtarea del otro.
struct Cruzadas {
    a: Almacen,
    moon: Id,
    papa: Id,
    mvp: Id,
    pantallas: Id,
    copia: Id,
    wireframes: Id,
    iconos: Id,
}

fn cruzadas() -> Cruzadas {
    let mut a = almacen();
    let (moon, papa) = (proyecto(&mut a, "Moon"), proyecto(&mut a, "App de papá"));
    let mut con = |titulo: &str, proyecto: Id| {
        let id = tarea(&mut a, titulo);
        a.poner_proyecto(id, Some(proyecto), &hoy()).unwrap();
        id
    };
    let (mvp, wireframes) = (con("MVP", moon), con("Wireframes", papa));
    let mut sub = |madre: Id, titulo: &str| a.crear_subtarea(madre, titulo, &hoy()).unwrap().0;
    let (pantallas, copia) = (sub(mvp, "Pantallas"), sub(mvp, "Copia para papá"));
    let iconos = sub(wireframes, "Copiar los íconos");
    a.poner_proyecto(copia, Some(papa), &hoy()).unwrap();
    a.poner_proyecto(iconos, Some(moon), &hoy()).unwrap();
    Cruzadas {
        a,
        moon,
        papa,
        mvp,
        pantallas,
        copia,
        wireframes,
        iconos,
    }
}

#[test]
fn una_subtarea_de_otro_proyecto_sale_en_el_suyo() {
    let mut c = cruzadas();
    assert_eq!(titulos(&c.a, c.moon), ["MVP", "Copiar los íconos"]);
    assert_eq!(titulos(&c.a, c.papa), ["Wireframes", "Copia para papá"]);

    // Lo que está dentro de una nota no es una tarea.
    c.a.volver_nota(c.mvp, &hoy()).unwrap();
    assert_eq!(titulos(&c.a, c.moon), ["Copiar los íconos"]);
    assert_eq!(titulos(&c.a, c.papa), ["Wireframes"]);
}

#[test]
fn borrar_un_proyecto_solo_lo_suelta_tambien_en_las_subtareas() {
    let mut c = cruzadas();
    c.a.cambiar_estado(c.pantallas, Estado::Hecha, &hoy())
        .unwrap();
    let nota = c.a.crear_nota("Por qué", None, Some(c.moon), &hoy());
    let nota = nota.unwrap().0;
    let antes = c.a.elementos().unwrap();

    let deshacer = c.a.borrar_proyecto(c.moon, &hoy()).unwrap();
    let quedan = c.a.proyectos().unwrap();
    assert_eq!(quedan.iter().map(|p| p.id).collect::<Vec<_>>(), [c.papa]);
    let de = |id: Id| c.a.elemento(id).unwrap().proyecto;
    for id in [c.mvp, c.pantallas, c.iconos, nota] {
        assert_eq!(de(id), None);
    }
    assert_eq!([de(c.wireframes), de(c.copia)], [Some(c.papa); 2]);

    // No se pierde nada más: ni el texto, ni el estado, ni quién las contiene.
    let sueltas: Vec<Elemento> = antes.iter().cloned().map(|e| sin(c.moon, e)).collect();
    assert_eq!(c.a.elementos().unwrap(), sueltas);

    c.a.deshacer(&deshacer, &hoy()).unwrap();
    assert_eq!(c.a.elementos().unwrap(), antes);
    assert_eq!(c.a.proyecto(c.moon).unwrap().nombre, "Moon");
}

fn sin(proyecto: Id, mut elemento: Elemento) -> Elemento {
    elemento.proyecto = elemento.proyecto.filter(|suyo| *suyo != proyecto);
    elemento
}

#[test]
fn al_borrar_el_proyecto_de_una_tarea_borrada_deshacer_la_trae_de_vuelta() {
    let mut c = cruzadas();
    let deshacer = c.a.borrar(c.mvp, &hoy()).unwrap();
    c.a.borrar_proyecto(c.moon, &hoy()).unwrap();
    c.a.deshacer(&deshacer, &hoy()).unwrap();
    let mvp = c.a.elemento(c.mvp).unwrap();
    assert_eq!(mvp.titulo, "MVP");
    // Señala a un proyecto que ya no existe: se muestra como si no tuviera.
    assert!(c.a.proyecto(c.moon).is_err());
}
