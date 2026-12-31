use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use super::{DiasSemana, Repeticion, Rutina, repeticion::Columnas};
use crate::{
    Almacen, Deshacer, Error, Id, Momento, Resultado,
    deshacer::Libreta,
    elementos::EnProceso,
    texto::{nombre_limpio, plegar},
};

fn leer(conexion: &Connection) -> Resultado<Vec<Rutina>> {
    let mut hechas: HashMap<Id, BTreeSet<NaiveDate>> = HashMap::new();
    let mut consulta = conexion
        .prepare_cached("SELECT habito_id, dia FROM habitos_cumplidos WHERE borrado = 0")?;
    for fila in consulta.query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))? {
        let (rutina, dia) = fila?;
        hechas.entry(rutina).or_default().insert(dia);
    }
    let mut historial: HashMap<Id, BTreeMap<NaiveDate, Repeticion>> = HashMap::new();
    let mut consulta = conexion.prepare_cached(
        "SELECT habito_id, desde, dias_semana, tipo, cada, inicio, del_mes
         FROM habitos_dias WHERE borrado = 0",
    )?;
    for fila in consulta.query_map([], |fila| {
        let desde = fila.get(1)?;
        let columnas = Columnas {
            dias: fila.get(2)?,
            tipo: fila.get(3)?,
            cada: fila.get(4)?,
            inicio: fila.get(5)?,
            del_mes: fila.get(6)?,
        };
        Ok((fila.get(0)?, desde, columnas.leer(desde)))
    })? {
        let (rutina, desde, regla) = fila?;
        historial.entry(rutina).or_default().insert(desde, regla);
    }
    let rutinas = conexion
        .prepare_cached(
            "SELECT id, nombre, dias_semana, hora, texto, proceso_dia FROM habitos
             WHERE borrado = 0 AND archivado = 0 ORDER BY orden, creado_en, id",
        )?
        .query_map([], |fila| {
            let id = fila.get(0)?;
            let historial: BTreeMap<_, _> = historial.remove(&id).unwrap_or_default();
            let dias = DiasSemana(fila.get(2)?);
            Ok(Rutina {
                id,
                nombre: fila.get(1)?,
                repite: historial
                    .values()
                    .next_back()
                    .copied()
                    .unwrap_or(dias.into()),
                hora: fila.get(3)?,
                texto: fila.get(4)?,
                proceso_dia: fila.get(5)?,
                historial,
                hechas: hechas.remove(&id).unwrap_or_default(),
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rutinas)
}

fn una(conexion: &Connection, id: Id) -> Resultado<Rutina> {
    leer(conexion)?
        .into_iter()
        .find(|rutina| rutina.id == id)
        .ok_or(Error::NoExiste)
}

pub(crate) fn en_proceso(conexion: &Connection, hoy: NaiveDate) -> Resultado<Vec<EnProceso>> {
    let lista = conexion
        .prepare_cached(
            "SELECT id, coalesce(tomada_en, actualizado_en) FROM habitos
             WHERE borrado = 0 AND archivado = 0 AND proceso_dia = ?1
                AND NOT EXISTS (SELECT 1 FROM habitos_cumplidos c
                    WHERE c.habito_id = habitos.id AND c.dia = ?1 AND c.borrado = 0)",
        )?
        .query_map([hoy], |fila| {
            Ok(EnProceso {
                id: fila.get(0)?,
                es_rutina: true,
                tomada_en: fila.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(lista)
}

/// La pone en proceso hoy. Si ya estaba hecha, deja de estarlo.
pub(crate) fn tomar(l: &mut Libreta, id: Id) -> Resultado<()> {
    let (hoy, tomada_en) = (l.ahora.dia, l.ahora.utc);
    if una(l.conexion, id)?.hecha(hoy) {
        marcar(l, id, hoy, false)?;
    }
    l.cambiar(
        "habitos",
        id,
        &[("proceso_dia", &hoy), ("tomada_en", &tomada_en)],
    )
}

pub(crate) fn soltar(l: &mut Libreta, id: Id) -> Resultado<()> {
    let (sin_dia, sin_tomar): (Option<NaiveDate>, Option<DateTime<Utc>>) = (None, None);
    l.cambiar(
        "habitos",
        id,
        &[("proceso_dia", &sin_dia), ("tomada_en", &sin_tomar)],
    )
}

fn marcar(l: &mut Libreta, id: Id, dia: NaiveDate, hecha: bool) -> Resultado<()> {
    let fila = Id::de_clave(&format!("habito:{id}:{dia}"));
    l.foto("habitos_cumplidos", fila)?;
    l.conexion.execute(
        "INSERT INTO habitos_cumplidos (id, habito_id, dia, actualizado_en, borrado)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (habito_id, dia) DO UPDATE SET
            borrado = excluded.borrado, actualizado_en = excluded.actualizado_en",
        params![fila, id, dia, l.ahora.utc, !hecha],
    )?;
    Ok(())
}

/// Cómo se repite desde hoy.
fn anotar_repeticion(l: &mut Libreta, rutina: Id, regla: Repeticion) -> Resultado<()> {
    // La primera fila de las rutinas más viejas lleva el id de la rutina.
    let guardada: Option<Id> = l
        .conexion
        .prepare_cached("SELECT id FROM habitos_dias WHERE habito_id = ?1 AND desde = ?2")?
        .query_row(params![rutina, l.ahora.dia], |fila| fila.get(0))
        .optional()?;
    let columnas = Columnas::from(regla);
    let mut valores: Vec<(&str, &dyn rusqlite::ToSql)> = vec![
        ("dias_semana", &columnas.dias),
        ("tipo", &columnas.tipo),
        ("cada", &columnas.cada),
        ("inicio", &columnas.inicio),
        ("del_mes", &columnas.del_mes),
        ("borrado", &false),
    ];
    if let Some(id) = guardada {
        return l.escribir("habitos_dias", id, &valores);
    }
    let id = Id::de_clave(&format!("habito_dias:{rutina}:{}", l.ahora.dia));
    let desde = l.ahora.dia;
    valores.extend([
        ("habito_id", &rutina as &dyn rusqlite::ToSql),
        ("desde", &desde),
    ]);
    l.insertar("habitos_dias", id, &valores)
}

impl Almacen {
    /// Las rutinas, en el orden en que se crearon.
    pub fn rutinas(&self) -> Resultado<Vec<Rutina>> {
        leer(&self.conexion)
    }

    /// Empieza a contar hoy.
    pub fn crear_rutina(
        &mut self,
        nombre: &str,
        repite: impl Into<Repeticion>,
        hora: Option<NaiveTime>,
        ahora: &Momento,
    ) -> Resultado<(Id, Deshacer)> {
        let nombre = nombre_limpio(nombre)?;
        let regla = repite.into();
        regla.revisar()?;
        let repetida = plegar(&nombre);
        if self
            .rutinas()?
            .iter()
            .any(|r| plegar(&r.nombre) == repetida)
        {
            return Err(Error::invalido("Ya tienes una rutina con ese nombre."));
        }
        self.anotar(ahora, |l| {
            let id = Id::nuevo();
            let orden: i64 = l.conexion.query_row(
                "SELECT coalesce(max(orden) + 1, 0) FROM habitos",
                [],
                |fila| fila.get(0),
            )?;
            l.insertar(
                "habitos",
                id,
                &[
                    ("nombre", &nombre),
                    ("dias_semana", &Columnas::from(regla).dias),
                    ("hora", &hora),
                    ("orden", &orden),
                    ("creado_en", &ahora.utc),
                ],
            )?;
            anotar_repeticion(l, id, regla)?;
            Ok(id)
        })
    }

    pub fn renombrar_rutina(
        &mut self,
        id: Id,
        nombre: &str,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        let nombre = nombre_limpio(nombre)?;
        self.solo(ahora, |l| l.cambiar("habitos", id, &[("nombre", &nombre)]))
    }

    /// Vale desde hoy; el pasado queda como estaba.
    pub fn repetir_rutina(
        &mut self,
        id: Id,
        repite: impl Into<Repeticion>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        let regla = repite.into();
        regla
            .revisar()
            .map_err(|_| Error::invalido("Deja al menos un día"))?;
        self.solo(ahora, |l| {
            let dias = Columnas::from(regla).dias;
            l.cambiar("habitos", id, &[("dias_semana", &dias)])?;
            anotar_repeticion(l, id, regla)?;
            if una(l.conexion, id)?.toca(ahora.dia) {
                Ok(())
            } else {
                soltar(l, id)
            }
        })
    }

    pub fn poner_hora_rutina(
        &mut self,
        id: Id,
        hora: Option<NaiveTime>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| l.cambiar("habitos", id, &[("hora", &hora)]))
    }

    /// Se puede llamar mientras se escribe.
    pub fn guardar_texto_rutina(&mut self, id: Id, texto: &str, ahora: &Momento) -> Resultado<()> {
        self.solo(ahora, |l| l.cambiar("habitos", id, &[("texto", &texto)]))?;
        Ok(())
    }

    /// Marca o desmarca hoy o un día pasado en que tocaba.
    pub fn marcar_rutina(
        &mut self,
        id: Id,
        dia: NaiveDate,
        hecha: bool,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            if dia > ahora.dia || hecha && !una(l.conexion, id)?.toca(dia) {
                return Err(Error::invalido("Ese día no toca"));
            }
            if hecha && dia == ahora.dia {
                soltar(l, id)?;
            }
            marcar(l, id, dia, hecha)?;
            // Con un día pasado se pueden cumplir las de esta semana.
            let rutina = una(l.conexion, id)?;
            if rutina.en_proceso(ahora.dia) && !rutina.toca(ahora.dia) {
                soltar(l, id)?;
            }
            Ok(())
        })
    }

    pub fn borrar_rutina(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| l.cambiar("habitos", id, &[("borrado", &true)]))
    }
}
