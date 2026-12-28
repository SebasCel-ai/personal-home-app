mod comun;

use comun::*;
use nucleo::{
    Error,
    notas::{
        bloques::{Bloque, bloques},
        enlaces::enlaces,
    },
};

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
    assert!(matches!(
        a.guardar_cuerpo(id, "x", &noche()),
        Err(Error::NoExiste)
    ));

    a.restaurar_nota(id, &noche()).unwrap();
    assert_eq!(a.nota(id).unwrap().cuerpo, "[ ] pintar");
}

#[test]
fn buscar_ignora_tildes_y_mayusculas_y_pone_antes_los_titulos() {
    let mut a = almacen();
    let titulo = a.crear_nota("Café de MAÑANA", "", "", &manana()).unwrap();
    let texto = a
        .crear_nota("Compras", "", "leche\nun cafe\u{301} molido", &noche())
        .unwrap();
    a.crear_nota("Otra", "", "nada", &noche()).unwrap();

    let hallar = |a: &nucleo::Almacen, texto: &str| -> Vec<nucleo::Id> {
        let notas = a.buscar_notas(texto).unwrap();
        notas.into_iter().map(|n| n.id).collect()
    };
    assert_eq!(hallar(&a, "CAFE"), [titulo, texto]);
    assert_eq!(hallar(&a, "café"), [titulo, texto]);
    // Todas las palabras, en cualquier orden y entre título y texto.
    assert_eq!(hallar(&a, "molido compras"), [texto]);
    assert_eq!(hallar(&a, "cafe otra"), []);
    assert_eq!(hallar(&a, "  "), []);
    assert_eq!(hallar(&a, "100%"), []);

    let nota = a.buscar_notas("molido").unwrap().remove(0);
    assert_eq!(nota.fragmento, "un cafe\u{301} molido");

    // La búsqueda sigue al texto, al título y al borrado.
    a.guardar_cuerpo(texto, "té", &noche()).unwrap();
    a.renombrar_nota(titulo, "Desayuno", &noche()).unwrap();
    assert_eq!(hallar(&a, "cafe"), []);
    assert_eq!(hallar(&a, "TE"), [texto]);
    a.borrar_nota(texto, &noche()).unwrap();
    assert_eq!(hallar(&a, "te"), []);
}

#[test]
fn las_carpetas_se_guardan_limpias() {
    let mut a = almacen();
    let id = a
        .crear_nota("x", " Casa \\ Ideas/ ", "", &manana())
        .unwrap();
    assert_eq!(a.nota(id).unwrap().carpeta, "Casa/Ideas");
    a.mover_nota(id, " / ", &manana()).unwrap();
    assert_eq!(a.nota(id).unwrap().carpeta, "");
}

#[test]
fn un_enlace_lleva_a_su_nota_o_la_crea() {
    let mut a = almacen();
    let ahora = manana();
    let casa = a.crear_nota("Ideas", "Casa", "", &ahora).unwrap();
    let trabajo = a.crear_nota("Ideas", "Trabajo", "", &ahora).unwrap();

    // La de la misma carpeta; con carpeta escrita, esa.
    assert_eq!(a.nota_enlazada("ideas", "Casa").unwrap(), Some(casa));
    assert_eq!(
        a.nota_enlazada("Ideas#uno", "Trabajo").unwrap(),
        Some(trabajo)
    );
    assert_eq!(
        a.nota_enlazada("Trabajo/Ideas", "Casa").unwrap(),
        Some(trabajo)
    );
    assert_eq!(a.nota_enlazada("rabajo/Ideas", "Casa").unwrap(), None);

    let nueva = a.abrir_enlace("Pintura", "Casa", &ahora).unwrap();
    assert_eq!(a.nota(nueva).unwrap().carpeta, "Casa");
    assert_eq!(a.abrir_enlace("PINTURA", "", &ahora).unwrap(), nueva);
    assert_eq!(a.notas().unwrap().len(), 3);
}

#[test]
fn renombrar_corrige_los_enlaces_que_llevaban_a_la_nota() {
    let mut a = almacen();
    let ahora = manana();
    let sala = a.crear_nota("Sala", "Casa", "", &ahora).unwrap();
    a.crear_nota("Sala", "Hotel", "", &ahora).unwrap();
    let cuerpo = "[[sala]] [[Casa/Sala#Luz|la sala]] [[Hotel/Sala]] [[Salas]]";
    let otra = a.crear_nota("Plan", "Casa", cuerpo, &ahora).unwrap();

    a.renombrar_nota(sala, "Salón", &ahora).unwrap();
    assert_eq!(
        a.nota(otra).unwrap().cuerpo,
        "[[Salón]] [[Casa/Salón#Luz|la sala]] [[Hotel/Sala]] [[Salas]]"
    );
    assert!(matches!(
        a.renombrar_nota(sala, "  ", &ahora),
        Err(Error::TextoVacio)
    ));
}

#[test]
fn los_enlaces_raros_no_rompen_nada() {
    let ver = |texto: &str| -> Vec<(String, String)> {
        enlaces(texto)
            .iter()
            .map(|e| {
                assert!(texto[e.rango.clone()].starts_with("[["));
                (e.destino.into(), e.visible.into())
            })
            .collect()
    };
    let par = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(ver("[[]] [[ ]] [[|x]] [[#y]] [[sin cerrar"), []);
    assert_eq!(ver("[[a [[ñandú]]"), [par("ñandú", "ñandú")]);
    assert_eq!(ver("[[a|b]][[c|]]"), [par("a", "b"), par("c", "c")]);
    assert_eq!(ver("[[a\nb]]"), []);
}

#[test]
fn la_lectura_separa_los_bloques() {
    let cuerpo = "---\ntags: x\n---\n# Título #\nuno\ndos\n\n- [x] hecha\n  1. punto\n[ ] suelta\n\
                  > cita\n> más\n***\n```rust\n# no\n```\n#no es título\n- a";
    let punto = |sangria, marca: &str, texto: &str| Bloque::Punto {
        sangria,
        marca: marca.into(),
        texto: texto.into(),
    };
    let casilla = |linea, hecha, texto: &str| Bloque::Casilla {
        sangria: 0,
        linea,
        hecha,
        texto: texto.into(),
    };
    assert_eq!(
        bloques(cuerpo),
        [
            Bloque::Titulo {
                nivel: 1,
                texto: "Título".into()
            },
            Bloque::Parrafo("uno\ndos".into()),
            casilla(7, true, "hecha"),
            punto(1, "1.", "punto"),
            casilla(9, false, "suelta"),
            Bloque::Cita("cita\nmás".into()),
            Bloque::Separador,
            Bloque::Codigo("# no".into()),
            Bloque::Parrafo("#no es título".into()),
            punto(0, "•", "a"),
        ]
    );
    assert_eq!(bloques(""), []);
    assert_eq!(bloques("---\n\n---").len(), 2);
}
