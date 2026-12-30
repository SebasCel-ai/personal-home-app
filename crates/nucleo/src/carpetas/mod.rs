//! Carpetas: solo ordenan notas y no tienen información propia.

use crate::{
    Almacen, Deshacer, Error, Id, Momento, Resultado,
    almacen::Migracion,
    elementos,
    texto::{nombre_limpio, plegar},
};

pub(crate) const MIGRACIONES: &[Migracion] = &[Migracion::sql(
    "carpetas/0001_inicial",
    include_str!("0001_inicial.sql"),
)];

#[derive(Debug, Clone, PartialEq)]
pub struct Carpeta {
    pub id: Id,
    pub nombre: String,
    /// La carpeta que la contiene.
    pub padre: Option<Id>,
}

impl Almacen {
    /// Las carpetas, en el orden en que se crearon.
    pub fn carpetas(&self) -> Resultado<Vec<Carpeta>> {
        let carpetas = self
            .conexion
            .prepare_cached(
                "SELECT id, nombre, padre FROM carpetas WHERE borrado = 0
                 ORDER BY creada_en, rowid",
            )?
            .query_map([], |fila| {
                Ok(Carpeta {
                    id: fila.get(0)?,
                    nombre: fila.get(1)?,
                    padre: fila.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(carpetas)
    }

    pub fn crear_carpeta(
        &mut self,
        nombre: &str,
        padre: Option<Id>,
        ahora: &Momento,
    ) -> Resultado<(Id, Deshacer)> {
        let nombre = nombre_limpio(nombre)?;
        let carpetas = self.carpetas()?;
        if padre.is_some_and(|padre| carpetas.iter().all(|c| c.id != padre)) {
            return Err(Error::NoExiste);
        }
        let repetida = plegar(&nombre);
        if carpetas
            .iter()
            .any(|c| c.padre == padre && plegar(&c.nombre) == repetida)
        {
            return Err(Error::invalido("Ya hay una carpeta con ese nombre"));
        }
        self.anotar(ahora, |l| {
            let id = Id::nuevo();
            l.insertar(
                "carpetas",
                id,
                &[
                    ("nombre", &nombre),
                    ("padre", &padre),
                    ("creada_en", &ahora.utc),
                ],
            )?;
            Ok(id)
        })
    }

    pub fn renombrar_carpeta(
        &mut self,
        id: Id,
        nombre: &str,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        let nombre = nombre_limpio(nombre)?;
        let ((), deshacer) =
            self.anotar(ahora, |l| l.cambiar("carpetas", id, &[("nombre", &nombre)]))?;
        Ok(deshacer)
    }

    /// Lo que tenía dentro pasa a la carpeta que la contenía.
    pub fn borrar_carpeta(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        let carpetas = self.carpetas()?;
        let carpeta = carpetas
            .iter()
            .find(|c| c.id == id)
            .ok_or(Error::NoExiste)?;
        let ((), deshacer) = self.anotar(ahora, |l| {
            l.cambiar("carpetas", id, &[("borrado", &true)])?;
            for interna in carpetas.iter().filter(|c| c.padre == Some(id)) {
                l.cambiar("carpetas", interna.id, &[("padre", &carpeta.padre)])?;
            }
            elementos::cambiar_de_grupo(l, "carpeta", id, carpeta.padre)
        })?;
        Ok(deshacer)
    }
}
