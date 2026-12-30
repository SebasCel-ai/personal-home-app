//! Proyectos: nombre y descripción. Sus tareas y notas los señalan.

use std::collections::HashSet;

use crate::{
    Almacen, Deshacer, Elemento, Error, Id, Momento, Resultado,
    almacen::Migracion,
    elementos::{self, reglas},
    texto::{en_una_linea, nombre_limpio, plegar},
};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion::sql(
    "proyectos/0001_inicial",
    include_str!("0001_inicial.sql"),
)];

#[derive(Debug, Clone, PartialEq)]
pub struct Proyecto {
    pub id: Id,
    pub nombre: String,
    pub descripcion: String,
}

/// Las tareas de un proyecto. Una subtarea sale por su cuenta solo si la tarea
/// que la contiene no es del mismo proyecto.
pub fn tareas_de(elementos: &[Elemento], proyecto: Id) -> Vec<&Elemento> {
    let suyos: HashSet<Id> = elementos
        .iter()
        .filter(|e| e.proyecto == Some(proyecto))
        .map(|e| e.id)
        .collect();
    reglas::tareas(elementos)
        .filter(|e| suyos.contains(&e.id) && e.padre.is_none_or(|madre| !suyos.contains(&madre)))
        .collect()
}

impl Almacen {
    /// Los proyectos, en el orden en que se crearon.
    pub fn proyectos(&self) -> Resultado<Vec<Proyecto>> {
        let proyectos = self
            .conexion
            .prepare_cached(
                "SELECT id, nombre, descripcion FROM proyectos WHERE borrado = 0
                 ORDER BY creado_en, rowid",
            )?
            .query_map([], |fila| {
                Ok(Proyecto {
                    id: fila.get(0)?,
                    nombre: fila.get(1)?,
                    descripcion: fila.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(proyectos)
    }

    pub fn proyecto(&self, id: Id) -> Resultado<Proyecto> {
        let mut proyectos = self.proyectos()?.into_iter();
        proyectos.find(|p| p.id == id).ok_or(Error::NoExiste)
    }

    pub fn crear_proyecto(&mut self, nombre: &str, ahora: &Momento) -> Resultado<(Id, Deshacer)> {
        let nombre = nombre_limpio(nombre)?;
        let repetido = plegar(&nombre);
        if self
            .proyectos()?
            .iter()
            .any(|p| plegar(&p.nombre) == repetido)
        {
            return Err(Error::invalido("Ya hay un proyecto con ese nombre"));
        }
        self.anotar(ahora, |l| {
            let id = Id::nuevo();
            l.insertar(
                "proyectos",
                id,
                &[("nombre", &nombre), ("creado_en", &ahora.utc)],
            )?;
            Ok(id)
        })
    }

    /// El nombre puede quedar vacío mientras se escribe otro.
    pub fn editar_proyecto(
        &mut self,
        id: Id,
        nombre: &str,
        descripcion: &str,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        let nombre = en_una_linea(nombre);
        let ((), deshacer) = self.anotar(ahora, |l| {
            l.cambiar(
                "proyectos",
                id,
                &[("nombre", &nombre), ("descripcion", &descripcion)],
            )
        })?;
        Ok(deshacer)
    }

    /// Sus tareas y notas siguen, sin proyecto.
    pub fn borrar_proyecto(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        let ((), deshacer) = self.anotar(ahora, |l| {
            l.cambiar("proyectos", id, &[("borrado", &true)])?;
            elementos::cambiar_de_grupo(l, "proyecto", id, None)
        })?;
        Ok(deshacer)
    }
}
