//! Las líneas `- [ ]` de un texto. Funciones puras.
//!
//! # Cómo se reconoce la misma línea
//!
//! El texto es libre y sin marcas ocultas: se comparan las casillas de antes con
//! las de ahora, en este orden:
//!
//! 1. Las que siguen iguales y en el mismo orden. Fijan los huecos entre ellas.
//! 2. Las que siguen iguales en otro sitio: se movieron.
//! 3. Las parecidas dentro del mismo hueco: se corrigieron. Vale que una sea el
//!    comienzo de la otra (se está escribiendo) o que compartan medio texto.
//! 4. Una casilla vacía en el hueco: se borró el texto para reescribirlo.
//! 5. Las casi iguales, o ampliadas, en cualquier sitio y con texto suficiente
//!    para no confundirlas: se movieron y se corrigieron a la vez.
//! 6. Si en un hueco sobran tantas de antes como de ahora, se reescribieron.
//!
//! Lo que no encaja es una línea nueva o una borrada.

use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
};

use crate::texto::{plegar, plegar_letra};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Casilla {
    /// Número de línea, desde 0.
    pub linea: usize,
    /// Byte de la línea donde está el espacio o la x.
    pub marca: usize,
    /// Byte de la línea donde empieza su texto.
    pub inicio: usize,
    pub hecha: bool,
    /// Sin los signos de formato. Vacío si aún no tiene texto.
    pub titulo: String,
    /// El último subtítulo que hay encima, sin signos.
    pub subtitulo: String,
    /// Dos espacios o una tabulación por nivel, como en el editor.
    pub nivel: usize,
    /// La casilla de la que cuelga: la más cercana de arriba con menos sangría.
    /// Ya no cuelga de ella si en medio hay algo escrito sin esa sangría.
    pub dentro_de: Option<usize>,
}

/// Todas las casillas del texto, en orden. Las de un bloque de código son
/// ejemplos y no cuentan.
pub fn casillas(texto: &str) -> Vec<Casilla> {
    let lineas: Vec<&str> = texto.split('\n').collect();
    let codigo = lineas_de_codigo(&lineas);
    let mut subtitulo = String::new();
    let mut encontradas: Vec<Casilla> = Vec::new();
    // Las casillas de las que puede colgar la línea siguiente, con su nivel.
    let mut abiertas: Vec<(usize, usize)> = Vec::new();
    for (numero, linea) in lineas.iter().enumerate() {
        if codigo[numero] || linea.trim().is_empty() {
            continue;
        }
        let suyo = nivel(linea);
        abiertas.retain(|(_, nivel)| *nivel < suyo);
        if es_titulo(linea) {
            subtitulo = pelar(linea);
        } else if let Some((marca, hecha)) = leer_linea(linea) {
            encontradas.push(Casilla {
                linea: numero,
                marca,
                inicio: marca + 3,
                hecha,
                titulo: titulo_limpio(&linea[marca + 3..]),
                subtitulo: subtitulo.clone(),
                nivel: suyo,
                dentro_de: abiertas.last().map(|(cual, _)| *cual),
            });
            abiertas.push((encontradas.len() - 1, suyo));
        }
    }
    encontradas
}

/// La sangría de una línea, en niveles.
pub(crate) fn nivel(linea: &str) -> usize {
    let blancos = linea.chars().take_while(|c| c.is_whitespace());
    blancos
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum::<usize>()
        / 2
}

/// La línea que sigue a todo lo que cuelga de `linea`, con más sangría que ella.
pub(crate) fn fin_de_lo_que_cuelga<T: AsRef<str>>(lineas: &[T], linea: usize) -> usize {
    let suyo = nivel(lineas[linea].as_ref());
    let mut fin = linea + 1;
    for (numero, otra) in lineas.iter().enumerate().skip(linea + 1) {
        let otra = otra.as_ref();
        if otra.trim().is_empty() {
            continue;
        }
        if nivel(otra) <= suyo {
            break;
        }
        fin = numero + 1;
    }
    fin
}

/// `- [ ] texto`, con `-`, `*` o `+` y sangría. Devuelve el byte de la marca y si
/// está hecha.
fn leer_linea(linea: &str) -> Option<(usize, bool)> {
    let resto = linea.trim_start();
    let dentro = resto.strip_prefix(['-', '*', '+'])?.strip_prefix(" [")?;
    let hecha = match dentro.chars().next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    dentro[1..]
        .starts_with("] ")
        .then_some((linea.len() - dentro.len(), hecha))
}

/// De `#` a `######` y un espacio.
fn es_titulo(linea: &str) -> bool {
    let signos = linea.bytes().take_while(|b| *b == b'#').count();
    (1..=6).contains(&signos) && linea[signos..].starts_with(' ')
}

/// El texto de una casilla como título: sin signos de formato. Aplicarlo dos
/// veces da lo mismo, así que un título escrito en su línea se lee igual.
pub(crate) fn titulo_limpio(texto: &str) -> String {
    let texto = texto.trim();
    let mut limpio = texto.to_owned();
    loop {
        let pelado = pelar(&limpio);
        if pelado.is_empty() {
            // Solo tenía signos: son su texto.
            return texto.to_owned();
        }
        if pelado == limpio {
            return limpio;
        }
        limpio = pelado;
    }
}

/// Quita `#`, `**`, `==`, `~~`, `` ` `` y deja solo el texto de los enlaces.
pub fn pelar(texto: &str) -> String {
    let sin_titulo = texto.trim_start_matches('#');
    let texto = if sin_titulo.len() < texto.len() && sin_titulo.starts_with(' ') {
        sin_titulo
    } else {
        texto
    };
    sin_enlaces(texto)
        .replace("**", "")
        .replace("==", "")
        .replace("~~", "")
        .replace('`', "")
        .trim()
        .to_owned()
}

/// `[texto](dirección)` queda como `texto`.
fn sin_enlaces(texto: &str) -> String {
    let mut salida = String::new();
    let mut resto = texto;
    while let Some(abre) = resto.find('[') {
        salida.push_str(&resto[..abre]);
        let dentro = &resto[abre + 1..];
        let enlace = dentro
            .find(']')
            .filter(|cierra| *cierra > 0)
            .and_then(|cierra| {
                let direccion = dentro[cierra + 1..].strip_prefix('(')?;
                let fin = direccion.find(')').filter(|fin| *fin > 0)?;
                Some((&dentro[..cierra], &direccion[fin + 1..]))
            });
        match enlace {
            Some((nombre, despues)) => {
                salida.push_str(nombre);
                resto = despues;
            }
            None => {
                salida.push('[');
                resto = dentro;
            }
        }
    }
    salida.push_str(resto);
    salida
}

/// Qué líneas están dentro de un bloque de código. Una cerca sin cerrar no
/// cuenta: al empezar a escribirla no debe tragarse el resto de la nota.
fn lineas_de_codigo(lineas: &[&str]) -> Vec<bool> {
    let mut codigo = vec![false; lineas.len()];
    let mut i = 0;
    while i < lineas.len() {
        if let Some((signo, largo)) = cerca(lineas[i]) {
            let cierre = (i + 1..lineas.len()).find(|&j| {
                cerca(lineas[j]).is_some_and(|(otro, cuantos)| otro == signo && cuantos >= largo)
                    && lineas[j].trim().chars().all(|c| c == signo)
            });
            if let Some(cierre) = cierre {
                codigo[i..=cierre].fill(true);
                i = cierre;
            }
        }
        i += 1;
    }
    codigo
}

fn cerca(linea: &str) -> Option<(char, usize)> {
    let linea = linea.trim_start();
    let signo = linea.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let largo = linea.chars().take_while(|c| *c == signo).count();
    // "```hola```" en una sola línea es código corto, no una cerca.
    (largo >= 3 && !linea[largo..].contains('`')).then_some((signo, largo))
}

/// Para cada casilla de `ahora`, cuál de `antes` es. Ninguna se repite.
pub fn emparejar(antes: &[Casilla], ahora: &[Casilla]) -> Vec<Option<usize>> {
    let mut parejas = vec![None; ahora.len()];
    let mut usadas = vec![false; antes.len()];
    let anclas = iguales_en_orden(antes, ahora);
    for &(i, j) in &anclas {
        unir(i, j, &mut usadas, &mut parejas);
    }

    // Movidas: primero las que conservan más.
    let mut por_titulo: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, vieja) in antes.iter().enumerate() {
        por_titulo.entry(&vieja.titulo).or_default().push(i);
    }
    for minimo in [IDENTICA, MISMA_MARCA, MISMO_TITULO] {
        for (j, nueva) in ahora.iter().enumerate() {
            for &i in por_titulo.get(nueva.titulo.as_str()).into_iter().flatten() {
                if igualdad(&antes[i], nueva) >= minimo {
                    unir(i, j, &mut usadas, &mut parejas);
                }
            }
        }
    }

    let hueco_antes = |i: usize| anclas.partition_point(|&(a, _)| a < i);
    let hueco_ahora = |j: usize| anclas.partition_point(|&(_, b)| b < j);
    let libres_ahora: Vec<usize> = (0..ahora.len()).filter(|&j| parejas[j].is_none()).collect();
    let libres_antes: Vec<(usize, String, Vec<Par>)> = (0..antes.len())
        .filter(|&i| !usadas[i])
        .map(|i| {
            let titulo = plegar(&antes[i].titulo);
            let pares = pares(&titulo);
            (i, titulo, pares)
        })
        .collect();

    let mut corregidas = Vec::new();
    let mut lejanas = Vec::new();
    for &j in &libres_ahora {
        let titulo = plegar(&ahora[j].titulo);
        if titulo.is_empty() {
            continue;
        }
        let suyos = pares(&titulo);
        for (i, viejo, pares) in &libres_antes {
            let parecido = parecido(pares, &suyos);
            let comienzo = viejo.starts_with(&titulo) || titulo.starts_with(viejo.as_str());
            let corto = viejo.chars().count().min(titulo.chars().count());
            if hueco_antes(*i) == hueco_ahora(j) {
                if comienzo || parecido >= 50 {
                    let puntos = if comienzo { parecido.max(90) } else { parecido };
                    corregidas.push((Reverse(puntos), i.abs_diff(j), *i, j));
                }
            } else if corto >= 8 && (comienzo || parecido >= 80) {
                lejanas.push((Reverse(parecido), i.abs_diff(j), *i, j));
            }
        }
    }
    corregidas.sort_unstable();
    for (_, _, i, j) in corregidas {
        unir(i, j, &mut usadas, &mut parejas);
    }
    for &j in &libres_ahora {
        if ahora[j].titulo.is_empty() {
            for (i, ..) in &libres_antes {
                if hueco_antes(*i) == hueco_ahora(j) {
                    unir(*i, j, &mut usadas, &mut parejas);
                }
            }
        }
    }
    lejanas.sort_unstable();
    for (_, _, i, j) in lejanas {
        unir(i, j, &mut usadas, &mut parejas);
    }
    reescritas(&anclas, &mut usadas, &mut parejas);
    parejas
}

/// En cada hueco donde sobran tantas de antes como de ahora, las une en orden.
fn reescritas(anclas: &[(usize, usize)], usadas: &mut [bool], parejas: &mut [Option<usize>]) {
    let mut huecos: BTreeMap<usize, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for i in (0..usadas.len()).filter(|i| !usadas[*i]) {
        let hueco = anclas.partition_point(|&(a, _)| a < i);
        huecos.entry(hueco).or_default().0.push(i);
    }
    for j in (0..parejas.len()).filter(|j| parejas[*j].is_none()) {
        let hueco = anclas.partition_point(|&(_, b)| b < j);
        huecos.entry(hueco).or_default().1.push(j);
    }
    for (viejas, nuevas) in huecos.into_values() {
        if viejas.len() == nuevas.len() {
            for (i, j) in viejas.into_iter().zip(nuevas) {
                unir(i, j, usadas, parejas);
            }
        }
    }
}

/// Une dos casillas si las dos siguen libres.
fn unir(i: usize, j: usize, usadas: &mut [bool], parejas: &mut [Option<usize>]) {
    if !usadas[i] && parejas[j].is_none() {
        usadas[i] = true;
        parejas[j] = Some(i);
    }
}

const IDENTICA: u32 = 4;
const MISMA_MARCA: u32 = 3;
const MISMO_TITULO: u32 = 2;

fn igualdad(vieja: &Casilla, nueva: &Casilla) -> u32 {
    if vieja.titulo != nueva.titulo {
        0
    } else if vieja.hecha != nueva.hecha {
        MISMO_TITULO
    } else if vieja.subtitulo != nueva.subtitulo {
        MISMA_MARCA
    } else {
        IDENTICA
    }
}

/// La mejor alineación de casillas con el mismo título, sin cruces. Entre
/// títulos repetidos prefiere la que conserva la marca y el subtítulo.
fn iguales_en_orden(antes: &[Casilla], ahora: &[Casilla]) -> Vec<(usize, usize)> {
    let identicas = |i: usize, j: usize| igualdad(&antes[i], &ahora[j]) == IDENTICA;
    let corto = antes.len().min(ahora.len());
    let inicio = (0..corto).take_while(|&k| identicas(k, k)).count();
    let fin = (0..corto - inicio)
        .take_while(|&k| identicas(antes.len() - 1 - k, ahora.len() - 1 - k))
        .count();
    let viejas = &antes[inicio..antes.len() - fin];
    let nuevas = &ahora[inicio..ahora.len() - fin];

    let mut pares: Vec<(usize, usize)> = (0..inicio).map(|k| (k, k)).collect();
    let (n, m) = (viejas.len(), nuevas.len());
    // Con miles de cambios a la vez basta con las reglas siguientes.
    if n * m <= 4_000_000 {
        let ancho = m + 1;
        let mut tabla = vec![0u32; (n + 1) * ancho];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                let puntos = igualdad(&viejas[i], &nuevas[j]);
                let unidas = tabla[(i + 1) * ancho + j + 1] + puntos;
                let sueltas = tabla[(i + 1) * ancho + j].max(tabla[i * ancho + j + 1]);
                tabla[i * ancho + j] = if puntos > 0 {
                    unidas.max(sueltas)
                } else {
                    sueltas
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            let aqui = tabla[i * ancho + j];
            let puntos = igualdad(&viejas[i], &nuevas[j]);
            if puntos > 0 && aqui == tabla[(i + 1) * ancho + j + 1] + puntos {
                pares.push((inicio + i, inicio + j));
                i += 1;
                j += 1;
            } else if aqui == tabla[(i + 1) * ancho + j] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    pares.extend(
        (0..fin)
            .rev()
            .map(|k| (antes.len() - 1 - k, ahora.len() - 1 - k)),
    );
    pares
}

type Par = (char, char);

/// Los pares de letras seguidas de un texto ya plegado, ordenados.
fn pares(texto: &str) -> Vec<Par> {
    let mut pares: Vec<Par> = texto.chars().zip(texto.chars().skip(1)).collect();
    pares.sort_unstable();
    pares
}

/// De 0 a 100: cuántos pares de letras comparten dos textos.
fn parecido(uno: &[Par], otro: &[Par]) -> usize {
    if uno.is_empty() || otro.is_empty() {
        return 0;
    }
    let (mut i, mut j, mut comunes) = (0, 0, 0);
    while i < uno.len() && j < otro.len() {
        match uno[i].cmp(&otro[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                comunes += 1;
                i += 1;
                j += 1;
            }
        }
    }
    200 * comunes / (uno.len() + otro.len())
}

/// Un trozo del texto sin signos de formato: alrededor de `busca`, que llega ya
/// plegado, o del comienzo si está en el título. `None` si no está en ninguno.
pub(crate) fn fragmento(texto: &str, busca: &str, en_titulo: bool) -> Option<String> {
    let llano = sin_signos(texto);
    let (desde, hasta) = if en_titulo {
        (0, 70)
    } else {
        let i = letra_en(&llano, plegar(&llano).find(busca)?);
        (i.saturating_sub(24), i + 48)
    };
    let mut resto = llano.chars().skip(desde);
    let corta: String = resto.by_ref().take(hasta - desde).collect();
    let antes = if desde > 0 { "…" } else { "" };
    let despues = if resto.next().is_some() { "…" } else { "" };
    Some(format!("{antes}{corta}{despues}"))
}

/// Qué letra de `llano` da ese byte de su texto plegado.
fn letra_en(llano: &str, byte: usize) -> usize {
    let mut plegado = String::with_capacity(llano.len());
    llano
        .chars()
        .take_while(|letra| {
            plegar_letra(*letra, &mut plegado);
            plegado.len() <= byte
        })
        .count()
}

/// Todo en una línea, sin los signos de Markdown.
fn sin_signos(texto: &str) -> String {
    let mut llano = String::with_capacity(texto.len());
    for linea in texto.lines().map(linea_llana) {
        for palabra in linea.split_whitespace() {
            if !llano.is_empty() {
                llano.push(' ');
            }
            llano.push_str(palabra);
        }
    }
    llano
}

fn linea_llana(linea: &str) -> Cow<'_, str> {
    let linea = linea.trim_start();
    let separa_tabla = linea.len() > 1
        && linea.starts_with('|')
        && linea.ends_with('|')
        && linea.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '));
    if separa_tabla {
        return Cow::Borrowed("");
    }
    if let Some(lenguaje) = linea.strip_prefix("```") {
        return lenguaje
            .trim_start_matches(|c: char| c.is_alphanumeric() || c == '_')
            .into();
    }
    let linea = sin_vineta(linea);
    if !linea.contains(['=', '~', '`', '*', '|']) {
        return linea.into();
    }
    linea
        .replace("==", "")
        .replace("~~", "")
        .replace(['`', '*', '|'], "")
        .into()
}

/// Quita el comienzo de un título, una lista, una casilla o una cita.
fn sin_vineta(linea: &str) -> &str {
    if es_titulo(linea) {
        return linea.trim_start_matches('#');
    }
    if let Some((marca, _)) = leer_linea(linea) {
        return &linea[marca + 3..];
    }
    let numero = linea.trim_start_matches(|c: char| c.is_ascii_digit());
    if numero.len() < linea.len()
        && let Some(resto) = numero
            .strip_prefix(". ")
            .or_else(|| numero.strip_prefix(") "))
    {
        return resto;
    }
    ["- ", "* ", "+ ", ">"]
        .iter()
        .find_map(|signo| linea.strip_prefix(signo))
        .unwrap_or(linea)
}
