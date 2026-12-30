//! En una tarea, cada casilla del texto es una subtarea.
//!
//! Hay dos caminos y ninguno llama al otro:
//!
//! - [`leer_casillas`]: cambió el texto, y las subtareas lo siguen.
//! - [`reflejar`]: cambió una subtarea, y el texto la sigue.
//!
//! El texto nunca pierde una línea por su cuenta: solo [`quitar_linea`], cuando
//! alguien borra o saca esa subtarea. Y una línea que se borra escribiendo no
//! borra su subtarea del todo: queda *suelta*, y vuelve con su fecha y su texto
//! si la línea vuelve.

use rusqlite::Connection;

use super::{
    Elemento, Estado,
    casillas::{Casilla, casillas, emparejar},
    datos::{cambiar, hijas, insertar, uno, varios},
};
use crate::{Id, Momento, Resultado, deshacer::Libreta};

/// Una subtarea que se quedó sin su línea.
struct Suelta {
    id: Id,
    titulo: String,
    /// La casilla sigue ahí, sin texto.
    casilla: Option<usize>,
}

fn sueltas(conexion: &Connection, madre: Id) -> Resultado<Vec<Suelta>> {
    let sueltas = conexion
        .prepare_cached(
            "SELECT id, titulo, casilla FROM elementos
             WHERE padre = ?1 AND borrado = 1 AND soltada = 1 ORDER BY actualizado_en DESC, id",
        )?
        .query_map([madre], |fila| {
            Ok(Suelta {
                id: fila.get(0)?,
                titulo: fila.get(1)?,
                casilla: fila.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(sueltas)
}

/// Una subtarea tal como estaba en el texto.
fn como_casilla(titulo: &str, subtitulo: &str, hecha: bool) -> Casilla {
    Casilla {
        linea: 0,
        marca: 0,
        inicio: 0,
        hecha,
        titulo: titulo.into(),
        subtitulo: subtitulo.into(),
    }
}

fn soltar(
    l: &mut Libreta,
    id: Id,
    estado: Option<Estado>,
    casilla: Option<usize>,
) -> Resultado<()> {
    // Al volver no debe pasarse del límite de lo que está en proceso.
    let estado = match estado {
        Some(Estado::Hecha) => Estado::Hecha,
        _ => Estado::Pendiente,
    };
    l.escribir(
        "elementos",
        id,
        &[
            ("borrado", &true),
            ("soltada", &true),
            ("estado", &estado),
            ("casilla", &casilla),
        ],
    )
}

/// Pone las subtareas de una tarea como dice su texto. En una nota o una
/// subtarea las casillas son solo casillas.
pub(super) fn leer_casillas(l: &mut Libreta, id: Id) -> Resultado<()> {
    let madre = uno(l.conexion, id)?;
    if madre.es_nota || madre.padre.is_some() {
        return Ok(());
    }
    let ahora = casillas(&madre.texto);
    let vivas = hijas(l.conexion, id)?;
    if ahora.is_empty() && vivas.is_empty() {
        return Ok(());
    }
    let mut sueltas = sueltas(l.conexion, id)?;

    // Cómo estaba el texto: las vivas y las que tienen su línea vacía.
    let mut antes: Vec<(usize, Casilla, Id, Option<&Elemento>)> = vivas
        .iter()
        .map(|e| {
            let casilla = como_casilla(&e.titulo, &e.subtitulo, e.estado == Estado::Hecha);
            (e.casilla.unwrap_or(usize::MAX), casilla, e.id, Some(e))
        })
        .collect();
    antes.extend(
        sueltas
            .iter()
            .filter_map(|s| Some((s.casilla?, como_casilla("", "", false), s.id, None))),
    );
    antes.sort_by_key(|(sitio, ..)| *sitio);
    let de_antes: Vec<Casilla> = antes
        .iter()
        .map(|(_, casilla, ..)| casilla.clone())
        .collect();

    let mut quedan = vec![false; antes.len()];
    for (sitio, (casilla, pareja)) in ahora.iter().zip(emparejar(&de_antes, &ahora)).enumerate() {
        if let Some(i) = pareja {
            quedan[i] = true;
        }
        let vieja = pareja.map(|i| (antes[i].2, antes[i].3));
        if casilla.titulo.is_empty() {
            if let Some((id, viva)) = vieja {
                soltar(l, id, viva.map(|e| e.estado), Some(sitio))?;
            }
            continue;
        }
        let vieja = vieja.or_else(|| {
            let i = sueltas
                .iter()
                .position(|s| s.casilla.is_none() && s.titulo == casilla.titulo)?;
            Some((sueltas.remove(i).id, None))
        });
        poner(l, &madre, sitio, casilla, vieja)?;
    }
    for (_, _, id, viva) in antes
        .iter()
        .zip(quedan)
        .filter_map(|(vieja, queda)| (!queda).then_some(vieja))
    {
        soltar(l, *id, viva.map(|e| e.estado), None)?;
    }
    Ok(())
}

/// Deja una subtarea como su casilla. La crea si no había.
fn poner(
    l: &mut Libreta,
    madre: &Elemento,
    sitio: usize,
    casilla: &Casilla,
    vieja: Option<(Id, Option<&Elemento>)>,
) -> Resultado<()> {
    let viva = vieja.and_then(|(_, viva)| viva);
    let estado = match (casilla.hecha, viva.map(|e| e.estado)) {
        (true, _) => Estado::Hecha,
        (false, Some(Estado::Proceso)) => Estado::Proceso,
        (false, _) => Estado::Pendiente,
    };
    let hecha_dia = casilla
        .hecha
        .then(|| viva.and_then(|e| e.hecha_dia).unwrap_or(l.ahora.dia));
    let tomada_en = viva
        .filter(|_| estado == Estado::Proceso)
        .and_then(|e| e.tomada_en);
    if viva.is_some_and(|e| {
        e.titulo == casilla.titulo
            && e.subtitulo == casilla.subtitulo
            && e.casilla == Some(sitio)
            && e.estado == estado
    }) {
        return Ok(());
    }
    let valores: [(&str, &dyn rusqlite::ToSql); 6] = [
        ("titulo", &casilla.titulo),
        ("subtitulo", &casilla.subtitulo),
        ("casilla", &sitio),
        ("estado", &estado),
        ("hecha_dia", &hecha_dia),
        ("tomada_en", &tomada_en),
    ];
    let Some((id, _)) = vieja else {
        let mut todos = valores.to_vec();
        todos.extend([
            ("padre", &madre.id as &dyn rusqlite::ToSql),
            ("proyecto", &madre.proyecto),
        ]);
        insertar(l, &casilla.titulo, &todos[1..])?;
        return Ok(());
    };
    let mut todos = valores.to_vec();
    todos.extend([
        ("borrado", &false as &dyn rusqlite::ToSql),
        ("soltada", &false),
    ]);
    l.escribir("elementos", id, &todos)
}

/// Escribe en el texto de la tarea lo que cambió en sus subtareas: marcas,
/// títulos y las que aún no tienen línea.
pub(super) fn reflejar(l: &mut Libreta, id: Id) -> Resultado<()> {
    let madre = uno(l.conexion, id)?;
    let suyas = hijas(l.conexion, id)?;
    if madre.es_nota || suyas.is_empty() {
        return Ok(());
    }
    let cajas = casillas(&madre.texto);
    let mut lineas: Vec<String> = madre.texto.split('\n').map(str::to_owned).collect();
    let mut ultima = None;
    let mut nuevas = Vec::new();
    for hija in &suyas {
        let Some(caja) = hija.casilla.and_then(|sitio| cajas.get(sitio)) else {
            nuevas.push(linea(hija));
            continue;
        };
        let linea = &mut lineas[caja.linea];
        if caja.titulo != hija.titulo {
            // Conserva el espacio del final: puede haber un salto de Windows.
            let fin = linea.trim_end().len().max(caja.inicio);
            linea.replace_range(caja.inicio..fin, &hija.titulo);
        }
        let hecha = hija.estado == Estado::Hecha;
        if caja.hecha != hecha {
            linea.replace_range(caja.marca..caja.marca + 1, if hecha { "x" } else { " " });
        }
        ultima = ultima.max(Some(caja.linea));
    }
    if !nuevas.is_empty() {
        let sitio = match ultima {
            Some(linea) => linea + 1,
            None => {
                while lineas.last().is_some_and(|linea| linea.trim().is_empty()) {
                    lineas.pop();
                }
                if !lineas.is_empty() {
                    lineas.push(String::new());
                }
                lineas.len()
            }
        };
        lineas.splice(sitio..sitio, nuevas);
    }
    let texto = lineas.join("\n");
    if texto != madre.texto {
        cambiar(l, id, &[("texto", &texto)])?;
        numerar(l, &cajas, &casillas(&texto), &suyas)?;
    }
    Ok(())
}

fn linea(hija: &Elemento) -> String {
    let marca = if hija.estado == Estado::Hecha {
        'x'
    } else {
        ' '
    };
    format!("- [{marca}] {}", hija.titulo)
}

/// Dice a cada subtarea qué casilla es ahora. Las que no tenían se agregaron
/// juntas, después de la última con subtarea.
fn numerar(
    l: &mut Libreta,
    antes: &[Casilla],
    ahora: &[Casilla],
    suyas: &[Elemento],
) -> Resultado<()> {
    let tenia = |e: &&Elemento| e.casilla.is_some_and(|sitio| sitio < antes.len());
    let ultima = suyas.iter().filter(tenia).filter_map(|e| e.casilla).max();
    let primera_nueva = ultima.map_or(antes.len(), |sitio| sitio + 1);
    let corridas = ahora.len() - antes.len();
    let mut siguiente = primera_nueva;
    for hija in suyas {
        let sitio = if tenia(&hija) {
            hija.casilla.unwrap_or_default()
        } else {
            siguiente += 1;
            siguiente - 1
        };
        ubicar(l, hija, sitio, &ahora[sitio].subtitulo)?;
    }
    if corridas > 0 {
        for suelta in sueltas(l.conexion, suyas[0].padre.unwrap_or(suyas[0].id))? {
            if let Some(sitio) = suelta.casilla.filter(|sitio| *sitio >= primera_nueva) {
                l.escribir("elementos", suelta.id, &[("casilla", &(sitio + corridas))])?;
            }
        }
    }
    Ok(())
}

fn ubicar(l: &mut Libreta, hija: &Elemento, sitio: usize, subtitulo: &str) -> Resultado<()> {
    if hija.casilla == Some(sitio) && hija.subtitulo == subtitulo {
        return Ok(());
    }
    cambiar(
        l,
        hija.id,
        &[("casilla", &sitio), ("subtitulo", &subtitulo)],
    )
}

/// Quita del texto la línea de una subtarea que se borra o se saca.
pub(super) fn quitar_linea(l: &mut Libreta, hija: &Elemento) -> Resultado<()> {
    let (Some(id), Some(sitio)) = (hija.padre, hija.casilla) else {
        return Ok(());
    };
    let madre = uno(l.conexion, id)?;
    let cajas = casillas(&madre.texto);
    let Some(caja) = cajas.get(sitio) else {
        return Ok(());
    };
    let mut lineas: Vec<&str> = madre.texto.split('\n').collect();
    lineas.remove(caja.linea);
    cambiar(l, id, &[("texto", &lineas.join("\n"))])?;
    for otra in hijas(l.conexion, id)? {
        if let Some(suyo) = otra.casilla.filter(|suyo| *suyo > sitio) {
            cambiar(l, otra.id, &[("casilla", &(suyo - 1))])?;
        }
    }
    for suelta in sueltas(l.conexion, id)? {
        if let Some(suyo) = suelta.casilla.filter(|suyo| *suyo > sitio) {
            l.escribir("elementos", suelta.id, &[("casilla", &(suyo - 1))])?;
        }
    }
    Ok(())
}

/// Al deshacer un cambio se conserva lo que se escribió después: las subtareas
/// vuelven a seguir al texto.
pub(crate) fn releer(conexion: &Connection, id: Id, ahora: &Momento) -> Resultado<()> {
    if super::datos::existe(conexion, id)? {
        leer_casillas(&mut Libreta::nueva(conexion, ahora), id)?;
    }
    Ok(())
}

/// Crea las subtareas que falten en las tareas que llegan de una migración.
pub(crate) fn reparar(conexion: &Connection) -> Resultado<()> {
    let ahora = Momento::ahora();
    let mut l = Libreta::nueva(conexion, &ahora);
    let con_casillas = "es_nota = 0 AND padre IS NULL AND instr(texto, '] ') > 0";
    for tarea in varios(conexion, con_casillas, [])? {
        leer_casillas(&mut l, tarea.id)?;
    }
    Ok(())
}
