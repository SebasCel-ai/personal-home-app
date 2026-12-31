//! Qué tareas se ofrecen para unir una con otra, y en qué orden.

use nucleo::{
    Elemento, Estado, Id, Proyecto,
    elementos::{NIVELES, reglas},
    plegar,
};
use slint::SharedString;

use super::{super::tareas_tarjeta::titulo, nombre_proyecto, texto};
use crate::OpcionSelector;

/// Las que se ven a la vez. Con el nombre se llega a las demás.
const CUANTAS: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Como {
    /// Se busca de cuál va a hacer parte.
    Madre,
    /// Se busca una para meterla dentro.
    Hija,
}

/// Las que pueden unirse con `de`. Las que no caben por niveles van al final:
/// al elegirlas se dice por qué.
pub fn candidatas(
    elementos: &[Elemento],
    proyectos: &[Proyecto],
    de: Id,
    como: Como,
    busca: &str,
) -> Vec<OpcionSelector> {
    let familia = reglas::Familia::de(elementos);
    let Some(suya) = elementos.iter().find(|e| e.id == de) else {
        return Vec::new();
    };
    let busca = plegar(busca.trim());
    let palabras: Vec<&str> = busca.split_whitespace().collect();
    let dentro = |hija: &Elemento, madre: Id| familia.madres(hija).any(|m| m.id == madre);
    // Cuántos niveles tiene por debajo.
    let debajo = |id: Id| {
        let suyas = reglas::arbol(elementos, id).into_iter();
        suyas.map(|(nivel, _)| nivel + 1).max().unwrap_or(0)
    };
    let cabe = |madre: &Elemento, hija: Id| familia.nivel(madre) + 1 + debajo(hija) < NIVELES;
    let mut lista: Vec<_> = reglas::tareas(elementos)
        .filter(|e| e.id != de && e.estado != Estado::Hecha && !e.titulo.is_empty())
        .filter(|e| match como {
            Como::Madre => {
                let hecha = familia.madres(e).any(|m| m.estado == Estado::Hecha);
                !dentro(e, de) && !hecha && suya.padre != Some(e.id)
            }
            Como::Hija => !dentro(suya, e.id) && e.padre != Some(de),
        })
        .filter_map(|e| {
            let nombre = plegar(&e.titulo);
            let esta = palabras.iter().all(|palabra| nombre.contains(palabra));
            let cabe = match como {
                Como::Madre => cabe(e, de),
                Como::Hija => cabe(suya, e.id),
            };
            let lugar = (
                !cabe,
                !nombre.starts_with(&busca),
                e.proyecto != suya.proyecto,
                familia.nivel(e),
                std::cmp::Reverse(e.orden),
            );
            esta.then_some((lugar, e))
        })
        .collect();
    lista.sort_by_key(|(lugar, _)| *lugar);
    let mut opciones: Vec<_> = lista
        .into_iter()
        .take(CUANTAS)
        .map(|(_, e)| {
            let proyecto = proyectos.iter().find(|p| Some(p.id) == e.proyecto);
            let detalle = match familia.madre(e) {
                Some(madre) => format!("de {}", titulo(madre)),
                None => proyecto.map(nombre_proyecto).unwrap_or_default(),
            };
            OpcionSelector {
                id: texto(Some(e.id)),
                nombre: titulo(e).into(),
                detalle: detalle.into(),
                ..OpcionSelector::default()
            }
        })
        .collect();
    if como == Como::Madre && suya.padre.is_some() && busca.is_empty() {
        opciones.push(OpcionSelector {
            id: SharedString::default(),
            nombre: "Ninguna".into(),
            ..OpcionSelector::default()
        });
    }
    opciones
}
