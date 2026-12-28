use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::NaiveDate;
use rusqlite::{Connection, params};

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

/// Un cambio que no tocó ninguna fila es de un hábito que ya no está.
fn existia(cambiados: usize) -> Resultado<()> {
    if cambiados == 0 {
        return Err(Error::NoExiste);
    }
    Ok(())
}

fn anotar_dias(
    conexion: &Connection,
    habito: Id,
    dias: DiasSemana,
    ahora: &Momento,
) -> Resultado<()> {
    conexion.execute(
        "INSERT INTO habitos_dias (id, habito_id, desde, dias_semana, actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (habito_id, desde) DO UPDATE SET
            dias_semana = excluded.dias_semana,
            actualizado_en = excluded.actualizado_en, borrado = 0",
        params![
            Id::de_clave(&format!("habito_dias:{habito}:{}", ahora.dia)),
            habito,
            ahora.dia,
            dias.0,
            ahora.utc
        ],
    )?;
    Ok(())
}

impl Almacen {
    /// Los hábitos en uso, en su orden.
    pub fn habitos(&self) -> Resultado<Vec<Habito>> {
        self.leer_habitos(false)
    }

    pub fn habitos_archivados(&self) -> Resultado<Vec<Habito>> {
        self.leer_habitos(true)
    }

    fn leer_habitos(&self, archivados: bool) -> Resultado<Vec<Habito>> {
        let mut cumplidos: HashMap<Id, BTreeSet<NaiveDate>> = HashMap::new();
        let mut consulta = self
            .conexion
            .prepare_cached("SELECT habito_id, dia FROM habitos_cumplidos WHERE borrado = 0")?;
        for fila in consulta.query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))? {
            let (habito, dia) = fila?;
            cumplidos.entry(habito).or_default().insert(dia);
        }
        let mut historial: HashMap<Id, BTreeMap<NaiveDate, DiasSemana>> = HashMap::new();
        let mut consulta = self.conexion.prepare_cached(
            "SELECT habito_id, desde, dias_semana FROM habitos_dias WHERE borrado = 0",
        )?;
        for fila in consulta.query_map([], |fila| {
            Ok((fila.get(0)?, fila.get(1)?, DiasSemana(fila.get(2)?)))
        })? {
            let (habito, desde, dias) = fila?;
            historial.entry(habito).or_default().insert(desde, dias);
        }
        let habitos = self
            .conexion
            .prepare_cached(
                "SELECT id, nombre, dias_semana FROM habitos
                 WHERE borrado = 0 AND archivado = ?1
                 ORDER BY orden, creado_en, id",
            )?
            .query_map([archivados], |fila| {
                let id = fila.get(0)?;
                Ok(Habito {
                    id,
                    nombre: fila.get(1)?,
                    dias: DiasSemana(fila.get(2)?),
                    historial: historial.remove(&id).unwrap_or_default(),
                    archivado: archivados,
                    cumplidos: cumplidos.remove(&id).unwrap_or_default(),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(habitos)
    }

    /// Lo agrega al final de la lista.
    pub fn crear_habito(
        &mut self,
        nombre: &str,
        dias: DiasSemana,
        ahora: &Momento,
    ) -> Resultado<Id> {
        let nombre = comprobar(nombre, dias)?;
        let id = Id::nuevo();
        let tx = self.conexion.transaction()?;
        tx.execute(
            "INSERT INTO habitos (id, nombre, dias_semana, orden, creado_en, actualizado_en)
             VALUES (?1, ?2, ?3, (SELECT coalesce(max(orden) + 1, 0) FROM habitos), ?4, ?4)",
            params![id, nombre, dias.0, ahora.utc],
        )?;
        anotar_dias(&tx, id, dias, ahora)?;
        tx.commit()?;
        Ok(id)
    }

    /// Los días nuevos cuentan desde hoy; el pasado queda como estaba.
    pub fn editar_habito(
        &mut self,
        id: Id,
        nombre: &str,
        dias: DiasSemana,
        ahora: &Momento,
    ) -> Resultado<()> {
        let nombre = comprobar(nombre, dias)?;
        let tx = self.conexion.transaction()?;
        let otros_dias = tx.execute(
            "UPDATE habitos SET dias_semana = ?2
             WHERE id = ?1 AND borrado = 0 AND dias_semana <> ?2",
            params![id, dias.0],
        )?;
        if otros_dias > 0 {
            anotar_dias(&tx, id, dias, ahora)?;
        }
        existia(tx.execute(
            "UPDATE habitos SET nombre = ?2, actualizado_en = ?3 WHERE id = ?1 AND borrado = 0",
            params![id, nombre, ahora.utc],
        )?)?;
        tx.commit()?;
        Ok(())
    }

    /// Lo deja en esa posición de la lista de hábitos en uso, desde 0.
    pub fn mover_habito(&mut self, id: Id, posicion: usize, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let mut orden: Vec<(Id, i64)> = tx
            .prepare(
                "SELECT id, orden FROM habitos WHERE borrado = 0 AND archivado = 0
                 ORDER BY orden, creado_en, id",
            )?
            .query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let actual = orden
            .iter()
            .position(|(otro, _)| *otro == id)
            .ok_or(Error::NoExiste)?;
        let movido = orden.remove(actual);
        orden.insert(posicion.min(orden.len()), movido);
        for (nuevo, (habito, anterior)) in (0_i64..).zip(orden) {
            if nuevo != anterior {
                tx.execute(
                    "UPDATE habitos SET orden = ?2, actualizado_en = ?3 WHERE id = ?1",
                    params![habito, nuevo, ahora.utc],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Archivado conserva su historial. Al recuperarlo vuelve al final.
    pub fn archivar_habito(&mut self, id: Id, archivado: bool, ahora: &Momento) -> Resultado<()> {
        existia(self.conexion.execute(
            "UPDATE habitos SET archivado = ?2, actualizado_en = ?3,
                orden = (SELECT max(orden) + 1 FROM habitos)
             WHERE id = ?1 AND borrado = 0",
            params![id, archivado, ahora.utc],
        )?)
    }

    /// Marca o desmarca hoy o un día pasado.
    pub fn marcar_habito(
        &mut self,
        id: Id,
        dia: NaiveDate,
        cumplido: bool,
        ahora: &Momento,
    ) -> Resultado<()> {
        if dia > ahora.dia {
            return Err(Error::AjusteInvalido(
                "Ese día todavía no llega. Puedes marcar hoy o días pasados.".into(),
            ));
        }
        existia(self.conexion.execute(
            "INSERT INTO habitos_cumplidos (id, habito_id, dia, actualizado_en, borrado)
             SELECT ?1, id, ?3, ?4, ?5 FROM habitos WHERE id = ?2 AND borrado = 0
             ON CONFLICT (habito_id, dia) DO UPDATE SET
                borrado = excluded.borrado, actualizado_en = excluded.actualizado_en",
            params![
                Id::de_clave(&format!("habito:{id}:{dia}")),
                id,
                dia,
                ahora.utc,
                !cumplido
            ],
        )?)
    }

    pub fn borrar_habito(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        existia(self.conexion.execute(
            "UPDATE habitos SET borrado = 1, actualizado_en = ?2 WHERE id = ?1 AND borrado = 0",
            params![id, ahora.utc],
        )?)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn al_migrar_los_habitos_conservan_su_orden_sus_dias_y_su_inicio() {
        let [inicial, nueva] = super::super::MIGRACIONES else {
            panic!("faltan migraciones");
        };
        let conexion = Connection::open_in_memory().unwrap();
        conexion.execute_batch(inicial.sql).unwrap();
        for (nombre, creado) in [("segundo", 11), ("primero", 10)] {
            conexion
                .execute(
                    "INSERT INTO habitos (id, nombre, dias_semana, creado_en, actualizado_en)
                     VALUES (?1, ?2, 3, ?3, ?3)",
                    params![
                        Id::nuevo(),
                        nombre,
                        format!("2026-03-{creado} 12:00:00.123456789+00:00")
                    ],
                )
                .unwrap();
        }
        conexion.execute_batch(nueva.sql).unwrap();

        let habitos = Almacen { conexion }.habitos().unwrap();
        assert_eq!(habitos[0].nombre, "primero");
        assert_eq!(habitos[1].nombre, "segundo");
        for habito in habitos {
            assert_eq!(habito.historial.len(), 1);
            assert_eq!(habito.historial.values().next(), Some(&DiasSemana(3)));
        }
    }
}
