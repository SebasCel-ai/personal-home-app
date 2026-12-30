use super::*;

/// Un documento donde `|` es el cursor y `<` el ancla de la selección.
fn abrir(texto: &str) -> Documento {
    let punto = |marca: char| {
        let limpio = texto.replace(if marca == '|' { '<' } else { '|' }, "");
        limpio.find(marca).map(|i| {
            let antes = &limpio[..i];
            let linea = antes.matches('\n').count();
            Punto::new(linea, antes.len() - antes.rfind('\n').map_or(0, |n| n + 1))
        })
    };
    let cursor = punto('|').expect("falta el cursor");
    let mut doc = Documento::new(&texto.replace(['|', '<'], ""));
    doc.seleccionar(Seleccion {
        ancla: punto('<').unwrap_or(cursor),
        cursor,
    });
    doc
}

fn ver(doc: &Documento) -> String {
    let mut lineas: Vec<String> = (0..doc.total()).map(|i| doc.linea(i).to_owned()).collect();
    let Seleccion { ancla, cursor } = doc.seleccion();
    let mut marcas = vec![(cursor, '|')];
    if ancla != cursor {
        marcas.push((ancla, '<'));
    }
    marcas.sort();
    for (punto, marca) in marcas.into_iter().rev() {
        lineas[punto.linea].insert(punto.byte, marca);
    }
    lineas.join("\n")
}

fn probar(antes: &str, accion: impl Fn(&mut Documento), despues: &str) {
    let mut doc = abrir(antes);
    let original = doc.texto();
    accion(&mut doc);
    assert_eq!(ver(&doc), despues, "desde {antes:?}");
    let cambiado = doc.texto();
    if cambiado != original {
        doc.deshacer();
        assert_eq!(doc.texto(), original, "deshacer desde {antes:?}");
        doc.rehacer();
        assert_eq!(doc.texto(), cambiado, "rehacer desde {antes:?}");
    }
}

#[test]
fn enter_sigue_y_termina_las_listas() {
    for (antes, despues) in [
        ("- uno|", "- uno\n- |"),
        ("- uno\n- |", "- uno\n|"),
        ("  - |", "- |"),
        ("9. nueve|", "9. nueve\n10. |"),
        ("  - [x] he|cha", "  - [x] he\n  - [ ] |cha"),
        ("- [ ] |", "|"),
        ("> cita|", "> cita\n> |"),
        ("> |", "|"),
        ("ho|la", "ho\n|la"),
        ("```rs|", "```rs\n|\n```"),
        ("```\n  si|\n```", "```\n  si\n  |\n```"),
        ("```\nx\n```|", "```\nx\n```\n|"),
        ("- a<b\ncd|e", "- a\n- |e"),
    ] {
        probar(antes, Documento::partir, despues);
    }
}

#[test]
fn tab_cambia_el_nivel() {
    let mas = |doc: &mut Documento| assert!(doc.sangrar());
    let menos = |doc: &mut Documento| assert!(doc.quitar_sangria());
    probar("- u|no", mas, "  - u|no");
    probar("  - u|no", menos, "- u|no");
    probar("- u|no", menos, "- u|no");
    probar("\t- u|no", menos, "- u|no");
    probar("```\n|x\n```", mas, "```\n  |x\n```");
    let mut doc = abrir("texto|");
    assert!(!doc.sangrar() && !doc.quitar_sangria());
    assert_eq!(doc.texto(), "texto");
}

#[test]
fn ctrl_l_pone_y_marca_casillas() {
    for (antes, despues) in [
        ("ho|la", "- [ ] ho|la"),
        ("- ho|la", "- [ ] ho|la"),
        ("  2. ho|la", "  - [ ] ho|la"),
        ("- [ ] ho|la", "- [x] ho|la"),
        ("- [x] ho|la", "- [ ] ho|la"),
        ("<uno\n\n- [x] dos|", "<- [ ] uno\n\n- [x] dos|"),
        ("<- [ ] uno\n- [x] dos|", "<- [x] uno\n- [x] dos|"),
        ("<- [x] uno\n- [x] dos|", "<- [ ] uno\n- [ ] dos|"),
    ] {
        probar(antes, Documento::alternar_casillas, despues);
    }
    let mut doc = abrir("```\nx|\n```");
    doc.alternar_casillas();
    assert_eq!(doc.texto(), "```\nx\n```");
}

#[test]
fn escribir_corchetes_y_espacio_crea_una_casilla() {
    let espacio = |doc: &mut Documento| doc.escribir(" ");
    probar("[]|", espacio, "- [ ] |");
    probar("  [x]|hola", espacio, "  - [x] |hola");
    probar("a []|", espacio, "a [] |");
}

#[test]
fn negrita_y_cursiva_se_ponen_y_se_quitan() {
    let negrita = |doc: &mut Documento| doc.envolver("**");
    probar("un <dos| tres", negrita, "un **<dos|** tres");
    probar("un **<dos|** tres", negrita, "un <dos| tres");
    probar("un |", negrita, "un **|**");
    probar("un |dos<", |doc| doc.escribir("="), "un ==<dos|==");
    probar("<ñandú|", |doc| doc.escribir("*"), "*<ñandú|*");
    probar("<a\nb|", negrita, "<a\nb|");
}

#[test]
fn retroceso_quita_el_signo_y_une_lineas() {
    for (antes, despues) in [
        ("  - |uno", "- |uno"),
        ("- [ ] |uno", "|uno"),
        ("uno\n|dos", "uno|dos"),
        ("añ|o", "a|o"),
        ("👨‍👩‍👧|", "|"),
        ("|", "|"),
        ("a<b\nc|d", "a|d"),
    ] {
        probar(antes, |doc| doc.borrar_atras(Tramo::Letra), despues);
    }
    let palabra = |doc: &mut Documento| doc.borrar_atras(Tramo::Palabra);
    probar("hola, niño  |", palabra, "hola, |");
    probar("hola,|", palabra, "hola|");
    probar("- |hola", palabra, "|hola");
}

#[test]
fn suprimir_borra_hacia_adelante() {
    probar("a|ño", |doc| doc.borrar_adelante(Tramo::Letra), "a|o");
    probar(
        "uno|\ndos",
        |doc| doc.borrar_adelante(Tramo::Letra),
        "uno|dos",
    );
    probar(
        "a|  niño b",
        |doc| doc.borrar_adelante(Tramo::Palabra),
        "a| b",
    );
    probar("fin|", |doc| doc.borrar_adelante(Tramo::Letra), "fin|");
}

#[test]
fn copiar_y_pegar_varias_lineas() {
    let doc = abrir("uno\n- d<os\ntres\ncua|tro");
    assert_eq!(doc.seleccionado(), "os\ntres\ncua");
    probar("a|b", |doc| doc.pegar("1\r\n2\r3"), "a1\n2\n3|b");
    probar("x<yy\nzz|w", |doc| doc.pegar("ñ"), "xñ|w");
}

#[test]
fn deshacer_junta_lo_escrito_seguido() {
    let mut doc = Documento::new("");
    let escribir = |doc: &mut Documento, texto: &str, ms: u64| {
        doc.ahora += Duration::from_millis(ms);
        doc.escribir(texto);
    };
    for letra in ["n", "i", "ñ", "o"] {
        escribir(&mut doc, letra, 100);
    }
    escribir(&mut doc, " ", 100);
    escribir(&mut doc, "a", 100);
    escribir(&mut doc, "b", 2000);
    let mut vistos = Vec::new();
    while doc.texto() != "" {
        doc.deshacer();
        vistos.push(doc.texto());
    }
    assert_eq!(vistos, ["niño a", "niño ", "niño", ""]);
    doc.deshacer();
    for _ in 0..9 {
        doc.rehacer();
    }
    assert_eq!(doc.texto(), "niño ab");
}

#[test]
fn marcar_no_mueve_el_cursor_y_se_deshace() {
    let mut doc = abrir("- [ ] uno\ndo|s");
    doc.marcar(0);
    assert_eq!(ver(&doc), "- [x] uno\ndo|s");
    doc.marcar(1);
    doc.marcar(7);
    doc.deshacer();
    assert_eq!(ver(&doc), "- [ ] uno\ndo|s");
}

#[test]
fn el_cursor_no_entra_en_el_signo_de_la_lista() {
    let doc = abrir("uno\n|- dos");
    assert_eq!(doc.seleccion().cursor, Punto::new(1, 2));
    let izquierda = |extiende| doc.a_la_izquierda(Punto::new(1, 2), Tramo::Letra, extiende);
    assert_eq!(izquierda(false), Punto::new(0, 3));
    assert_eq!(izquierda(true), Punto::new(1, 0));
    assert_eq!(
        doc.a_la_derecha(Punto::new(0, 3), Tramo::Letra),
        Punto::new(1, 2)
    );
    let mut doc = abrir("|- dos");
    doc.escribir("x");
    assert_eq!(ver(&doc), "- x|dos");
}

#[test]
fn salta_por_palabras() {
    let doc = Documento::new("el niño, corrió");
    let derecha = |byte| doc.a_la_derecha(Punto::new(0, byte), Tramo::Palabra).byte;
    assert_eq!([derecha(0), derecha(3), derecha(8)], [3, 8, 10]);
    let izquierda = |byte| {
        doc.a_la_izquierda(Punto::new(0, byte), Tramo::Palabra, false)
            .byte
    };
    assert_eq!([izquierda(17), izquierda(10), izquierda(8)], [10, 8, 3]);
    assert_eq!(doc.palabra_en(Punto::new(0, 4)), 3..8);
}

/// Un generador pequeño y repetible, para no traer otra dependencia.
struct Azar(u64);

impl Azar {
    fn hasta(&mut self, tope: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % tope as u64) as usize
    }
}

const REVUELTO: &str = "# Título\r\n\r\n- uno  \r\n\t* [X] dos\n1) tres\r\n> cita\r\n```js\r\nlet a = 'ñ' \r\n```\r\n| a | b |\r\n|---|:-:|\r\n| `x` | **y** |\r\n***\r\nfin 👨‍👩‍👧 á\u{301}  \r\n\r\n";

#[test]
fn guarda_el_texto_tal_como_estaba() {
    for texto in [
        REVUELTO,
        "",
        "\n",
        "\r\n",
        "a\r",
        "a\n\r\nb",
        "\u{feff}hola",
    ] {
        assert_eq!(Documento::new(texto).texto(), texto);
    }
    let mut doc = Documento::new(REVUELTO);
    doc.seleccionar(Seleccion::en(Punto::new(5, 6)));
    doc.escribir("!");
    doc.partir();
    assert_eq!(
        doc.texto(),
        REVUELTO.replace("> cita\r\n", "> cita!\r\n> \r\n")
    );
}

#[test]
fn cualquier_serie_de_teclas_se_puede_deshacer() {
    for semilla in 1..200u64 {
        let mut azar = Azar(semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut doc = Documento::new(REVUELTO);
        for _ in 0..60 {
            doc.ahora += Duration::from_millis(azar.hasta(1200) as u64);
            let mut punto = || {
                let linea = azar.hasta(doc.total());
                Punto::new(linea, azar.hasta(doc.linea(linea).len() + 2))
            };
            let (ancla, cursor) = (punto(), punto());
            let quieto = azar.hasta(3) == 0;
            doc.seleccionar(Seleccion {
                ancla: if quieto { ancla } else { cursor },
                cursor,
            });
            match azar.hasta(13) {
                0 | 1 => doc.escribir(["ñ", "á", " ", "`", "*", "="][azar.hasta(6)]),
                2 => doc.partir(),
                3 => doc.borrar_atras(Tramo::Letra),
                4 => doc.borrar_atras(Tramo::Palabra),
                5 => doc.borrar_adelante(Tramo::Palabra),
                6 => drop(doc.sangrar()),
                7 => drop(doc.quitar_sangria()),
                8 => doc.alternar_casillas(),
                9 => doc.envolver("**"),
                10 => doc.pegar("```\n- [ ] x\n```\r\n"),
                11 => doc.marcar(cursor.linea),
                _ => doc.deshacer(),
            }
            assert_eq!(doc.tipos(), analizar(&doc.lineas));
        }
        let ultimo = doc.texto();
        let pasos = doc.atras.len();
        while !doc.atras.is_empty() {
            doc.deshacer();
        }
        assert_eq!(doc.texto(), REVUELTO, "semilla {semilla}");
        for _ in 0..pasos {
            doc.rehacer();
        }
        assert_eq!(doc.texto(), ultimo, "semilla {semilla}");
    }
}

#[test]
fn reemplazar_desde_fuera_conserva_el_cursor() {
    let mut doc = abrir("- [ ] uno\n\nhola|");
    doc.reemplazar("- [x] uno\n- [ ] dos\n\nhola");
    assert_eq!(ver(&doc), "- [x] uno\n- [ ] dos\n\nhola|");
    doc.deshacer();
    assert_eq!(ver(&doc), "- [ ] uno\n\nhola|");
    doc.reemplazar("");
    assert_eq!(ver(&doc), "|");
}
