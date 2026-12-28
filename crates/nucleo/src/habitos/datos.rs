use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use rusqlite::params;

use super::{DiasSemana, Habito};
use crate::{Almacen, Error, Id, Momento, Resultado};

fn comprobar(nombre: &str, dias: DiasSemana) -> Resultado<&str> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(Error::TextoVacio);
    }
    if dias.vacio() {
        return Err(Error::AjusteInvalido("Elige al menos un día.".into()));
    }
    Ok(nombre)
}

impl Almacen {
    pub fn habitos(&self) -> Resultado<Vec<Habito>> {
        let mut cumplidos: HashMap<Id, BTreeSet<NaiveDate>> = HashMap::new();
        let mut consulta = self
            .conexion
            .prepare_cached("SELECT habito_id, dia FROM habitos_cumplidos WHERE borrado = 0")?;
        for fila in consulta.query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))? {
            let (habito, dia) = fila?;
            cumplidos.entry(habito).or_default().insert(dia);
        }
        let habitos = self
            .conexion
            .prepare_cached(
                "SELECT id, nombre, dias_semana FROM habitos WHERE borrado = 0
                 ORDER BY creado_en, id",
            )?
            .query_map([], |fila| {
                let id = fila.get(0)?;
                Ok(Habito {
                    id,
                    nombre: fila.get(1)?,
                    dias: DiasSemana(fila.get(2)?),
                    cumplidos: cumplidos.remove(&id).unwrap_or_default(),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(habitos)
    }

    pub fn crear_habito(
        &mut self,
        nombre: &str,
        dias: DiasSemana,
        ahora: &Momento,
    ) -> Resultado<Id> {
        let nombre = comprobar(nombre, dias)?;
        let id = Id::nuevo();
        self.conexion.execute(
            "INSERT INTO habitos (id, nombre, dias_semana, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, nombre, dias.0, ahora.utc],
        )?;
        Ok(id)
    }

    pub fn editar_habito(
        &mut self,
        id: Id,
        nombre: &str,
        dias: DiasSemana,
        ahora: &Momento,
    ) -> Resultado<()> {
        let nombre = comprobar(nombre, dias)?;
        let cambiados = self.conexion.execute(
            "UPDATE habitos SET nombre = ?2, dias_semana = ?3, actualizado_en = ?4
             WHERE id = ?1 AND borrado = 0",
            params![id, nombre, dias.0, ahora.utc],
        )?;
        if cambiados == 0 {
            return Err(Error::NoExiste);
        }
        Ok(())
    }

    pub fn marcar_habito(
        &mut self,
        id: Id,
        dia: NaiveDate,
        cumplido: bool,
        ahora: &Momento,
    ) -> Resultado<()> {
        self.conexion.execute(
            "INSERT INTO habitos_cumplidos (id, habito_id, dia, actualizado_en, borrado)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (habito_id, dia) DO UPDATE SET
                borrado = excluded.borrado, actualizado_en = excluded.actualizado_en",
            params![
                Id::de_clave(&format!("habito:{id}:{dia}")),
                id,
                dia,
                ahora.utc,
                !cumplido
            ],
        )?;
        Ok(())
    }

    pub fn borrar_habito(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let cambiados = self.conexion.execute(
            "UPDATE habitos SET borrado = 1, actualizado_en = ?2 WHERE id = ?1 AND borrado = 0",
            params![id, ahora.utc],
        )?;
        if cambiados == 0 {
            return Err(Error::NoExiste);
        }
        Ok(())
    }
}
