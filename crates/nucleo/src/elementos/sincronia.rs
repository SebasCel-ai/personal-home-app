//! En una tarea, cada casilla del texto es una subtarea.
//!
//! La *hoja* de una subtarea es la tarea en cuyo texto está su casilla. Una
//! casilla con sangría debajo de otra es subtarea de esa otra, y las dos tienen
//! la misma hoja. En el último nivel ya no caben subtareas: ahí las casillas son
//! solo casillas, y las que cuelgan demasiado adentro quedan como hermanas.
//!
//! Hay dos caminos y ninguno llama al otro:
//!
//! - [`leer_casillas`]: cambió el texto, y las subtareas lo siguen.
//! - [`reflejar`]: cambió una subtarea, y el texto la sigue.
//!
//! El texto nunca pierde una línea por su cuenta: solo [`quitar_lineas`], cuando
//! alguien borra esa subtarea, y [`arrancar`], cuando se la llevan a otra parte.
//! Una línea que se borra escribiendo no borra su subtarea del todo: queda
//! *suelta*, y vuelve con su fecha y su texto si la línea vuelve.
//!
//! Una subtarea *unida* no tiene línea: solo se sabe de qué tarea es parte. Así
//! nace al unir dos tareas, y así queda la que pierde su línea si tiene nota
//! propia o subtareas que siguen: borrar una línea nunca se las lleva.

use std::collections::HashMap;

use rusqlite::{Connection, ToSql};

use super::{
    Elemento, Estado, NIVELES,
    casillas::{Casilla, casillas, emparejar, fin_de_lo_que_cuelga},
    datos::{cambiar, de_la_hoja, descendientes, hijas, insertar, madres, uno, varios},
};
use crate::{Id, Momento, Resultado, deshacer::Libreta};

/// Una subtarea que se quedó sin su línea, unida o no.
struct Suelta {
    id: Id,
    titulo: String,
    /// La casilla sigue ahí, sin texto.
    casilla: Option<usize>,
}

fn sueltas(conexion: &Connection, hoja: Id) -> Resultado<Vec<Suelta>> {
    let sueltas = conexion
        .prepare_cached(
            "SELECT id, titulo, casilla FROM elementos
             WHERE hoja = ?1 AND ((borrado = 1 AND soltada = 1) OR (borrado = 0 AND unida = 1))
             ORDER BY actualizado_en DESC, id",
        )?
        .query_map([hoja], |fila| {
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
        hecha,
        titulo: titulo.into(),
        subtitulo: subtitulo.into(),
        ..Casilla::default()
    }
}

/// Las subtareas que tiene en su propio texto se sueltan con ella.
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
    )?;
    for suya in de_la_hoja(l.conexion, id)? {
        soltar(l, suya.id, Some(suya.estado), None)?;
    }
    Ok(())
}

/// Tiene algo que no está en esa hoja y se perdería con su línea: una nota
/// propia, o subtareas que siguen sin contar las que también la perdieron.
fn se_queda(conexion: &Connection, tarea: &Elemento, perdidas: &[Id]) -> Resultado<bool> {
    if tarea.tiene_nota() {
        return Ok(true);
    }
    for hija in hijas(conexion, tarea.id)? {
        if !perdidas.contains(&hija.id) || se_queda(conexion, &hija, perdidas)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// La casilla de la que cuelga, sin contar las que no tienen texto.
fn cuelga_de(cajas: &[Casilla], sitio: usize) -> Option<usize> {
    let mut arriba = cajas[sitio].dentro_de;
    while let Some(cual) = arriba.filter(|cual| cajas[*cual].titulo.is_empty()) {
        arriba = cajas[cual].dentro_de;
    }
    arriba
}

/// La subtarea que es una casilla del texto.
#[derive(Clone, Copy)]
struct Puesta {
    id: Id,
    /// Cuántos niveles está por debajo de la hoja.
    nivel: usize,
    /// La casilla de la tarea que la contiene, si no es la hoja.
    de: Option<usize>,
}

/// Pone las subtareas de una tarea como dice su texto. En una nota, o en el
/// último nivel, las casillas son solo casillas.
pub(super) fn leer_casillas(l: &mut Libreta, id: Id) -> Resultado<()> {
    let hoja = uno(l.conexion, id)?;
    // Cuántos niveles caben debajo de ella.
    let caben = (NIVELES - 1).saturating_sub(madres(l.conexion, &hoja)?.len());
    if hoja.es_nota || caben == 0 {
        return Ok(());
    }
    let ahora = casillas(&hoja.texto);
    let vivas = de_la_hoja(l.conexion, id)?;
    if ahora.is_empty() && vivas.is_empty() {
        return Ok(());
    }
    let mut sueltas = sueltas(l.conexion, id)?;
    let unidas = varios(l.conexion, "hoja = ?1 AND unida = 1", [id])?;
    let unida = |id: Id| unidas.iter().find(|e| e.id == id);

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
            .filter_map(|s| Some((s.casilla?, como_casilla("", "", false), s.id, unida(s.id)))),
    );
    antes.sort_by_key(|(sitio, ..)| *sitio);
    let de_antes: Vec<Casilla> = antes
        .iter()
        .map(|(_, casilla, ..)| casilla.clone())
        .collect();
    let mut de_ahora = ahora.clone();
    for (sitio, casilla) in de_ahora.iter_mut().enumerate() {
        if caben > 1 && cuelga_de(&ahora, sitio).is_some() {
            casilla.subtitulo.clear();
        }
    }

    let mut quedan = vec![false; antes.len()];
    let mut vacias: HashMap<usize, usize> = HashMap::new();
    let mut puestas: Vec<Option<Puesta>> = Vec::with_capacity(ahora.len());
    let mut por_leer = Vec::new();
    for (sitio, (casilla, pareja)) in ahora
        .iter()
        .zip(emparejar(&de_antes, &de_ahora))
        .enumerate()
    {
        if let Some(i) = pareja {
            quedan[i] = true;
        }
        let vieja = pareja.map(|i| (antes[i].2, antes[i].3));
        if casilla.titulo.is_empty() {
            if let Some(i) = pareja {
                quedan[i] = false;
                vacias.insert(i, sitio);
            }
            puestas.push(None);
            continue;
        }
        let vieja = vieja.or_else(|| {
            let i = sueltas
                .iter()
                .position(|s| s.casilla.is_none() && s.titulo == casilla.titulo)?;
            let suya = sueltas.remove(i).id;
            Some((suya, unida(suya)))
        });
        let trae = match vieja {
            Some((suya, Some(_))) => {
                let suyas = hijas(l.conexion, suya)?;
                suyas.iter().any(|hija| hija.hoja != Some(id))
            }
            Some((suya, None)) => {
                tiene_casillas(&l.conexion.query_row(
                    "SELECT texto FROM elementos WHERE id = ?1",
                    [suya],
                    |fila| fila.get::<_, String>(0),
                )?) && !self::sueltas(l.conexion, suya)?.is_empty()
            }
            None => false,
        };
        // Con subtareas en su propio texto, o unidas, no cabe más adentro.
        let arriba = cuelga_de(&ahora, sitio).filter(|_| !trae);
        let (nivel, de) = match arriba.and_then(|cual| Some((cual, puestas[cual]?))) {
            Some((cual, puesta)) if puesta.nivel < caben => (puesta.nivel + 1, Some(cual)),
            Some((_, puesta)) => (puesta.nivel, puesta.de),
            None => (1, None),
        };
        let madre = de.and_then(|cual| puestas[cual]).map_or(id, |p| p.id);
        let suya = poner(l, &hoja, madre, sitio, casilla, vieja)?;
        let igual = matches!(vieja, Some((_, Some(viva))) if viva.padre == Some(madre));
        if vieja.is_some() && !igual {
            por_leer.push(suya);
        }
        puestas.push(Some(Puesta {
            id: suya,
            nivel,
            de,
        }));
    }
    // Las que ya no están en el texto, primero las de más arriba.
    let mut niveles: HashMap<Id, usize> =
        puestas.iter().flatten().map(|p| (p.id, p.nivel)).collect();
    let perdidas: Vec<usize> = (0..antes.len()).filter(|i| !quedan[*i]).collect();
    let ids: Vec<Id> = perdidas.iter().map(|i| antes[*i].2).collect();
    for i in perdidas {
        let (_, _, suya, viva) = antes[i];
        let vacia = vacias.get(&i).copied();
        if unida(suya).is_some() {
            l.escribir("elementos", suya, &[("casilla", &vacia)])?;
            continue;
        }
        let viva = match viva {
            Some(viva) if se_queda(l.conexion, viva, &ids)? => viva,
            _ => {
                soltar(l, suya, viva.map(|e| e.estado), vacia)?;
                continue;
            }
        };
        // Con las que trae tiene que caber donde estaba; si no, sube.
        let abajo = descendientes(l.conexion, suya)?;
        let abajo = abajo.iter().map(|(nivel, _)| *nivel).max().unwrap_or(0);
        let arriba = viva
            .padre
            .and_then(|madre| Some((madre, *niveles.get(&madre)?)));
        let (madre, nivel) = arriba
            .filter(|(_, nivel)| nivel + 1 + abajo <= caben)
            .unwrap_or((id, 0));
        niveles.insert(suya, nivel + 1);
        l.escribir(
            "elementos",
            suya,
            &[
                ("padre", &madre),
                ("unida", &true),
                ("casilla", &vacia),
                ("subtitulo", &""),
            ],
        )?;
    }
    // Las que volvieron o cambiaron de nivel: las casillas de su propio texto
    // pueden ser subtareas otra vez.
    for suya in por_leer {
        leer_casillas(l, suya)?;
    }
    Ok(())
}

fn tiene_casillas(texto: &str) -> bool {
    casillas(texto).iter().any(|c| !c.titulo.is_empty())
}

/// Deja una subtarea como su casilla. La crea si no había.
fn poner(
    l: &mut Libreta,
    hoja: &Elemento,
    madre: Id,
    sitio: usize,
    casilla: &Casilla,
    vieja: Option<(Id, Option<&Elemento>)>,
) -> Resultado<Id> {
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
    // El subtítulo ya se ve en la tarea que la contiene.
    let subtitulo = if madre == hoja.id {
        casilla.subtitulo.as_str()
    } else {
        ""
    };
    if let Some(e) = viva
        && e.titulo == casilla.titulo
        && e.subtitulo == subtitulo
        && e.hoja == Some(hoja.id)
        && e.casilla == Some(sitio)
        && e.estado == estado
        && e.padre == Some(madre)
    {
        return Ok(e.id);
    }
    let valores: [(&str, &dyn ToSql); 8] = [
        ("titulo", &casilla.titulo),
        ("subtitulo", &subtitulo),
        ("casilla", &sitio),
        ("estado", &estado),
        ("hecha_dia", &hecha_dia),
        ("tomada_en", &tomada_en),
        ("padre", &madre),
        ("hoja", &hoja.id),
    ];
    let mut todos = valores.to_vec();
    let Some((id, _)) = vieja else {
        let proyecto = if madre == hoja.id {
            hoja.proyecto
        } else {
            uno(l.conexion, madre)?.proyecto
        };
        todos.push(("proyecto", &proyecto));
        return insertar(l, &casilla.titulo, &todos[1..]);
    };
    todos.extend([
        ("borrado", &false as &dyn ToSql),
        ("soltada", &false),
        ("unida", &false),
    ]);
    l.escribir("elementos", id, &todos)?;
    Ok(id)
}

/// Escribe en el texto de una tarea lo que cambió en las subtareas que están en
/// él: marcas, títulos y las que aún no tienen línea.
pub(super) fn reflejar(l: &mut Libreta, id: Id) -> Resultado<()> {
    let hoja = uno(l.conexion, id)?;
    let mut suyas = de_la_hoja(l.conexion, id)?;
    if hoja.es_nota || suyas.is_empty() {
        return Ok(());
    }
    let mut cajas = casillas(&hoja.texto);
    let mut lineas: Vec<String> = hoja.texto.split('\n').map(str::to_owned).collect();
    for hija in &mut suyas {
        let Some(caja) = hija.casilla.and_then(|sitio| cajas.get(sitio)) else {
            hija.casilla = None;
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
    }
    for i in 0..suyas.len() {
        if suyas[i].casilla.is_some() {
            continue;
        }
        let puesta = agregar_linea(&mut lineas, &cajas, &suyas, &suyas[i], id);
        cajas = casillas(&lineas.join("\n"));
        let Some(sitio) = cajas.iter().position(|caja| caja.linea == puesta) else {
            continue;
        };
        // Las de más abajo se corren una casilla.
        for otra in &mut suyas {
            if let Some(suyo) = otra.casilla.as_mut().filter(|suyo| **suyo >= sitio) {
                *suyo += 1;
                cambiar(l, otra.id, &[("casilla", suyo)])?;
            }
        }
        for suelta in sueltas(l.conexion, id)? {
            if let Some(suyo) = suelta.casilla.filter(|suyo| *suyo >= sitio) {
                l.escribir("elementos", suelta.id, &[("casilla", &(suyo + 1))])?;
            }
        }
        suyas[i].casilla = Some(sitio);
        let subtitulo = if suyas[i].padre == Some(id) {
            cajas[sitio].subtitulo.as_str()
        } else {
            ""
        };
        cambiar(
            l,
            suyas[i].id,
            &[("casilla", &sitio), ("subtitulo", &subtitulo)],
        )?;
    }
    let texto = lineas.join("\n");
    if texto != hoja.texto {
        cambiar(l, id, &[("texto", &texto)])?;
    }
    Ok(())
}

/// Agrega la línea de una subtarea después de la última de sus hermanas y de lo
/// que cuelga de ella. Devuelve en qué línea quedó.
fn agregar_linea(
    lineas: &mut Vec<String>,
    cajas: &[Casilla],
    suyas: &[Elemento],
    nueva: &Elemento,
    hoja: Id,
) -> usize {
    let de = suyas
        .iter()
        .find(|e| Some(e.id) == nueva.padre && e.id != hoja)
        .and_then(|madre| madre.casilla);
    let hermana = suyas
        .iter()
        .filter_map(|e| e.casilla)
        .filter(|sitio| cuelga_de(cajas, *sitio) == de)
        .max();
    let blancos = |linea: &str| linea[..linea.len() - linea.trim_start().len()].to_owned();
    let (sitio, sangria) = match (hermana, de) {
        (Some(hermana), _) => {
            let linea = cajas[hermana].linea;
            (fin_de_lo_que_cuelga(lineas, linea), blancos(&lineas[linea]))
        }
        (None, Some(madre)) => {
            let linea = cajas[madre].linea;
            (
                fin_de_lo_que_cuelga(lineas, linea),
                blancos(&lineas[linea]) + "  ",
            )
        }
        (None, None) => {
            while lineas.last().is_some_and(|linea| linea.trim().is_empty()) {
                lineas.pop();
            }
            if !lineas.is_empty() {
                lineas.push(String::new());
            }
            (lineas.len(), String::new())
        }
    };
    let marca = if nueva.estado == Estado::Hecha {
        'x'
    } else {
        ' '
    };
    lineas.insert(sitio, format!("{sangria}- [{marca}] {}", nueva.titulo));
    sitio
}

/// Quita de cada texto las líneas de unas subtareas que se borran.
pub(super) fn quitar_lineas(l: &mut Libreta, borradas: &[Elemento]) -> Resultado<()> {
    let mut hojas: Vec<Id> = Vec::new();
    // Si la hoja también se borra, su texto se queda como está.
    let sigue = |hoja: &Id| borradas.iter().all(|e| e.id != *hoja);
    for hoja in borradas.iter().filter_map(|e| e.hoja).filter(sigue) {
        if !hojas.contains(&hoja) {
            hojas.push(hoja);
        }
    }
    for hoja in hojas {
        let suyas = borradas.iter().filter(|e| e.hoja == Some(hoja));
        let sitios: Vec<usize> = suyas.filter_map(|e| e.casilla).collect();
        let texto = uno(l.conexion, hoja)?.texto;
        let cajas = casillas(&texto);
        let fuera = |numero| {
            let mut suyas = sitios.iter().filter_map(|sitio| cajas.get(*sitio));
            suyas.any(|caja| caja.linea == numero)
        };
        let quedan: Vec<&str> = texto
            .split('\n')
            .enumerate()
            .filter_map(|(numero, linea)| (!fuera(numero)).then_some(linea))
            .collect();
        cambiar(l, hoja, &[("texto", &quedan.join("\n"))])?;
        correr(l, hoja, &sitios)?;
    }
    Ok(())
}

/// Vuelve a contar las casillas de un texto donde ya no están esas.
fn correr(l: &mut Libreta, hoja: Id, quitadas: &[usize]) -> Resultado<()> {
    let nuevo = |sitio: Option<usize>| {
        let sitio = sitio.filter(|sitio| !quitadas.contains(sitio))?;
        let antes = quitadas.iter().filter(|quitada| **quitada < sitio).count();
        (antes > 0).then_some(sitio - antes)
    };
    for suya in de_la_hoja(l.conexion, hoja)? {
        if let Some(sitio) = nuevo(suya.casilla) {
            cambiar(l, suya.id, &[("casilla", &sitio)])?;
        }
    }
    for suelta in sueltas(l.conexion, hoja)? {
        if let Some(sitio) = nuevo(suelta.casilla) {
            l.escribir("elementos", suelta.id, &[("casilla", &sitio)])?;
        }
    }
    Ok(())
}

/// Quita la línea de una subtarea que se va a otra parte. Lo que colgaba de ella
/// pasa a su propio texto, con sus subtareas.
pub(super) fn arrancar(l: &mut Libreta, hija: &Elemento) -> Resultado<()> {
    let (Some(hoja), Some(sitio)) = (hija.hoja, hija.casilla) else {
        return Ok(());
    };
    let texto = uno(l.conexion, hoja)?.texto;
    let cajas = casillas(&texto);
    let Some(caja) = cajas.get(sitio) else {
        return Ok(());
    };
    let mut lineas: Vec<&str> = texto.split('\n').collect();
    let mut fin = fin_de_lo_que_cuelga(&lineas, caja.linea);
    let adentro = |fin: usize| {
        let dentro = |c: &&Casilla| caja.linea < c.linea && c.linea < fin;
        cajas.iter().filter(dentro).count()
    };
    // Las que cuelgan de una del último nivel no son suyas, sino hermanas.
    let ajenas = de_la_hoja(l.conexion, hoja)?.into_iter().any(|e| {
        let suya = e
            .casilla
            .is_some_and(|c| sitio < c && c <= sitio + adentro(fin));
        suya && e.padre != Some(hija.id)
    });
    if ajenas {
        fin = caja.linea + 1;
    }
    let cuantas = adentro(fin);
    let bloque: Vec<&str> = lineas.drain(caja.linea..fin).skip(1).collect();
    cambiar(l, hoja, &[("texto", &lineas.join("\n"))])?;

    let mut propio = uno(l.conexion, hija.id)?.texto;
    let ya = casillas(&propio).len();
    if bloque.iter().any(|linea| !linea.trim().is_empty()) {
        propio.truncate(propio.trim_end().len());
        if !propio.is_empty() {
            propio.push_str("\n\n");
        }
        propio.push_str(&sin_sangria(&bloque));
        cambiar(l, hija.id, &[("texto", &propio)])?;
    }
    let pasa = |suyo: &Option<usize>| suyo.filter(|s| sitio < *s && *s <= sitio + cuantas);
    let vivas = de_la_hoja(l.conexion, hoja)?;
    let vivas = vivas.iter().map(|e| (e.id, e.casilla));
    let sin_texto = sueltas(l.conexion, hoja)?;
    let sin_texto = sin_texto.iter().map(|s| (s.id, s.casilla));
    for (id, suyo) in vivas.chain(sin_texto).collect::<Vec<_>>() {
        if let Some(suyo) = pasa(&suyo) {
            let nuevo = ya + suyo - sitio - 1;
            l.escribir("elementos", id, &[("hoja", &hija.id), ("casilla", &nuevo)])?;
        }
    }
    let quitadas: Vec<usize> = (sitio..=sitio + cuantas).collect();
    correr(l, hoja, &quitadas)
}

/// Unas líneas sin la sangría que tienen todas ni los blancos del comienzo.
fn sin_sangria(lineas: &[&str]) -> String {
    let con_algo = |linea: &&&str| !linea.trim().is_empty();
    let blancos = |linea: &str| linea.chars().take_while(|c| c.is_whitespace()).count();
    let sobra = lineas.iter().filter(con_algo).map(|l| blancos(l)).min();
    let sobra = sobra.unwrap_or(0);
    let limpias: Vec<String> = lineas
        .iter()
        .skip_while(|linea| linea.trim().is_empty())
        .map(|linea| linea.chars().skip(sobra).collect())
        .collect();
    limpias.join("\n")
}

/// Al deshacer un cambio se conserva lo que se escribió después: las subtareas
/// vuelven a seguir al texto.
pub(crate) fn releer(conexion: &Connection, id: Id, ahora: &Momento) -> Resultado<()> {
    if super::datos::existe(conexion, id)? {
        leer_casillas(&mut Libreta::nueva(conexion, ahora), id)?;
    }
    Ok(())
}

/// Pone las subtareas como dice el texto en las tareas que llegan de una
/// migración: primero en las de arriba, que deciden el nivel de las demás.
pub(crate) fn reparar(conexion: &Connection) -> Resultado<()> {
    let ahora = Momento::ahora();
    let mut l = Libreta::nueva(conexion, &ahora);
    for nivel in ["padre IS NULL", "padre IS NOT NULL"] {
        let con_casillas = format!("es_nota = 0 AND {nivel} AND instr(texto, '] ') > 0");
        for tarea in varios(conexion, &con_casillas, [])? {
            if super::datos::existe(conexion, tarea.id)? {
                leer_casillas(&mut l, tarea.id)?;
            }
        }
    }
    Ok(())
}
