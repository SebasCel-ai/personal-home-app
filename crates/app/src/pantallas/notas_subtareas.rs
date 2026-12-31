//! Las subtareas de la nota abierta, cuando es una tarea: la lista de abajo.

use chrono::NaiveDate;
use nucleo::{
    Elemento, Estado, Proyecto,
    elementos::{NIVELES, reglas::Familia},
};

use super::{
    notas_lista::nombre_de,
    tareas_selector::nombre_proyecto,
    tareas_tarjeta::{cuando, ramas},
    texto,
};
use crate::SubtareaNotas;

/// En el último nivel ya no caben, y una nota no tiene.
pub fn lleva(nota: &Elemento, elementos: &[Elemento]) -> bool {
    !nota.es_nota && Familia::de(elementos).nivel(nota) + 1 < NIVELES
}

pub fn filas(
    nota: &Elemento,
    elementos: &[Elemento],
    proyectos: &[Proyecto],
    hoy: NaiveDate,
) -> Vec<SubtareaNotas> {
    let familia = Familia::de(elementos);
    ramas(elementos, nota.id)
        .into_iter()
        .map(|rama| {
            let sub = rama.tarea;
            // Solo se dice si es otro.
            let otro = proyectos
                .iter()
                .find(|p| Some(p.id) == sub.proyecto && sub.proyecto != nota.proyecto);
            SubtareaNotas {
                id: texto(Some(sub.id)),
                titulo: nombre_de(&sub.titulo).into(),
                subtitulo: rama.empieza.into(),
                nivel: rama.nivel as i32,
                hecha: sub.estado == Estado::Hecha,
                proyecto: otro
                    .map(|p| corto(&nombre_proyecto(p)))
                    .unwrap_or_default()
                    .into(),
                puntos: sub.friccion.map_or(0, |f| f.nivel().into()),
                fecha: cuando(sub, hoy).into(),
                vencida: sub.vencida(hoy),
                pasada: familia.madre(sub).is_some_and(|m| sub.se_pasa_de(m)),
            }
        })
        .collect()
}

/// Para un botón, que no se encoge: un nombre largo se corta.
pub fn corto(nombre: &str) -> String {
    let corto: String = nombre.chars().take(24).collect();
    if corto.len() < nombre.len() {
        format!("{}…", corto.trim_end())
    } else {
        corto
    }
}

/// "1 subtarea", "3 subtareas".
pub fn cuantas(n: usize) -> String {
    format!("{n} {}", if n == 1 { "subtarea" } else { "subtareas" })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_nombre_largo_se_corta() {
        assert_eq!(corto("Ñandú"), "Ñandú");
        assert_eq!(corto(&"ñ".repeat(24)), "ñ".repeat(24));
        assert_eq!(
            corto("Una carpeta con un nombre larguísimo"),
            "Una carpeta con un nombr…"
        );
        assert_eq!(
            (cuantas(1), cuantas(2)),
            ("1 subtarea".into(), "2 subtareas".into())
        );
    }
}
