//! Reglas puras sobre un elemento y un día.

use std::collections::HashSet;

use chrono::NaiveDate;

use super::{Elemento, Estado, Fecha};
use crate::Id;

impl Elemento {
    /// Quedó de un día anterior. Es lo único que va en rojo.
    pub fn vencida(&self, hoy: NaiveDate) -> bool {
        self.estado != Estado::Hecha && self.fecha.fin().is_some_and(|fin| fin < hoy)
    }

    /// Si le corresponde algún día entre los dos, incluidos. Una terminada cuenta
    /// el día en que se terminó, salvo que ocupe varios días.
    pub fn toca(&self, desde: NaiveDate, hasta: NaiveDate) -> bool {
        if self.estado == Estado::Hecha && !self.fecha.es_rango() {
            return self.hecha_dia.is_some_and(|d| desde <= d && d <= hasta);
        }
        let dias = self.fecha.primer_dia().zip(self.fecha.fin());
        dias.is_some_and(|(primero, ultimo)| primero <= hasta && ultimo >= desde)
    }

    /// Lo de hoy: lo que está en proceso, lo que quedó de antes y lo de este día.
    pub fn para_hoy(&self, hoy: NaiveDate) -> bool {
        self.estado == Estado::Proceso || self.vencida(hoy) || self.toca(hoy, hoy)
    }

    /// Queda para después del último día de la tarea que la contiene.
    pub fn se_pasa_de(&self, madre: &Elemento) -> bool {
        let dias = self.fecha.fin().zip(madre.fecha.fin());
        self.estado != Estado::Hecha && dias.is_some_and(|(suyo, de_ella)| suyo > de_ella)
    }
}

/// Las que se ven como tareas: ni las notas ni las subtareas de una tarea que
/// ahora es solo una nota.
pub fn tareas(elementos: &[Elemento]) -> impl Iterator<Item = &Elemento> {
    let notas: HashSet<Id> = elementos
        .iter()
        .filter(|e| e.es_nota)
        .map(|e| e.id)
        .collect();
    elementos
        .iter()
        .filter(move |e| !e.es_nota && e.padre.is_none_or(|padre| !notas.contains(&padre)))
}

/// Las subtareas de una tarea, en el orden de su texto.
pub fn subtareas(elementos: &[Elemento], madre: Id) -> Vec<&Elemento> {
    let mut hijas: Vec<_> = elementos
        .iter()
        .filter(|e| e.padre == Some(madre))
        .collect();
    hijas.sort_by_key(|e| (e.casilla.unwrap_or(usize::MAX), e.orden));
    hijas
}

/// Lo que sale en Notas.
pub fn notas(elementos: &[Elemento]) -> impl Iterator<Item = &Elemento> {
    elementos
        .iter()
        .filter(|e| e.padre.is_none() && (e.es_nota || e.en_notas))
}

/// Las que ocupan un sitio en el calendario por su cuenta: una subtarea, solo
/// si tiene su propia fecha.
pub fn con_dia(elementos: &[Elemento]) -> Vec<&Elemento> {
    tareas(elementos)
        .filter(|e| e.padre.is_none() || e.fecha != Fecha::Sin)
        .collect()
}

/// Cuántas tareas hay un día: las que faltan o, si ya pasó, las que se hicieron.
pub fn carga(con_dia: &[&Elemento], dia: NaiveDate, hoy: NaiveDate) -> usize {
    con_dia
        .iter()
        .filter(|e| (e.estado == Estado::Hecha) == (dia < hoy))
        .filter(|e| e.toca(dia, dia) || dia == hoy && e.vencida(hoy))
        .count()
}
