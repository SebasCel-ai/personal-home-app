//! Las líneas `[ ]` de una nota. Funciones puras.
//!
//! # Cómo se reconoce la misma línea
//!
//! La nota es texto libre, sin marcas ocultas: por eso se guarda cómo eran las
//! casillas la última vez y se comparan con las de ahora, en este orden:
//!
//! 1. Las que siguen iguales y en el mismo orden. Fijan los huecos entre ellas.
//! 2. Las que siguen iguales en otro sitio: se movieron.
//! 3. Las parecidas dentro del mismo hueco: se corrigieron. Vale que una sea el
//!    comienzo de la otra (se está escribiendo) o que compartan medio texto.
//! 4. Una casilla vacía en el hueco: se borró el texto para reescribirlo, así
//!    que la línea espera con su tarea.
//! 5. Las casi iguales, o ampliadas, en cualquier sitio y con texto suficiente
//!    para no confundirlas: se movieron y se corrigieron a la vez.
//!
//! Lo que no encaja es una línea nueva o una borrada. Reescribir una línea del
//! todo cuenta como borrarla y crear otra.

use std::{cmp::Reverse, collections::HashMap, ops::Range};

use super::{
    fechas,
    texto::{lineas_de_codigo, plegar},
};

#[derive(Debug, Clone, PartialEq)]
pub struct Casilla {
    /// Número de línea en la nota, desde 0.
    pub linea: usize,
    /// Byte del texto donde está el espacio o la x.
    pub marca: usize,
    pub hecha: bool,
    /// Sin la fecha. Vacío si la casilla aún no tiene texto.
    pub titulo: String,
    /// La fecha como la da [`fechas::separar`].
    pub fecha: Option<String>,
    /// Dentro de un bloque de código es un ejemplo y no crea tareas.
    pub en_codigo: bool,
}

/// Lo que se sabía de una casilla la última vez.
#[derive(Debug, Clone, PartialEq)]
pub struct Conocida {
    pub titulo: String,
    pub fecha: Option<String>,
    pub hecha: bool,
}

/// Todas las casillas del texto, en orden.
pub fn casillas(cuerpo: &str) -> Vec<Casilla> {
    let lineas: Vec<&str> = cuerpo.split('\n').collect();
    let codigo = lineas_de_codigo(&lineas);
    let mut encontradas = Vec::new();
    let mut inicio = 0;
    for (linea, texto) in lineas.iter().enumerate() {
        if let Some((marca, hecha, resto)) = leer_linea(texto) {
            let (titulo, fecha) = fechas::separar(resto);
            encontradas.push(Casilla {
                linea,
                marca: inicio + marca,
                hecha,
                titulo: titulo.to_owned(),
                fecha,
                en_codigo: codigo[linea],
            });
        }
        inicio += texto.len() + 1;
    }
    encontradas
}

/// `[ ] texto` o `- [ ] texto`, con sangría. Devuelve el byte de la marca, si
/// está hecha y lo que sigue.
pub(super) fn leer_linea(linea: &str) -> Option<(usize, bool, &str)> {
    let mut resto = linea.trim_start();
    if let Some(sin_punto) = sin_vineta(resto) {
        resto = sin_punto.trim_start();
    }
    let dentro = resto.strip_prefix('[')?;
    let hecha = match dentro.chars().next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    let despues = dentro[1..].strip_prefix(']')?;
    if !despues.is_empty() && !despues.starts_with(char::is_whitespace) {
        return None;
    }
    Some((linea.len() - dentro.len(), hecha, despues.trim()))
}

/// Quita `- `, `* `, `+ ` o `1. ` del comienzo.
pub(super) fn sin_vineta(texto: &str) -> Option<&str> {
    let cifras = texto.bytes().take_while(u8::is_ascii_digit).count();
    let resto = if cifras > 0 && cifras < 10 {
        texto[cifras..].strip_prefix(['.', ')'])?
    } else {
        texto.strip_prefix(['-', '*', '+'])?
    };
    resto.starts_with([' ', '\t']).then_some(resto)
}

/// Escribe la marca de una casilla sin tocar nada más.
pub fn marcar(cuerpo: &mut String, casilla: &Casilla, hecha: bool) {
    let signo = if hecha { "x" } else { " " };
    cuerpo.replace_range(casilla.marca..casilla.marca + 1, signo);
}

/// Dónde está el título de una casilla y qué poner ahí para cambiarlo, sin tocar
/// la marca ni la fecha. `None` si la línea se leería con otro título o fecha.
pub fn con_titulo(cuerpo: &str, casilla: &Casilla, titulo: &str) -> Option<(Range<usize>, String)> {
    let resto = cuerpo.get(casilla.marca + 2..)?;
    let resto = resto.split('\n').next()?;
    let desde = casilla.marca + 2 + (resto.len() - resto.trim_start().len());
    let rango = desde..desde + casilla.titulo.len();
    if cuerpo.get(rango.clone())? != casilla.titulo {
        return None;
    }
    let final_de_linea = &resto[rango.end - (casilla.marca + 2)..];
    let linea = format!("{titulo}{final_de_linea}");
    let (leido, fecha) = fechas::separar(&linea);
    (!titulo.contains('\n') && leido == titulo && fecha == casilla.fecha)
        .then(|| (rango, titulo.to_owned()))
}

/// Para cada casilla de `ahora`, cuál de `antes` es. Ninguna se repite.
pub fn emparejar(antes: &[Conocida], ahora: &[Casilla]) -> Vec<Option<usize>> {
    let mut parejas = vec![None; ahora.len()];
    let mut usadas = vec![false; antes.len()];
    let anclas = iguales_en_orden(antes, ahora);
    for &(i, j) in &anclas {
        unir(i, j, &mut usadas, &mut parejas);
    }

    // Movidas: primero las idénticas del todo, luego las que cambiaron de marca
    // o de fecha.
    let mut por_titulo: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, vieja) in antes.iter().enumerate() {
        por_titulo.entry(&vieja.titulo).or_default().push(i);
    }
    for minimo in [IDENTICA, MISMA_LINEA, MISMO_TITULO] {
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
    parejas
}

/// Une dos casillas si las dos siguen libres.
fn unir(i: usize, j: usize, usadas: &mut [bool], parejas: &mut [Option<usize>]) {
    if !usadas[i] && parejas[j].is_none() {
        usadas[i] = true;
        parejas[j] = Some(i);
    }
}

const IDENTICA: u32 = 4;
const MISMA_LINEA: u32 = 3;
const MISMO_TITULO: u32 = 2;

fn igualdad(vieja: &Conocida, nueva: &Casilla) -> u32 {
    if vieja.titulo != nueva.titulo {
        0
    } else if vieja.fecha != nueva.fecha {
        MISMO_TITULO
    } else if vieja.hecha != nueva.hecha {
        MISMA_LINEA
    } else {
        IDENTICA
    }
}

/// La mejor alineación de casillas con el mismo título, sin cruces. Entre
/// títulos repetidos prefiere la que conserva la marca y la fecha.
fn iguales_en_orden(antes: &[Conocida], ahora: &[Casilla]) -> Vec<(usize, usize)> {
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
