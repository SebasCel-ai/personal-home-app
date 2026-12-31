//! Formato dentro de una línea: negrita, enlaces, colores del código…
//!
//! El resultado son tramos seguidos que cubren todo el texto, sin huecos. Los
//! signos (`**`, `==`…) son tramos con `signo`, para mostrarlos u ocultarlos.

use std::ops::Range;

/// Color de un tramo. El valor exacto está en `TemaEditor`, en `editor.slint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tono {
    /// El del texto de la nota.
    #[default]
    Texto,
    Signo,
    Titulo,
    Negrita,
    Resaltado,
    /// Lo tachado, y las casillas hechas con lo que cuelga de ellas.
    Apagado,
    CodigoEnLinea,
    Enlace,
    Cita,
    Cabecera,
    Codigo,
    Comentario,
    Cadena,
    Palabra,
    /// El número o el guion de una lista.
    Lista,
    /// El lenguaje sobre un bloque de código.
    Lenguaje,
    /// Lo mismo con el puntero encima.
    Encima,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Estilo {
    pub tono: Tono,
    pub peso: u16,
    pub cursiva: bool,
    pub tachado: bool,
    pub enlace: bool,
    /// Letra de código, más pequeña que la de su línea.
    pub codigo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tramo {
    pub rango: Range<usize>,
    pub estilo: Estilo,
    pub signo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Resaltado,
    Codigo,
    Enlace,
}

/// Lo que se dibuja como una sola pieza, con sus signos incluidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pieza {
    pub rango: Range<usize>,
    pub clase: Clase,
    /// Dónde está la dirección, si es un enlace.
    pub destino: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Formato {
    pub tramos: Vec<Tramo>,
    pub piezas: Vec<Pieza>,
}

impl Formato {
    pub fn poner(&mut self, rango: Range<usize>, estilo: Estilo) {
        if !rango.is_empty() {
            self.tramos.push(Tramo {
                rango,
                estilo,
                signo: false,
            });
        }
    }

    pub fn signo(&mut self, rango: Range<usize>, estilo: Estilo) {
        if !rango.is_empty() {
            self.tramos.push(Tramo {
                rango,
                estilo: Estilo {
                    tono: Tono::Signo,
                    peso: 400,
                    ..estilo
                },
                signo: true,
            });
        }
    }

    /// Todo del mismo gris, para lo que ya está hecho. Los signos no cambian.
    pub fn apagar(&mut self) {
        for tramo in self.tramos.iter_mut().filter(|t| !t.signo) {
            tramo.estilo.tono = Tono::Apagado;
        }
    }

    /// Da formato a `linea[rango]`, que empieza con el estilo `base`.
    pub fn dentro(&mut self, linea: &str, rango: Range<usize>, base: Estilo) {
        let texto = &linea[rango.clone()];
        let en = rango.start;
        let mut suelto = 0;
        let mut i = 0;
        while i < texto.len() {
            let Some((clase, largo)) = marca_en(texto, i) else {
                i += texto[i..].chars().next().map_or(1, char::len_utf8);
                continue;
            };
            self.poner(en + suelto..en + i, base);
            let fin = i + largo;
            self.marca(linea, en + i..en + fin, clase, base);
            i = fin;
            suelto = fin;
        }
        self.poner(en + suelto..rango.end, base);
    }

    fn marca(&mut self, linea: &str, rango: Range<usize>, marca: Marca, base: Estilo) {
        let (signos, estilo) = match marca {
            Marca::Codigo => (
                1,
                Estilo {
                    tono: Tono::CodigoEnLinea,
                    codigo: true,
                    ..base
                },
            ),
            Marca::Negrita => (
                2,
                Estilo {
                    tono: Tono::Negrita,
                    peso: 600,
                    ..base
                },
            ),
            Marca::Resaltado => (
                2,
                Estilo {
                    tono: Tono::Resaltado,
                    ..base
                },
            ),
            Marca::Tachado => (
                2,
                Estilo {
                    tono: Tono::Apagado,
                    tachado: true,
                    ..base
                },
            ),
            Marca::Cursiva => (
                1,
                Estilo {
                    cursiva: true,
                    ..base
                },
            ),
            Marca::Enlace { cierre } => {
                let estilo = Estilo {
                    tono: Tono::Enlace,
                    enlace: true,
                    ..base
                };
                let cierre = rango.start + cierre;
                self.signo(rango.start..rango.start + 1, estilo);
                self.poner(rango.start + 1..cierre, estilo);
                self.signo(cierre..rango.end, estilo);
                self.piezas.push(Pieza {
                    destino: cierre + 2..rango.end - 1,
                    clase: Clase::Enlace,
                    rango,
                });
                return;
            }
        };
        let interior = rango.start + signos..rango.end - signos;
        self.signo(rango.start..interior.start, estilo);
        if marca == Marca::Codigo {
            self.poner(interior.clone(), estilo);
        } else {
            self.dentro(linea, interior.clone(), estilo);
        }
        self.signo(interior.end..rango.end, estilo);
        let clase = match marca {
            Marca::Codigo => Clase::Codigo,
            Marca::Resaltado => Clase::Resaltado,
            _ => return,
        };
        self.piezas.push(Pieza {
            rango,
            clase,
            destino: 0..0,
        });
    }

    /// Colorea una línea de un bloque de código.
    pub fn codigo(&mut self, linea: &str, lenguaje: &str) {
        let base = Estilo {
            tono: Tono::Codigo,
            peso: 400,
            ..Default::default()
        };
        let numeral = matches!(
            lenguaje,
            "py" | "python" | "bash" | "sh" | "yaml" | "toml" | "rb"
        );
        let mut suelto = 0;
        let mut i = 0;
        while i < linea.len() {
            let hallado = comentario(&linea[i..], numeral)
                .map(|n| (n, Tono::Comentario))
                .or_else(|| cadena(&linea[i..]).map(|n| (n, Tono::Cadena)))
                .or_else(|| palabra(linea, i).map(|n| (n, Tono::Palabra)));
            let Some((largo, tono)) = hallado else {
                i += linea[i..].chars().next().map_or(1, char::len_utf8);
                continue;
            };
            self.poner(suelto..i, base);
            let peso = if tono == Tono::Palabra { 500 } else { 400 };
            self.poner(i..i + largo, Estilo { tono, peso, ..base });
            i += largo;
            suelto = i;
        }
        self.poner(suelto..linea.len(), base);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marca {
    Codigo,
    Negrita,
    Resaltado,
    Tachado,
    /// `cierre` es dónde está `](`, contando desde el corchete.
    Enlace {
        cierre: usize,
    },
    Cursiva,
}

/// La marca que empieza justo en `i` y cuántos bytes ocupa.
fn marca_en(texto: &str, i: usize) -> Option<(Marca, usize)> {
    let resto = &texto[i..];
    match resto.as_bytes()[0] {
        b'`' => {
            let cierre = resto[1..].find('`').filter(|n| *n > 0)?;
            Some((Marca::Codigo, cierre + 2))
        }
        b'*' => doble(resto, "**")
            .map(|n| (Marca::Negrita, n))
            .or_else(|| simple(resto, '*').map(|n| (Marca::Cursiva, n))),
        b'=' => doble(resto, "==").map(|n| (Marca::Resaltado, n)),
        b'~' => doble(resto, "~~").map(|n| (Marca::Tachado, n)),
        b'[' => {
            let cierre = resto[1..].find(['[', ']']).filter(|n| *n > 0)? + 1;
            let direccion = resto[cierre..].strip_prefix("](")?;
            let largo = direccion.find(|c: char| matches!(c, '(' | ')') || c.is_whitespace())?;
            (largo > 0 && direccion[largo..].starts_with(')'))
                .then_some((Marca::Enlace { cierre }, cierre + 2 + largo + 1))
        }
        // Un guion bajo dentro de una palabra no es cursiva: `mi_variable_x`.
        b'_' if !texto[..i].ends_with(es_de_palabra) => {
            let largo = simple(resto, '_')?;
            (!resto[largo..].starts_with(es_de_palabra)).then_some((Marca::Cursiva, largo))
        }
        _ => None,
    }
}

fn doble(resto: &str, signo: &str) -> Option<usize> {
    let dentro = resto.strip_prefix(signo)?;
    let primera = dentro.chars().next().filter(|c| !c.is_whitespace())?;
    let desde = primera.len_utf8();
    let cierre = dentro[desde..].find(signo)? + desde;
    Some(cierre + 2 * signo.len())
}

fn simple(resto: &str, signo: char) -> Option<usize> {
    let dentro = &resto[1..];
    dentro
        .chars()
        .next()
        .filter(|c| !c.is_whitespace() && *c != signo)?;
    Some(dentro.find(signo)? + 2)
}

pub(crate) fn es_de_palabra(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn comentario(resto: &str, numeral: bool) -> Option<usize> {
    if numeral {
        return resto.starts_with('#').then_some(resto.len());
    }
    if resto.starts_with("//") {
        return Some(resto.len());
    }
    resto.strip_prefix("/*")?.find("*/").map(|n| n + 4)
}

fn cadena(resto: &str) -> Option<usize> {
    let comilla = resto
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'))?;
    let mut letras = resto.char_indices().skip(1);
    while let Some((i, c)) = letras.next() {
        if c == comilla {
            return Some(i + 1);
        }
        if c == '\\' && comilla != '`' {
            letras.next()?;
        }
    }
    None
}

fn palabra(linea: &str, i: usize) -> Option<usize> {
    let de_ascii = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let bytes = linea.as_bytes();
    if i > 0 && de_ascii(&bytes[i - 1]) {
        return None;
    }
    let largo = bytes[i..].iter().take_while(|b| de_ascii(b)).count();
    PALABRAS.contains(&&linea[i..i + largo]).then_some(largo)
}

#[rustfmt::skip]
const PALABRAS: &[&str] = &[
    "const", "let", "var", "function", "return", "if", "else", "for", "while", "class", "extends",
    "new", "import", "from", "export", "default", "async", "await", "try", "catch", "throw",
    "typeof", "def", "in", "not", "and", "or", "None", "True", "False", "true", "false", "null",
    "undefined", "fn", "use", "pub", "struct", "impl", "match", "mut", "interface", "type",
    "SELECT", "FROM", "WHERE",
];

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los tramos como texto: `{…}` son signos y la letra dice el estilo.
    fn ver(texto: &str) -> String {
        let mut formato = Formato::default();
        let base = Estilo {
            peso: 400,
            ..Default::default()
        };
        formato.dentro(texto, 0..texto.len(), base);
        let mut fin = 0;
        let mut salida = String::new();
        for tramo in &formato.tramos {
            assert_eq!(tramo.rango.start, fin, "hueco en {texto:?}");
            fin = tramo.rango.end;
            let trozo = &texto[tramo.rango.clone()];
            if tramo.signo {
                salida += &format!("{{{trozo}}}");
                continue;
            }
            let e = tramo.estilo;
            for (hay, letra) in [
                (e.peso == 600, "N"),
                (e.cursiva, "C"),
                (e.tachado, "T"),
                (e.codigo, "K"),
                (e.enlace, "E"),
                (e.tono == Tono::Resaltado, "R"),
            ] {
                if hay {
                    salida += letra;
                }
            }
            salida += &format!("[{trozo}]");
        }
        assert_eq!(fin, texto.len(), "no cubre {texto:?}");
        salida
    }

    #[test]
    fn da_formato_dentro_de_la_linea() {
        for (texto, esperado) in [
            ("a **b** c", "[a ]{**}N[b]{**}[ c]"),
            ("*ñandú*", "{*}C[ñandú]{*}"),
            ("_á_ y mi_variable_x", "{_}C[á]{_}[ y mi_variable_x]"),
            ("==a **b**==", "{==}R[a ]{**}N[b]{**}{==}"),
            ("`**no**`", "{`}K[**no**]{`}"),
            ("~~x~~", "{~~}T[x]{~~}"),
            (
                "[Slint](https://slint.dev)",
                "{[}E[Slint]{](https://slint.dev)}",
            ),
            ("[a](b c) [ ] [x]", "[[a](b c) [ ] [x]]"),
            ("2 * 3 * 4 ** 5", "[2 * 3 * 4 ** 5]"),
            ("**sin cerrar", "[**sin cerrar]"),
            ("****", "[****]"),
            ("``", "[``]"),
        ] {
            assert_eq!(ver(texto), esperado, "{texto:?}");
        }
    }

    #[test]
    fn el_enlace_sabe_su_direccion() {
        let texto = "ver [aquí](https://slint.dev) ya";
        let mut formato = Formato::default();
        formato.dentro(texto, 0..texto.len(), Estilo::default());
        let pieza = &formato.piezas[0];
        assert_eq!(pieza.clase, Clase::Enlace);
        assert_eq!(&texto[pieza.destino.clone()], "https://slint.dev");
    }

    #[test]
    fn colorea_el_codigo() {
        let tonos = |linea: &str, lenguaje: &str| {
            let mut formato = Formato::default();
            formato.codigo(linea, lenguaje);
            formato
                .tramos
                .iter()
                .map(|t| (linea[t.rango.clone()].to_owned(), t.estilo.tono))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            tonos(r#"let letra = "a\"b" // fin"#, "js"),
            [
                ("let".into(), Tono::Palabra),
                (" letra = ".into(), Tono::Codigo),
                (r#""a\"b""#.into(), Tono::Cadena),
                (" ".into(), Tono::Codigo),
                ("// fin".into(), Tono::Comentario),
            ]
        );
        assert_eq!(tonos("# hola", "py")[0].1, Tono::Comentario);
        assert_eq!(tonos("# hola", "js")[0].1, Tono::Codigo);
        assert_eq!(tonos("'sin cerrar", "js")[0].1, Tono::Codigo);
    }
}
