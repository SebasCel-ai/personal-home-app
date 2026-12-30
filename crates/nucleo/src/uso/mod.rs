//! Cuánto se usó cada sitio: solo dominio, día y segundos.

use chrono::NaiveDate;
use rusqlite::{OptionalExtension, params};

use crate::{Almacen, Id, Momento, Resultado};

#[derive(Debug, Clone, PartialEq)]
pub struct UsoDeSitio {
    pub dominio: String,
    pub segundos: u32,
}

impl Almacen {
    /// Suma tiempo al sitio en el día local de `ahora`.
    pub fn sumar_sitio(&mut self, dominio: &str, segundos: u32, ahora: &Momento) -> Resultado<()> {
        self.conexion.execute(
            "INSERT INTO registros_sitio (id, dominio, dia, segundos, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (dia, dominio) DO UPDATE SET
                segundos = segundos + excluded.segundos,
                actualizado_en = excluded.actualizado_en, borrado = 0",
            params![
                Id::de_clave(&format!("sitio:{}:{dominio}", ahora.dia)),
                dominio,
                ahora.dia,
                segundos,
                ahora.utc
            ],
        )?;
        Ok(())
    }

    /// Los sitios de un día, del más usado al menos usado.
    pub fn sitios_del_dia(&self, dia: NaiveDate) -> Resultado<Vec<UsoDeSitio>> {
        let sitios = self
            .conexion
            .prepare_cached(
                "SELECT dominio, segundos FROM registros_sitio
                 WHERE dia = ?1 AND borrado = 0 ORDER BY segundos DESC, dominio",
            )?
            .query_map([dia], |fila| {
                Ok(UsoDeSitio {
                    dominio: fila.get(0)?,
                    segundos: fila.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sitios)
    }

    /// Lo que ya se gastó del tiempo de Instagram ese día.
    pub fn segundos_instagram(&self, dia: NaiveDate) -> Resultado<u32> {
        let segundos = self
            .conexion
            .prepare_cached(
                "SELECT segundos_instagram FROM registros_dia WHERE dia = ?1 AND borrado = 0",
            )?
            .query_row([dia], |fila| fila.get(0))
            .optional()?;
        Ok(segundos.unwrap_or(0))
    }

    pub fn sumar_instagram(&mut self, segundos: u32, ahora: &Momento) -> Resultado<()> {
        self.conexion.execute(
            "INSERT INTO registros_dia (id, dia, segundos_instagram, actualizado_en)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (dia) DO UPDATE SET
                segundos_instagram = segundos_instagram + excluded.segundos_instagram,
                actualizado_en = excluded.actualizado_en, borrado = 0",
            params![
                Id::de_clave(&format!("dia:{}", ahora.dia)),
                ahora.dia,
                segundos,
                ahora.utc
            ],
        )?;
        Ok(())
    }
}
