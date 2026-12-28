use rusqlite::params;

use super::Nota;
use crate::{Almacen, Error, Id, Momento, Resultado};

impl Almacen {
    pub fn notas(&self) -> Resultado<Vec<Nota>> {
        let notas = self
            .conexion
            .prepare_cached(
                "SELECT id, titulo, carpeta, cuerpo, actualizado_en FROM notas
                 WHERE borrado = 0 ORDER BY carpeta, titulo, id",
            )?
            .query_map([], |fila| {
                Ok(Nota {
                    id: fila.get(0)?,
                    titulo: fila.get(1)?,
                    carpeta: fila.get(2)?,
                    cuerpo: fila.get(3)?,
                    actualizado_en: fila.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(notas)
    }

    pub fn crear_nota(
        &mut self,
        titulo: &str,
        carpeta: &str,
        cuerpo: &str,
        ahora: &Momento,
    ) -> Resultado<Id> {
        let titulo = titulo_limpio(titulo)?;
        let id = Id::nuevo();
        self.conexion.execute(
            "INSERT INTO notas (id, titulo, carpeta, cuerpo, creada_en, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, titulo, carpeta.trim(), cuerpo, ahora.utc],
        )?;
        Ok(id)
    }

    pub fn guardar_nota(
        &mut self,
        id: Id,
        titulo: &str,
        carpeta: &str,
        cuerpo: &str,
        ahora: &Momento,
    ) -> Resultado<()> {
        let titulo = titulo_limpio(titulo)?;
        let cambiadas = self.conexion.execute(
            "UPDATE notas SET titulo = ?2, carpeta = ?3, cuerpo = ?4, actualizado_en = ?5
             WHERE id = ?1 AND borrado = 0",
            params![id, titulo, carpeta.trim(), cuerpo, ahora.utc],
        )?;
        if cambiadas == 0 {
            return Err(Error::NoExiste);
        }
        Ok(())
    }

    pub fn borrar_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let cambiadas = self.conexion.execute(
            "UPDATE notas SET borrado = 1, actualizado_en = ?2 WHERE id = ?1 AND borrado = 0",
            params![id, ahora.utc],
        )?;
        if cambiadas == 0 {
            return Err(Error::NoExiste);
        }
        Ok(())
    }
}

fn titulo_limpio(titulo: &str) -> Resultado<&str> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(Error::TextoVacio);
    }
    Ok(titulo)
}
