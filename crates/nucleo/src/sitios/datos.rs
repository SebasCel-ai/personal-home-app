use chrono::NaiveDate;
use rusqlite::params;

use super::RegistroSitio;
use crate::{Almacen, Id, Momento, Resultado};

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
    pub fn sitios_del_dia(&self, dia: NaiveDate) -> Resultado<Vec<RegistroSitio>> {
        let sitios = self
            .conexion
            .prepare_cached(
                "SELECT id, dominio, dia, segundos FROM registros_sitio
                 WHERE dia = ?1 AND borrado = 0 ORDER BY segundos DESC, dominio",
            )?
            .query_map([dia], |fila| {
                Ok(RegistroSitio {
                    id: fila.get(0)?,
                    dominio: fila.get(1)?,
                    dia: fila.get(2)?,
                    segundos: fila.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sitios)
    }
}
