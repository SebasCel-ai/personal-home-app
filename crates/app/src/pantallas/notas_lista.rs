//! La lista de Notas: las carpetas con lo suyo adentro, los proyectos con sus
//! notas sin carpeta y las notas sueltas, como filas una debajo de otra.

use std::collections::{HashMap, HashSet};

use nucleo::{Elemento, Id, Proyecto, carpetas::Carpeta};

use super::{tareas_selector::nombre_proyecto, texto};
use crate::{FilaNotas, QueFilaNotas};

const ALTO_CARPETA: f32 = 34.0;
const ALTO_NOTA: f32 = 32.0;

/// La carpeta a la que se le escribe el nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nombrando {
    /// Una que va a nacer, dentro de otra o suelta.
    Nueva(Option<Id>),
    Cambia(Id),
}

pub struct Lista<'a> {
    pub carpetas: &'a [Carpeta],
    pub proyectos: &'a [Proyecto],
    pub notas: Vec<&'a Elemento>,
    /// Las carpetas y los proyectos que muestran lo de adentro.
    pub abiertas: &'a HashSet<Id>,
    pub nombrando: Option<Nombrando>,
    /// La nota que se lee.
    pub elegida: Option<Id>,
}

/// Unas filas y lo que miden juntas.
#[derive(Debug, Default)]
pub struct Filas {
    pub filas: Vec<FilaNotas>,
    pub alto: f32,
}

impl Filas {
    fn poner(&mut self, mut fila: FilaNotas) {
        fila.y = self.alto;
        self.alto += match fila.que {
            QueFilaNotas::Nota => ALTO_NOTA,
            _ => ALTO_CARPETA,
        };
        self.filas.push(fila);
    }
}

pub fn nombre_de(titulo: &str) -> &str {
    if titulo.is_empty() {
        "Sin título"
    } else {
        titulo
    }
}

/// Esa carpeta y las que la contienen.
pub fn camino(carpetas: &[Carpeta], desde: Option<Id>) -> Vec<Id> {
    let mut camino = Vec::new();
    let mut sigue = desde;
    while let Some(carpeta) = carpetas.iter().find(|c| Some(c.id) == sigue) {
        if camino.contains(&carpeta.id) {
            break;
        }
        camino.push(carpeta.id);
        sigue = carpeta.padre;
    }
    camino
}

/// Lo que hay que abrir para ver una nota en la lista. Una subtarea no sale.
pub fn donde_sale(carpetas: &[Carpeta], nota: &Elemento) -> Vec<Id> {
    if nota.padre.is_some() {
        return Vec::new();
    }
    let mut camino = camino(carpetas, nota.carpeta);
    if camino.is_empty() {
        camino.extend(nota.proyecto);
    }
    camino
}

/// Por carpeta. Lo que está en una que ya no existe sale en su proyecto o, si no
/// tiene, suelto.
struct Grupos<'a> {
    carpetas: HashMap<Option<Id>, Vec<&'a Carpeta>>,
    notas: HashMap<Option<Id>, Vec<&'a Elemento>>,
    /// Las que no están en una carpeta.
    de_proyecto: HashMap<Id, Vec<&'a Elemento>>,
}

impl Grupos<'_> {
    fn cuenta(&self, carpeta: Id) -> usize {
        let suyas = self.notas.get(&Some(carpeta)).map_or(0, Vec::len);
        let internas = self.carpetas.get(&Some(carpeta)).into_iter().flatten();
        suyas + internas.map(|c| self.cuenta(c.id)).sum::<usize>()
    }
}

impl Lista<'_> {
    /// Las carpetas y los proyectos con lo que se ve de ellos y, aparte, las
    /// notas sueltas.
    pub fn filas(&self) -> (Filas, Filas) {
        let carpetas = self.carpetas.iter().map(|c| c.id);
        let existen: HashSet<Id> = carpetas
            .chain(self.proyectos.iter().map(|p| p.id))
            .collect();
        let en = |id: Option<Id>| id.filter(|id| existen.contains(id));
        let mut grupos = Grupos {
            carpetas: HashMap::new(),
            notas: HashMap::new(),
            de_proyecto: HashMap::new(),
        };
        for carpeta in self.carpetas {
            let suyas = grupos.carpetas.entry(en(carpeta.padre)).or_default();
            suyas.push(carpeta);
        }
        for nota in &self.notas {
            let suyas = match (en(nota.carpeta), en(nota.proyecto)) {
                (None, Some(proyecto)) => grupos.de_proyecto.entry(proyecto).or_default(),
                (carpeta, _) => grupos.notas.entry(carpeta).or_default(),
            };
            suyas.push(nota);
        }
        let (mut arbol, mut sueltas) = (Filas::default(), Filas::default());
        self.rama(&grupos, None, 0, &mut arbol);
        for proyecto in self.proyectos {
            let Some(notas) = grupos.de_proyecto.get(&proyecto.id) else {
                continue;
            };
            let abierta = self.abiertas.contains(&proyecto.id);
            arbol.poner(FilaNotas {
                que: QueFilaNotas::Proyecto,
                id: texto(Some(proyecto.id)),
                nombre: nombre_proyecto(proyecto).into(),
                cuenta: notas.len().to_string().into(),
                abierta,
                ..FilaNotas::default()
            });
            for nota in notas.iter().filter(|_| abierta) {
                arbol.poner(self.nota(nota, 1));
            }
        }
        for nota in grupos.notas.get(&None).into_iter().flatten() {
            sueltas.poner(self.nota(nota, 0));
        }
        (arbol, sueltas)
    }

    /// Lo que hay dentro de una carpeta, menos las notas sueltas.
    fn rama(&self, grupos: &Grupos, en: Option<Id>, nivel: i32, arbol: &mut Filas) {
        let nombre = FilaNotas {
            que: QueFilaNotas::Nombre,
            nivel,
            ..FilaNotas::default()
        };
        if self.nombrando == Some(Nombrando::Nueva(en)) {
            arbol.poner(nombre.clone());
        }
        for carpeta in grupos.carpetas.get(&en).into_iter().flatten() {
            let abierta = self.abiertas.contains(&carpeta.id);
            arbol.poner(if self.nombrando == Some(Nombrando::Cambia(carpeta.id)) {
                nombre.clone()
            } else {
                FilaNotas {
                    que: QueFilaNotas::Carpeta,
                    id: texto(Some(carpeta.id)),
                    nombre: carpeta.nombre.as_str().into(),
                    nivel,
                    cuenta: grupos.cuenta(carpeta.id).to_string().into(),
                    abierta,
                    ..FilaNotas::default()
                }
            });
            if abierta {
                self.rama(grupos, Some(carpeta.id), nivel + 1, arbol);
            }
        }
        if en.is_some() {
            for nota in grupos.notas.get(&en).into_iter().flatten() {
                arbol.poner(self.nota(nota, nivel));
            }
        }
    }

    fn nota(&self, nota: &Elemento, nivel: i32) -> FilaNotas {
        FilaNotas {
            que: QueFilaNotas::Nota,
            id: texto(Some(nota.id)),
            nombre: nombre_de(&nota.titulo).into(),
            nivel,
            elegida: Some(nota.id) == self.elegida,
            es_tarea: !nota.es_nota,
            ..FilaNotas::default()
        }
    }
}

#[cfg(test)]
mod pruebas {
    use nucleo::{Almacen, elementos::reglas};

    use super::*;
    use crate::reloj;

    /// "0 Programación 3 +", "2 Closures"
    fn ver(filas: &Filas) -> Vec<String> {
        let ver = |f: &FilaNotas| match f.que {
            QueFilaNotas::Nombre => format!("{} …", f.nivel),
            QueFilaNotas::Nota => format!("{} {}", f.nivel, f.nombre),
            QueFilaNotas::Carpeta | QueFilaNotas::Proyecto => {
                let abierta = if f.abierta { "-" } else { "+" };
                let signo = if f.que == QueFilaNotas::Proyecto {
                    "*"
                } else {
                    ""
                };
                format!("{} {signo}{} {} {abierta}", f.nivel, f.nombre, f.cuenta)
            }
        };
        filas.filas.iter().map(ver).collect()
    }

    #[test]
    fn primero_las_carpetas_y_cada_una_con_lo_suyo() {
        let mut a = Almacen::en_memoria().unwrap();
        let ahora = reloj::ahora();
        let (prog, _) = a.crear_carpeta("Programación", None, &ahora).unwrap();
        let (js, _) = a.crear_carpeta("JavaScript", Some(prog), &ahora).unwrap();
        let (casa, _) = a.crear_carpeta("Casa", None, &ahora).unwrap();
        a.crear_nota("Git", Some(prog), None, &ahora).unwrap();
        a.crear_nota("Closures", Some(js), None, &ahora).unwrap();
        let (vacia, _) = a.crear_nota("", None, None, &ahora).unwrap();
        a.crear_nota("De otra", Some(Id::nuevo()), None, &ahora)
            .unwrap();
        a.crear_tarea("No sale", Default::default(), &ahora)
            .unwrap();

        let (elementos, carpetas) = (a.elementos().unwrap(), a.carpetas().unwrap());
        let filas = |abiertas: &[Id], nombrando| {
            Lista {
                carpetas: &carpetas,
                proyectos: &[],
                notas: reglas::notas(&elementos).collect(),
                abiertas: &abiertas.iter().copied().collect(),
                nombrando,
                elegida: Some(vacia),
            }
            .filas()
        };
        let (arbol, sueltas) = filas(&[], None);
        assert_eq!(ver(&arbol), ["0 Programación 2 +", "0 Casa 0 +"]);
        assert_eq!(ver(&sueltas), ["0 Sin título", "0 De otra"]);
        assert!(sueltas.filas[0].elegida && !sueltas.filas[1].elegida);
        assert_eq!((arbol.alto, sueltas.alto), (68.0, 64.0));

        let (arbol, _) = filas(&[prog, js], Some(Nombrando::Nueva(Some(prog))));
        let todo = [
            "0 Programación 2 -",
            "1 …",
            "1 JavaScript 1 -",
            "2 Closures",
            "1 Git",
            "0 Casa 0 +",
        ];
        assert_eq!(ver(&arbol), todo);
        let y: Vec<_> = arbol.filas.iter().map(|f| f.y).collect();
        assert_eq!(y, [0.0, 34.0, 68.0, 102.0, 134.0, 166.0]);

        let (arbol, _) = filas(&[], Some(Nombrando::Cambia(casa)));
        assert_eq!(ver(&arbol), ["0 Programación 2 +", "0 …"]);
        assert_eq!(camino(&carpetas, Some(js)), [js, prog]);
    }

    #[test]
    fn las_de_un_proyecto_salen_juntas_si_no_tienen_carpeta() {
        let mut a = Almacen::en_memoria().unwrap();
        let ahora = reloj::ahora();
        let (casa, _) = a.crear_carpeta("Casa", None, &ahora).unwrap();
        let (moon, _) = a.crear_proyecto("Moon", &ahora).unwrap();
        a.crear_proyecto("Sin notas", &ahora).unwrap();
        let (una, _) = a.crear_nota("Ideas", None, Some(moon), &ahora).unwrap();
        a.crear_nota("Regalos", None, None, &ahora).unwrap();
        let (dentro, _) = a
            .crear_nota("Pintar", Some(casa), Some(moon), &ahora)
            .unwrap();
        // De una carpeta y de un proyecto que ya no existen.
        let nadie = Some(Id::nuevo());
        a.crear_nota("Perdida", nadie, Some(moon), &ahora).unwrap();
        a.crear_nota("Sola", None, nadie, &ahora).unwrap();
        // Volverla tarea no la mueve.
        let detalles = nucleo::Detalles {
            proyecto: Some(moon),
            ..Default::default()
        };
        a.volver_tarea(una, detalles, &ahora).unwrap();

        let (elementos, carpetas) = (a.elementos().unwrap(), a.carpetas().unwrap());
        let proyectos = a.proyectos().unwrap();
        let filas = |abiertas: &[Id]| {
            Lista {
                carpetas: &carpetas,
                proyectos: &proyectos,
                notas: reglas::notas(&elementos).collect(),
                abiertas: &abiertas.iter().copied().collect(),
                nombrando: None,
                elegida: None,
            }
            .filas()
        };
        let (arbol, sueltas) = filas(&[]);
        assert_eq!(ver(&arbol), ["0 Casa 1 +", "0 *Moon 2 +"]);
        assert_eq!(ver(&sueltas), ["0 Regalos", "0 Sola"]);
        let (arbol, _) = filas(&[casa, moon]);
        let todo = [
            "0 Casa 1 -",
            "1 Pintar",
            "0 *Moon 2 -",
            "1 Ideas",
            "1 Perdida",
        ];
        assert_eq!(ver(&arbol), todo);
        assert_eq!(arbol.alto, 34.0 * 2.0 + 32.0 * 3.0);

        let sale = |id| donde_sale(&carpetas, elementos.iter().find(|e| e.id == id).unwrap());
        assert_eq!((sale(una), sale(dentro)), (vec![moon], vec![casa]));
    }
}
