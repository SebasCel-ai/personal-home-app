//! Dice qué es cada línea de la nota: así el dibujo, las teclas y las casillas
//! leen lo mismo. Funciones puras; nunca cambian el texto.

use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tipo {
    #[default]
    Parrafo,
    /// De 1 a 6 numerales.
    Titulo(u8),
    Division,
    Casilla {
        hecha: bool,
    },
    Vineta,
    Numero,
    Cita,
    /// `abre` y `cierra` son las líneas con los tres acentos.
    Codigo {
        abre: bool,
        cierra: bool,
    },
    /// `separa` es la línea de guiones bajo la cabecera.
    Tabla {
        cabecera: bool,
        separa: bool,
        columnas: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Linea {
    pub tipo: Tipo,
    /// Nivel de sangría de una lista, desde 0.
    pub nivel: u8,
    /// Byte donde empieza el texto de una lista, después de la sangría y del
    /// signo. Es 0 en lo que no es lista.
    pub inicio: usize,
    /// Las líneas de una misma tabla o de un mismo código comparten número.
    /// Es 0 en las demás.
    pub bloque: u32,
    /// Lenguaje del código, vacío si no lo dice.
    pub lenguaje: Rc<str>,
    /// Es una casilla hecha o cuelga de una: se ve tachada.
    pub tachada: bool,
}

impl Linea {
    pub fn es_lista(&self) -> bool {
        self.inicio > 0
    }

    pub fn es_codigo(&self) -> bool {
        matches!(self.tipo, Tipo::Codigo { .. })
    }
}

/// Una casilla del texto, para volverla subtarea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Casilla {
    /// Lo escrito después de `[ ]`, sin espacios a los lados.
    pub texto: String,
    pub hecha: bool,
    /// Número de línea, desde 0.
    pub linea: usize,
    /// Nivel de sangría, desde 0.
    pub nivel: u8,
    /// El título más cercano hacia arriba, sin numerales.
    pub subtitulo: Option<String>,
}

/// Todas las casillas, en orden. Las de un bloque de código no cuentan.
pub fn casillas(texto: &str) -> Vec<Casilla> {
    let lineas = separar(texto);
    casillas_de(&lineas, &analizar(&lineas))
}

pub(crate) fn casillas_de<T: AsRef<str>>(lineas: &[T], tipos: &[Linea]) -> Vec<Casilla> {
    let mut subtitulo = None;
    let mut encontradas = Vec::new();
    for (numero, (texto, linea)) in lineas.iter().zip(tipos).enumerate() {
        let texto = texto.as_ref();
        match linea.tipo {
            Tipo::Titulo(nivel) => {
                let titulo = texto[nivel as usize + 1..].trim();
                subtitulo = (!titulo.is_empty()).then(|| titulo.to_owned());
            }
            Tipo::Casilla { hecha } => encontradas.push(Casilla {
                texto: texto[linea.inicio..].trim().to_owned(),
                hecha,
                linea: numero,
                nivel: linea.nivel,
                subtitulo: subtitulo.clone(),
            }),
            _ => {}
        }
    }
    encontradas
}

/// Las líneas sin su fin de línea, sea `\n` o `\r\n`.
pub(crate) fn separar(texto: &str) -> Vec<&str> {
    texto
        .split('\n')
        .map(|linea| linea.strip_suffix('\r').unwrap_or(linea))
        .collect()
}

pub fn analizar<T: AsRef<str>>(lineas: &[T]) -> Vec<Linea> {
    // Un código sin cerrar todavía no es código.
    let ultimo_cierre = lineas
        .iter()
        .rposition(|linea| valla(linea.as_ref()) == Some(""));
    let mut tipos: Vec<Linea> = Vec::with_capacity(lineas.len());
    let mut codigo: Option<(u32, Rc<str>)> = None;
    let mut bloque = 0;

    for (i, texto) in lineas.iter().enumerate() {
        let texto = texto.as_ref();
        let valla = valla(texto);
        if let Some((bloque, lenguaje)) = codigo.clone() {
            let cierra = valla == Some("");
            if cierra {
                codigo = None;
            }
            tipos.push(Linea {
                tipo: Tipo::Codigo {
                    abre: false,
                    cierra,
                },
                bloque,
                lenguaje,
                ..Default::default()
            });
            continue;
        }
        if let Some(lenguaje) = valla
            && ultimo_cierre.is_some_and(|cierre| cierre > i)
        {
            bloque += 1;
            let lenguaje: Rc<str> = lenguaje.into();
            codigo = Some((bloque, lenguaje.clone()));
            tipos.push(Linea {
                tipo: Tipo::Codigo {
                    abre: true,
                    cierra: false,
                },
                bloque,
                lenguaje,
                ..Default::default()
            });
            continue;
        }
        if es_fila(texto) {
            if let Some(Linea {
                tipo: Tipo::Tabla { columnas, .. },
                bloque,
                ..
            }) = tipos.last()
            {
                let (columnas, bloque) = (*columnas, *bloque);
                tipos.push(Linea {
                    tipo: Tipo::Tabla {
                        cabecera: false,
                        separa: es_separador(texto),
                        columnas,
                    },
                    bloque,
                    ..Default::default()
                });
                continue;
            }
            if lineas.get(i + 1).is_some_and(|l| es_separador(l.as_ref())) {
                bloque += 1;
                let barras = texto.trim().matches('|').count();
                tipos.push(Linea {
                    tipo: Tipo::Tabla {
                        cabecera: true,
                        separa: false,
                        columnas: (barras - 1).min(u16::MAX as usize) as u16,
                    },
                    bloque,
                    ..Default::default()
                });
                continue;
            }
        }
        tipos.push(suelta(texto));
    }
    tachar(lineas, &mut tipos);
    tipos
}

/// De una casilla hecha cuelga lo que sigue con más sangría, hasta la próxima
/// línea de su nivel. También el párrafo pegado debajo, que en Markdown es parte
/// de ella: el editor no deja sangrar un párrafo.
fn tachar<T: AsRef<str>>(lineas: &[T], tipos: &mut [Linea]) {
    let mut hecha: Option<usize> = None;
    let mut vacia_antes = true;
    for i in 0..tipos.len() {
        let texto = lineas[i].as_ref();
        if texto.trim().is_empty() {
            vacia_antes = true;
            continue;
        }
        // Un código cuelga entero o no: vale la sangría de su primera línea.
        if matches!(tipos[i].tipo, Tipo::Codigo { abre: false, .. }) {
            tipos[i].tachada = hecha.is_some();
            continue;
        }
        let nivel = sangria(texto) / 2;
        let pegado = !vacia_antes && tipos[i].tipo == Tipo::Parrafo;
        if hecha.is_some_and(|de| nivel <= de && !pegado) {
            hecha = None;
        }
        if hecha.is_none() && tipos[i].tipo == (Tipo::Casilla { hecha: true }) {
            hecha = Some(nivel);
        }
        tipos[i].tachada = hecha.is_some();
        vacia_antes = false;
    }
}

/// Lo que se sabe mirando solo esa línea.
fn suelta(texto: &str) -> Linea {
    let de = |tipo| Linea {
        tipo,
        ..Default::default()
    };
    let numerales = texto.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&numerales) && texto.as_bytes().get(numerales) == Some(&b' ') {
        return de(Tipo::Titulo(numerales as u8));
    }
    if texto.len() >= 3 && (texto.bytes().all(|b| b == b'-') || texto.bytes().all(|b| b == b'*')) {
        return de(Tipo::Division);
    }
    let resto = texto.trim_start();
    let sangria = texto.len() - resto.len();
    if let Some((tipo, signo)) = signo_de_lista(resto) {
        return Linea {
            tipo,
            nivel: nivel(&texto[..sangria]),
            inicio: sangria + signo,
            ..Default::default()
        };
    }
    de(if texto.starts_with('>') {
        Tipo::Cita
    } else {
        Tipo::Parrafo
    })
}

/// El tipo de lista y los bytes que ocupa su signo con el espacio final.
fn signo_de_lista(resto: &str) -> Option<(Tipo, usize)> {
    let bytes = resto.as_bytes();
    match bytes {
        [
            b'-' | b'*' | b'+',
            b' ',
            b'[',
            marca @ (b' ' | b'x' | b'X'),
            b']',
            b' ',
            ..,
        ] => {
            let hecha = *marca != b' ';
            Some((Tipo::Casilla { hecha }, 6))
        }
        [b'-' | b'*' | b'+', b' ', ..] => Some((Tipo::Vineta, 2)),
        _ => {
            let cifras = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
            let numero = cifras > 0
                && matches!(bytes.get(cifras), Some(b'.' | b')'))
                && bytes.get(cifras + 1) == Some(&b' ');
            numero.then_some((Tipo::Numero, cifras + 2))
        }
    }
}

/// Dos espacios o una tabulación por nivel, hasta seis.
fn nivel(blancos: &str) -> u8 {
    (sangria(blancos) / 2).min(6) as u8
}

/// Cuántas columnas hay antes del texto.
fn sangria(texto: &str) -> usize {
    let blancos = texto.chars().take_while(|c| c.is_whitespace());
    blancos.map(|c| if c == '\t' { 2 } else { 1 }).sum()
}

/// El lenguaje de una línea de tres acentos, o nada si no lo es.
pub(crate) fn valla(texto: &str) -> Option<&str> {
    let lenguaje = texto.trim().strip_prefix("```")?.trim_start();
    lenguaje
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
        .then_some(lenguaje)
}

fn es_fila(texto: &str) -> bool {
    let texto = texto.trim();
    texto.len() >= 2 && texto.starts_with('|') && texto.ends_with('|')
}

fn es_separador(texto: &str) -> bool {
    let texto = texto.trim();
    texto.len() >= 3
        && es_fila(texto)
        && texto
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, ':' | '|' | '-'))
}

/// Largo de lo que va antes del texto de una cita: `>` y un espacio si lo hay.
pub(crate) fn signo_de_cita(texto: &str) -> usize {
    if texto.starts_with("> ") { 2 } else { 1 }
}

/// Las líneas que no se ven cuando las casillas aparecen aparte como subtareas:
/// las casillas con texto, los títulos que solo tienen casillas y las líneas
/// vacías que quedan entre ellas.
pub(crate) fn ocultas<T: AsRef<str>>(lineas: &[T], tipos: &[Linea]) -> Vec<bool> {
    let vacia = |i: usize| lineas[i].as_ref().trim().is_empty();
    let es_titulo = |i: usize| matches!(tipos[i].tipo, Tipo::Titulo(_));
    let total = tipos.len();
    let mut ocultas: Vec<bool> = (0..total)
        .map(|i| {
            matches!(tipos[i].tipo, Tipo::Casilla { .. })
                && !lineas[i].as_ref()[tipos[i].inicio..].trim().is_empty()
        })
        .collect();
    for i in (0..total).filter(|i| es_titulo(*i)) {
        let mut hay = false;
        let mut j = i + 1;
        while j < total && !es_titulo(j) && (ocultas[j] || vacia(j)) {
            hay |= ocultas[j];
            j += 1;
        }
        if hay && (j == total || es_titulo(j)) {
            ocultas[i] = true;
        }
    }
    for i in 1..total.saturating_sub(1) {
        if vacia(i) && ocultas[i - 1] {
            ocultas[i] = true;
        }
    }
    ocultas
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tipos(texto: &str) -> Vec<Tipo> {
        analizar(&separar(texto))
            .into_iter()
            .map(|l| l.tipo)
            .collect()
    }

    #[test]
    fn reconoce_cada_linea() {
        let casos = [
            ("## Hola", Tipo::Titulo(2)),
            ("##Hola", Tipo::Parrafo),
            ("####### Siete", Tipo::Parrafo),
            ("## ", Tipo::Titulo(2)),
            ("---", Tipo::Division),
            ("****", Tipo::Division),
            ("- uno", Tipo::Vineta),
            ("-uno", Tipo::Parrafo),
            ("- [ ] uno", Tipo::Casilla { hecha: false }),
            ("* [X] uno", Tipo::Casilla { hecha: true }),
            ("- [ ]", Tipo::Vineta),
            ("12) doce", Tipo::Numero),
            ("1.uno", Tipo::Parrafo),
            (">cita", Tipo::Cita),
            ("", Tipo::Parrafo),
            ("| sola |", Tipo::Parrafo),
        ];
        for (texto, tipo) in casos {
            assert_eq!(tipos(texto), [tipo], "{texto:?}");
        }
    }

    #[test]
    fn la_sangria_da_el_nivel_y_el_inicio() {
        for (texto, nivel, inicio) in [
            ("- a", 0, 2),
            ("  - a", 1, 4),
            ("\t\t- [ ] a", 2, 8),
            ("   10. a", 1, 7),
            ("                    - a", 6, 22),
        ] {
            let linea = suelta(texto);
            assert_eq!((linea.nivel, linea.inicio), (nivel, inicio), "{texto:?}");
        }
    }

    #[test]
    fn el_codigo_necesita_cierre() {
        let abre = Tipo::Codigo {
            abre: true,
            cierra: false,
        };
        let dentro = Tipo::Codigo {
            abre: false,
            cierra: false,
        };
        let cierra = Tipo::Codigo {
            abre: false,
            cierra: true,
        };
        assert_eq!(
            tipos("```js\n# no\n```\nfin"),
            [abre, dentro, cierra, Tipo::Parrafo]
        );
        assert_eq!(tipos("```js\n# sí"), [Tipo::Parrafo, Tipo::Titulo(1)]);
        let lineas = analizar(&["```js", "x", "```", "```", "```"]);
        assert_eq!(&*lineas[1].lenguaje, "js");
        assert_eq!(lineas[2].bloque, 1);
        assert_eq!(lineas[3].bloque, 2);
    }

    #[test]
    fn la_tabla_necesita_su_separador() {
        let lineas = analizar(&["| a | b |", "| --- | :-: |", "| 1 | 2 |", "fuera"]);
        assert_eq!(
            lineas[0].tipo,
            Tipo::Tabla {
                cabecera: true,
                separa: false,
                columnas: 2
            }
        );
        assert!(matches!(lineas[1].tipo, Tipo::Tabla { separa: true, .. }));
        assert!(matches!(
            lineas[2].tipo,
            Tipo::Tabla {
                separa: false,
                cabecera: false,
                columnas: 2
            }
        ));
        assert_eq!(lineas[3].tipo, Tipo::Parrafo);
    }

    #[test]
    fn las_casillas_llevan_linea_estado_y_subtitulo() {
        let texto = "- [ ] suelta\r\n## Pantallas\r\n\r\n- [x] Home \r\n  - [ ] Tareas\r\n```\r\n- [ ] no\r\n```\r\n## \r\n- [ ] sin\r\n";
        let de = |texto: &str, hecha, linea, nivel, subtitulo: Option<&str>| Casilla {
            texto: texto.into(),
            hecha,
            linea,
            nivel,
            subtitulo: subtitulo.map(Into::into),
        };
        assert_eq!(
            casillas(texto),
            [
                de("suelta", false, 0, 0, None),
                de("Home", true, 3, 0, Some("Pantallas")),
                de("Tareas", false, 4, 1, Some("Pantallas")),
                de("sin", false, 9, 0, None),
            ]
        );
    }

    #[test]
    fn lo_que_cuelga_de_una_casilla_hecha_se_tacha() {
        // Cada línea empieza con `x` si debe verse tachada.
        let casos = [
            // Lo que escribió el usuario: una viñeta con sus renglones debajo.
            "x- [x] Llamar\nx  - Preguntar por\nx    el horario\nx  y el precio\n.- Otra",
            // Niveles, líneas vacías de por medio y casillas hijas sin marcar.
            "x- [x] A\n.\nx  - [ ] b\nx    - c\n.\nx  suelto\n.- [ ] B\n.  - d",
            // El párrafo pegado cuelga; tras una línea vacía, solo con sangría.
            "x- [x] A\nxpegado\nxsigue\n.\n.aparte",
            "x- [x] A\n.## Título\n.texto",
            "x- [x] A\n.- viñeta de su nivel\n.pegado a la viñeta",
            // Una hija hecha solo tacha lo suyo.
            ".- [ ] A\nx  - [X] b\nx    c\n.  - d",
            "x- [x] A\nx  ```js\nxconst x = 1\nx  ```\n.- [ ] B",
            ".```\n.- [x] no\n.  tampoco\n.```\n.nada",
        ];
        for caso in casos {
            let lineas: Vec<&str> = caso.split('\n').map(|l| &l[1..]).collect();
            let esperado: Vec<bool> = caso.split('\n').map(|l| l.starts_with('x')).collect();
            let tachadas: Vec<bool> = analizar(&lineas).iter().map(|l| l.tachada).collect();
            assert_eq!(tachadas, esperado, "{caso}");
        }
    }

    #[test]
    fn oculta_las_casillas_y_los_titulos_que_solo_tienen_casillas() {
        let lineas = separar("texto\n\n## A\n\n- [ ] uno\n\n## B\nalgo\n- [ ] \n");
        assert_eq!(
            ocultas(&lineas, &analizar(&lineas)),
            [
                false, false, true, true, true, true, false, false, false, false
            ]
        );
    }
}
