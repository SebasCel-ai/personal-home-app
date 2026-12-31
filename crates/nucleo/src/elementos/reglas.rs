//! Reglas puras sobre un elemento y un día.

use std::collections::HashMap;

use chrono::NaiveDate;

use super::{Elemento, Estado, Fecha, NIVELES};
use crate::Id;

impl Elemento {
    /// Para poner en orden las subtareas de `madre`: primero las que están en el
    /// texto de más arriba, luego las del suyo y al final las unidas.
    pub(super) fn lugar_en(&self, madre: Id) -> (u8, usize, i64) {
        let donde = match self.hoja {
            Some(hoja) if hoja != madre => 0,
            Some(_) => 1,
            None => 2,
        };
        (donde, self.casilla.unwrap_or(usize::MAX), self.orden)
    }

    /// Tiene algo propio que leer, aunque nadie lo haya abierto en Notas.
    pub fn tiene_nota(&self) -> bool {
        self.es_nota || self.en_notas || !self.texto.trim().is_empty()
    }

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

/// Quién contiene a quién.
#[derive(Debug, Clone, Default)]
pub struct Familia<'a> {
    por_id: HashMap<Id, &'a Elemento>,
}

impl<'a> Familia<'a> {
    pub fn de(elementos: &'a [Elemento]) -> Self {
        Self {
            por_id: elementos.iter().map(|e| (e.id, e)).collect(),
        }
    }

    /// La tarea que la contiene.
    pub fn madre(&self, de: &Elemento) -> Option<&'a Elemento> {
        self.por_id.get(&de.padre?).copied()
    }

    /// Todas las que la contienen, de la más cercana a la de más arriba.
    pub fn madres(&self, de: &Elemento) -> impl Iterator<Item = &'a Elemento> {
        std::iter::successors(self.madre(de), |madre| self.madre(madre)).take(NIVELES)
    }

    /// En qué nivel está, desde 0.
    pub fn nivel(&self, de: &Elemento) -> usize {
        self.madres(de).count()
    }
}

/// Las que se ven como tareas: ni las notas ni las subtareas de una tarea que
/// ahora es solo una nota.
pub fn tareas(elementos: &[Elemento]) -> impl Iterator<Item = &Elemento> {
    let familia = Familia::de(elementos);
    elementos
        .iter()
        .filter(move |e| !e.es_nota && !familia.madres(e).any(|madre| madre.es_nota))
}

/// Las subtareas de una tarea, en el orden de su texto. Sin las de ellas.
pub fn subtareas(elementos: &[Elemento], madre: Id) -> Vec<&Elemento> {
    let mut hijas: Vec<_> = elementos
        .iter()
        .filter(|e| e.padre == Some(madre))
        .collect();
    hijas.sort_by_key(|e| e.lugar_en(madre));
    hijas
}

/// Todas las subtareas de una tarea, cada una seguida de las suyas, y en qué
/// nivel están por debajo de ella: 0 las suyas y 1 las de estas.
pub fn arbol(elementos: &[Elemento], madre: Id) -> Vec<(usize, &Elemento)> {
    let mut todas = Vec::new();
    for hija in subtareas(elementos, madre) {
        todas.push((0, hija));
        todas.extend(subtareas(elementos, hija.id).into_iter().map(|e| (1, e)));
    }
    todas
}

/// Lo que sale en Notas, también si está dentro de otra tarea.
pub fn notas(elementos: &[Elemento]) -> impl Iterator<Item = &Elemento> {
    elementos.iter().filter(|e| e.es_nota || e.en_notas)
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
