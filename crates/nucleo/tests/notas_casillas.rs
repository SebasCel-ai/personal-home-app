mod comun;

use comun::*;
use nucleo::{
    Almacen, Columna,
    Columna::*,
    DetallesTarea, Id, Tarea,
    notas::casillas::{Conocida, casillas, emparejar},
};

/// Guarda el texto como al hacer una pausa y lo sincroniza.
fn escribir(a: &mut Almacen, nota: Id, cuerpo: &str) {
    a.guardar_cuerpo(nota, cuerpo, &manana()).unwrap();
    a.sincronizar_nota(nota, &manana()).unwrap();
}

fn con_nota(cuerpo: &str) -> (Almacen, Id) {
    let mut a = almacen();
    let nota = a.crear_nota("Nota", "", "", &manana()).unwrap();
    escribir(&mut a, nota, cuerpo);
    (a, nota)
}

fn tarea(a: &Almacen, titulo: &str) -> Tarea {
    let tareas = a.tareas().unwrap();
    let mut iguales = tareas.into_iter().filter(|t| t.titulo == titulo);
    let tarea = iguales.next().unwrap_or_else(|| panic!("falta {titulo}"));
    assert!(iguales.next().is_none(), "{titulo} está repetida");
    tarea
}

fn mover(a: &mut Almacen, titulo: &str, destino: Columna) -> Id {
    let id = tarea(a, titulo).id;
    a.mover_tarea(id, destino, None, &manana()).unwrap();
    id
}

fn cuerpo(a: &Almacen, nota: Id) -> String {
    a.nota(nota).unwrap().cuerpo
}

#[test]
fn reconoce_las_formas_de_casilla() {
    let vistas: Vec<(bool, String)> = casillas(
        "[ ] uno\n- [ ] dos\n  * [x] tres\n\t+ [X] cuatro\n1. [ ] cinco\n12) [ ] seis\n[ ]\tsiete",
    )
    .into_iter()
    .map(|c| (c.hecha, c.titulo))
    .collect();
    let esperadas = [
        (false, "uno"),
        (false, "dos"),
        (true, "tres"),
        (true, "cuatro"),
        (false, "cinco"),
        (false, "seis"),
        (false, "siete"),
    ];
    assert_eq!(vistas, esperadas.map(|(h, t)| (h, t.to_string())));

    for no in [
        "[] a",
        "[x](http://x.co)",
        "[ ]pegado",
        "[y] a",
        "-[ ] a",
        "a [ ] b",
        "[[ ]] a",
        "[",
        "- [",
        "[ñ] a",
        "> [ ] cita",
    ] {
        assert_eq!(casillas(no), [], "{no}");
    }
}

#[test]
fn la_marca_apunta_al_byte_correcto() {
    let texto = "ñandú\n\n  - [ ] ñu\n[x] fin";
    let vistas = casillas(texto);
    assert_eq!(&texto[vistas[0].marca - 1..=vistas[0].marca + 1], "[ ]");
    assert_eq!(&texto[vistas[1].marca - 1..=vistas[1].marca + 1], "[x]");
    assert_eq!((vistas[0].linea, vistas[1].linea), (2, 3));
}

#[test]
fn en_un_bloque_de_codigo_no_hay_tareas() {
    let (a, _) = con_nota("```\n[ ] ejemplo\n```\n[ ] real");
    assert_eq!(titulos(&a, Bandeja), ["real"]);
}

#[test]
fn una_casilla_crea_una_tarea_enlazada_en_la_bandeja() {
    let (mut a, nota) = con_nota("# Lista\n[ ] pintar mañana\n- [ ] barrer\n[x] ya hecha\n[ ]");
    assert_eq!(titulos(&a, Bandeja), ["pintar", "barrer"]);
    assert_eq!(a.tareas().unwrap().len(), 2);
    let pintar = tarea(&a, "pintar");
    assert_eq!(pintar.nota_id, Some(nota));
    assert_eq!(pintar.fecha, manana().dia.succ_opt());

    // Repetir no cambia nada.
    let otra = a.sincronizar_nota(nota, &manana()).unwrap();
    assert_eq!(otra, Default::default());
    assert_eq!(tarea(&a, "pintar"), pintar);
}

#[test]
fn escribir_despacio_no_crea_duplicados() {
    let (mut a, nota) = con_nota("[ ] C");
    let id = tarea(&a, "C").id;
    for texto in ["Comp", "Comprar", "Comprar p", "Conprar pan", "Comprar pan"] {
        escribir(&mut a, nota, &format!("[ ] {texto}"));
        assert_eq!(a.tareas().unwrap().len(), 1, "{texto}");
    }
    assert_eq!(tarea(&a, "Comprar pan").id, id);
}

#[test]
fn corregir_y_mover_a_la_vez_conserva_cada_tarea() {
    let (mut a, nota) = con_nota("[ ] llamar a Ana\n[ ] regar las plantas\n[ ] leer");
    let ids = ["llamar a Ana", "regar las plantas", "leer"].map(|t| tarea(&a, t).id);
    escribir(
        &mut a,
        nota,
        "texto\n[ ] leer\n[ ] nueva\n[ ] llamar a Ana María\n\n- [ ] regar las plantas",
    );
    let despues = ["llamar a Ana María", "regar las plantas", "leer"].map(|t| tarea(&a, t).id);
    assert_eq!(ids, despues);
    assert_eq!(a.tareas().unwrap().len(), 4);
}

#[test]
fn borrar_la_linea_borra_solo_lo_que_nadie_empezo() {
    let (mut a, nota) = con_nota("[ ] a uno\n[ ] b dos\n[ ] c tres\n[ ] d cuatro\n[ ] e cinco");
    mover(&mut a, "b dos", Hoy);
    mover(&mut a, "c tres", Hecho);
    let enfocada = tarea(&a, "d cuatro").id;
    a.sumar_enfoque(enfocada, 5, &manana()).unwrap();
    let con_hora = DetallesTarea {
        titulo: "e cinco".into(),
        hora: Some(noche().hora),
        nota_id: Some(nota),
        ..Default::default()
    };
    a.editar_tarea(tarea(&a, "e cinco").id, con_hora, &manana())
        .unwrap();

    escribir(&mut a, nota, "");
    let mut quedan: Vec<String> = a.tareas().unwrap().into_iter().map(|t| t.titulo).collect();
    quedan.sort();
    assert_eq!(quedan, ["b dos", "c tres", "d cuatro", "e cinco"]);
}

#[test]
fn cortar_y_pegar_recupera_la_tarea_empezada() {
    let (mut a, nota) = con_nota("[ ] informe\n[ ] otra");
    let id = mover(&mut a, "informe", Curso);
    escribir(&mut a, nota, "[ ] otra");
    let otra_nota = a.crear_nota("Otra", "", "", &manana()).unwrap();
    escribir(&mut a, otra_nota, "[ ] informe");
    let vuelta = tarea(&a, "informe");
    assert_eq!((vuelta.id, vuelta.columna), (id, Curso));
    assert_eq!(vuelta.nota_id, Some(otra_nota));
}

#[test]
fn repetir_una_tarea_terminada_crea_otra() {
    let (mut a, nota) = con_nota("[ ] comprar pan");
    mover(&mut a, "comprar pan", Hecho);
    escribir(&mut a, nota, "");
    escribir(&mut a, nota, "[ ] comprar pan");
    assert_eq!(titulos(&a, Bandeja), ["comprar pan"]);
    assert_eq!(titulos(&a, Hecho), ["comprar pan"]);
}

#[test]
fn vaciar_la_casilla_para_reescribirla_no_pierde_la_tarea() {
    let (mut a, nota) = con_nota("[ ] escribir el informe");
    let id = mover(&mut a, "escribir el informe", Hoy);
    escribir(&mut a, nota, "[ ] ");
    escribir(&mut a, nota, "[ ] escribir el informe final");
    assert_eq!(tarea(&a, "escribir el informe final").id, id);
    assert_eq!(a.tareas().unwrap().len(), 1);
}

#[test]
fn abrir_una_cerca_de_codigo_no_borra_las_tareas_de_abajo() {
    let (mut a, nota) = con_nota("[ ] uno\n```\nx\n```");
    let id = tarea(&a, "uno").id;
    escribir(&mut a, nota, "```\n[ ] uno\n```\nx\n```");
    assert_eq!(tarea(&a, "uno").id, id);
}

#[test]
fn marcar_va_en_los_dos_sentidos() {
    let (mut a, nota) = con_nota("- [ ] uno\n- [ ] dos");
    // De la nota al tablero, y de vuelta a la Bandeja, nunca a Hoy.
    mover(&mut a, "uno", Hoy);
    escribir(&mut a, nota, "- [x] uno\n- [ ] dos");
    assert_eq!(tarea(&a, "uno").columna, Hecho);
    escribir(&mut a, nota, "- [ ] uno\n- [ ] dos");
    assert_eq!(tarea(&a, "uno").columna, Bandeja);

    // Del tablero a la nota.
    mover(&mut a, "dos", Hecho);
    assert_eq!(a.traer_marcas(&manana()).unwrap(), [nota]);
    assert_eq!(cuerpo(&a, nota), "- [ ] uno\n- [x] dos");
    assert!(a.traer_marcas(&manana()).unwrap().is_empty());
    mover(&mut a, "dos", Hoy);
    let sincronizada = a.sincronizar_nota(nota, &manana()).unwrap();
    assert_eq!(sincronizada.cuerpo.as_deref(), Some("- [ ] uno\n- [ ] dos"));
    assert_eq!(tarea(&a, "dos").columna, Hoy);
}

#[test]
fn traer_marcas_respeta_lo_que_aun_no_se_sincroniza() {
    let (mut a, nota) = con_nota("[ ] uno\n[ ] dos");
    mover(&mut a, "dos", Hecho);
    let texto = "[x] uno\nmás\n[ ] a medias\n[ ] dos y pico";
    a.guardar_cuerpo(nota, texto, &manana()).unwrap();
    a.traer_marcas(&manana()).unwrap();
    assert_eq!(
        cuerpo(&a, nota),
        "[x] uno\nmás\n[ ] a medias\n[x] dos y pico"
    );
    assert_eq!(a.tareas().unwrap().len(), 2);
    assert_eq!(tarea(&a, "uno").columna, Bandeja);
}

#[test]
fn entre_lineas_iguales_se_marca_la_correcta() {
    let (mut a, nota) = con_nota("[ ] leche\n[ ] leche");
    let ids: Vec<Id> = a.tareas().unwrap().iter().map(|t| t.id).collect();
    escribir(&mut a, nota, "[x] leche\n[ ] leche");
    assert_eq!(ver(&a, ids[0]).columna, Hecho);
    assert_eq!(ver(&a, ids[1]).columna, Bandeja);
    // Al borrar la hecha, la otra sigue pendiente.
    escribir(&mut a, nota, "[ ] leche");
    assert_eq!(ver(&a, ids[1]).columna, Bandeja);
    assert_eq!(a.tareas().unwrap().len(), 2);
}

#[test]
fn la_fecha_se_calcula_al_escribirla_y_no_se_mueve() {
    let (mut a, nota) = con_nota("[ ] pagar mañana");
    let fecha = tarea(&a, "pagar").fecha;
    // Al día siguiente se corrige el texto, no la fecha.
    let despues = momento("2026-03-12T09:00:00-05:00");
    a.guardar_cuerpo(nota, "[ ] pagar luz mañana", &despues)
        .unwrap();
    a.sincronizar_nota(nota, &despues).unwrap();
    assert_eq!(tarea(&a, "pagar luz").fecha, fecha);

    a.guardar_cuerpo(nota, "[ ] pagar luz viernes", &despues)
        .unwrap();
    a.sincronizar_nota(nota, &despues).unwrap();
    let luz = tarea(&a, "pagar luz");
    assert_eq!(luz.fecha, Some("2026-03-13".parse().unwrap()));

    escribir(&mut a, nota, "[ ] pagar luz");
    let luz = tarea(&a, "pagar luz");
    assert_eq!((luz.fecha, luz.columna), (None, Bandeja));
}

#[test]
fn para_hoy_se_queda_en_la_bandeja() {
    let (a, _) = con_nota("[ ] pagar hoy");
    let pagar = tarea(&a, "pagar");
    assert_eq!((pagar.fecha, pagar.columna), (Some(manana().dia), Bandeja));
}

#[test]
fn cambiar_el_titulo_en_el_tablero_no_se_deshace_desde_la_nota() {
    let (mut a, nota) = con_nota("[ ] uno");
    let id = tarea(&a, "uno").id;
    let detalles = DetallesTarea {
        titulo: "uno mejor".into(),
        fecha: Some(manana().dia),
        hora: None,
        nota_id: Some(nota),
    };
    a.editar_tarea(id, detalles, &manana()).unwrap();
    escribir(&mut a, nota, "hola\n[ ] uno");
    assert_eq!(ver(&a, id).titulo, "uno mejor");
    assert_eq!(ver(&a, id).fecha, Some(manana().dia));
}

#[test]
fn una_tarea_borrada_en_el_tablero_no_vuelve_sola() {
    let (mut a, nota) = con_nota("[ ] uno");
    a.borrar_tarea(tarea(&a, "uno").id, &manana()).unwrap();
    escribir(&mut a, nota, "[ ] uno\nmás texto");
    a.traer_marcas(&manana()).unwrap();
    assert!(a.tareas().unwrap().is_empty());
}

#[test]
fn borrar_la_nota_conserva_sus_tareas_y_restaurarla_el_enlace() {
    let (mut a, nota) = con_nota("[ ] uno");
    a.borrar_nota(nota, &manana()).unwrap();
    mover(&mut a, "uno", Hecho);
    assert!(a.traer_marcas(&manana()).unwrap().is_empty());
    a.restaurar_nota(nota, &manana()).unwrap();
    a.traer_marcas(&manana()).unwrap();
    assert_eq!(cuerpo(&a, nota), "[x] uno");
}

#[test]
fn reescribir_del_todo_una_tarea_empezada_no_la_cambia() {
    let (mut a, nota) = con_nota("[ ] escribir el informe");
    let id = mover(&mut a, "escribir el informe", Hoy);
    escribir(&mut a, nota, "[ ] comprar pan");
    assert_eq!(ver(&a, id).titulo, "escribir el informe");
    assert_eq!(titulos(&a, Bandeja), ["comprar pan"]);
}

/// Con cualquier mezcla de cambios, ninguna línea se une a dos tareas y las que
/// no cambiaron siguen siendo la misma.
#[test]
fn emparejar_nunca_repite_y_respeta_lo_que_no_cambio() {
    let mut semilla: u64 = 7;
    let mut azar = |hasta: usize| {
        semilla = semilla
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (semilla >> 33) as usize % hasta
    };
    for _ in 0..400 {
        let total = azar(12);
        let mut lineas: Vec<(Option<usize>, String)> = (0..total)
            .map(|i| {
                (
                    Some(i),
                    format!("[ ] {}{i}", ["abcdef ", "ghijkl ", "mnopqr "][azar(3)]),
                )
            })
            .collect();
        let texto = |lineas: &[(Option<usize>, String)]| {
            let textos: Vec<&str> = lineas.iter().map(|(_, t)| t.as_str()).collect();
            textos.join("\n")
        };
        let antes: Vec<Conocida> = casillas(&texto(&lineas))
            .into_iter()
            .map(|c| Conocida {
                titulo: c.titulo,
                fecha: c.fecha,
                hecha: c.hecha,
            })
            .collect();
        for _ in 0..azar(6) {
            let donde = azar(lineas.len() + 1);
            match azar(3) {
                0 => lineas.insert(donde, (None, format!("[ ] stuvwx {}", 100 + azar(900)))),
                1 if donde < lineas.len() => drop(lineas.remove(donde)),
                _ if donde < lineas.len() => {
                    let linea = lineas.remove(donde);
                    lineas.insert(azar(lineas.len() + 1), linea);
                }
                _ => {}
            }
        }
        let parejas = emparejar(&antes, &casillas(&texto(&lineas)));
        let mut vistas: Vec<usize> = parejas.iter().flatten().copied().collect();
        vistas.sort_unstable();
        let unicas = vistas.len();
        vistas.dedup();
        assert_eq!(vistas.len(), unicas);
        for ((original, linea), pareja) in lineas.iter().zip(&parejas) {
            if original.is_some() {
                assert_eq!(original, pareja, "{linea}");
            }
        }
    }
}

#[test]
fn renombrar_en_el_tablero_cambia_su_linea_y_nada_mas() {
    let (mut a, nota) =
        con_nota("Café ☕\n- [ ] pan\n  1. [x] hecha\n* [ ]  llamar a Ana, el viernes\nfin");
    let pan = tarea(&a, "pan").id;
    let ana = mover(&mut a, "llamar a Ana", Hoy);
    a.renombrar_tarea(pan, " comprar  pan\ncon ñ ", &manana())
        .unwrap();
    a.renombrar_tarea(ana, "escribir a Ana", &manana()).unwrap();
    assert_eq!(a.traer_marcas(&manana()).unwrap(), [nota]);
    let texto =
        "Café ☕\n- [ ] comprar pan con ñ\n  1. [x] hecha\n* [ ]  escribir a Ana, el viernes\nfin";
    assert_eq!(cuerpo(&a, nota), texto);
    // Ya están de acuerdo: ni otra vuelta ni sincronizar cambian nada.
    assert!(a.traer_marcas(&manana()).unwrap().is_empty());
    let igual = a.sincronizar_nota(nota, &manana()).unwrap();
    assert_eq!((igual.cuerpo, igual.tareas), (None, false));
    assert_eq!(a.tareas().unwrap().len(), 2);
    assert_eq!(ver(&a, pan).titulo, "comprar pan con ñ");
}

#[test]
fn renombrar_y_marcar_a_la_vez_llega_al_sincronizar() {
    let (mut a, nota) = con_nota("[ ] uno\n[ ] dos");
    let uno = mover(&mut a, "uno", Hecho);
    a.renombrar_tarea(uno, "otra cosa muy distinta", &manana())
        .unwrap();
    escribir(&mut a, nota, "hola\n[ ] uno\n[ ] dos más");
    assert_eq!(
        cuerpo(&a, nota),
        "hola\n[x] otra cosa muy distinta\n[ ] dos más"
    );
    assert_eq!(a.tareas().unwrap().len(), 2);
}

#[test]
fn si_la_linea_tambien_cambio_manda_la_nota() {
    let (mut a, nota) = con_nota("[ ] comprar pan");
    let id = tarea(&a, "comprar pan").id;
    a.renombrar_tarea(id, "ir a la tienda", &manana()).unwrap();
    // Texto guardado que aún no se sincroniza.
    a.guardar_cuerpo(nota, "[ ] comprar pan blanco", &manana())
        .unwrap();
    assert!(a.traer_marcas(&manana()).unwrap().is_empty());
    a.sincronizar_nota(nota, &manana()).unwrap();
    assert_eq!(ver(&a, id).titulo, "comprar pan blanco");
    assert_eq!(cuerpo(&a, nota), "[ ] comprar pan blanco");
    assert_eq!(a.tareas().unwrap().len(), 1);
}

#[test]
fn una_fecha_escrita_al_renombrar_cuenta_como_en_la_nota() {
    let (mut a, nota) = con_nota("[ ] pan");
    let id = tarea(&a, "pan").id;
    a.renombrar_tarea(id, "leche mañana", &manana()).unwrap();
    a.traer_marcas(&manana()).unwrap();
    assert_eq!(cuerpo(&a, nota), "[ ] leche");
    assert_eq!(ver(&a, id).titulo, "leche");
    assert_eq!(ver(&a, id).fecha, manana().dia.succ_opt());

    // Sin nota, el nombre queda tal cual.
    let suelta = crear(&mut a, "suelta", Bandeja, &manana());
    a.renombrar_tarea(suelta, "leche mañana", &manana())
        .unwrap();
    assert_eq!(ver(&a, suelta).titulo, "leche mañana");
}

#[test]
fn un_nombre_que_la_nota_leeria_distinto_no_la_toca() {
    let (mut a, nota) = con_nota("[ ] pan viernes");
    let id = tarea(&a, "pan").id;
    a.renombrar_tarea(id, "ir a la", &manana()).unwrap();
    assert!(a.traer_marcas(&manana()).unwrap().is_empty());
    assert_eq!(cuerpo(&a, nota), "[ ] pan viernes");
    assert_eq!(a.tareas().unwrap().len(), 1);
}

#[test]
fn una_tarea_estrena_nota_y_la_misma_linea_no_la_duplica() {
    let mut a = almacen();
    let id = crear(&mut a, "repasar", Curso, &manana());
    let nota = a.crear_nota_de_tarea(id, &manana()).unwrap();
    assert_eq!(ver(&a, id).nota_id, Some(nota));
    assert_eq!(a.nota(nota).unwrap().titulo, "repasar");
    escribir(&mut a, nota, "- [ ] repasar");
    assert_eq!(a.tareas().unwrap().len(), 1);
    assert_eq!(ver(&a, id).columna, Curso);
}
