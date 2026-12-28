//! Une las casillas de las notas con las tareas del tablero.
//!
//! # Reglas
//!
//! - Una casilla nueva `[ ]` crea una tarea en la Bandeja. Una que nace `[x]`
//!   no crea nada: ya está hecha.
//! - Una casilla sin tarea (importada, nacida `[x]` o con la tarea borrada en
//!   el tablero) recibe una solo cuando se corrige o se vuelve a abrir.
//! - Al corregir la línea cambia el título de la tarea. La fecha cambia solo si
//!   cambió su palabra: "mañana" se calcula el día en que se escribe.
//! - Un título cambiado en el tablero corrige su línea, salvo que la línea también
//!   haya cambiado: entonces manda la nota.
//! - Si la marca cambió en la nota, manda la nota; si no, manda el tablero.
//! - Al borrar la línea se borra su tarea solo si nadie la tocó: sigue en la
//!   Bandeja, sin enfoque, sin posponer y sin hora. Si no, se queda, y volver a
//!   escribir o pegar la misma línea la recupera.
//! - Borrar la nota entera no toca sus tareas.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use super::{
    casillas::{Casilla, Conocida, casillas, con_titulo, emparejar, marcar},
    datos::escribir_cuerpo,
    fechas,
};
use crate::{Almacen, Columna, DetallesTarea, Error, Id, Momento, Resultado, Tarea};

/// Qué cambió al sincronizar una nota.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sincronizacion {
    /// El texto nuevo, si el tablero cambió alguna marca o título.
    pub cuerpo: Option<String>,
    /// Si se creó, cambió o borró alguna tarea.
    pub tareas: bool,
}

#[derive(Debug, Clone)]
struct Fila {
    id: Id,
    tarea_id: Option<Id>,
    orden: i64,
    conocida: Conocida,
}

fn filas(conexion: &Connection, nota: Id) -> Resultado<Vec<Fila>> {
    let filas = conexion
        .prepare_cached(
            "SELECT id, tarea_id, orden, titulo, fecha, hecha FROM notas_casillas
             WHERE nota_id = ?1 AND borrado = 0 ORDER BY orden, id",
        )?
        .query_map([nota], |fila| {
            Ok(Fila {
                id: fila.get(0)?,
                tarea_id: fila.get(1)?,
                orden: fila.get(2)?,
                conocida: Conocida {
                    titulo: fila.get(3)?,
                    fecha: fila.get(4)?,
                    hecha: fila.get(5)?,
                },
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(filas)
}

fn guardar(conexion: &Connection, nota: Id, fila: &Fila, ahora: &Momento) -> Resultado<()> {
    conexion
        .prepare_cached(
            "INSERT INTO notas_casillas
                (id, nota_id, tarea_id, orden, titulo, fecha, hecha, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                tarea_id = excluded.tarea_id, orden = excluded.orden, titulo = excluded.titulo,
                fecha = excluded.fecha, hecha = excluded.hecha,
                actualizado_en = excluded.actualizado_en",
        )?
        .execute(params![
            fila.id,
            nota,
            fila.tarea_id,
            fila.orden,
            fila.conocida.titulo,
            fila.conocida.fecha,
            fila.conocida.hecha,
            ahora.utc
        ])?;
    Ok(())
}

/// Anota las casillas de una nota importada sin crearles tareas.
pub(super) fn anotar_sin_tareas(
    conexion: &Connection,
    nota: Id,
    cuerpo: &str,
    ahora: &Momento,
) -> Resultado<()> {
    for (orden, casilla) in casillas(cuerpo).iter().enumerate() {
        if !casilla.titulo.is_empty() {
            guardar(
                conexion,
                nota,
                &fila_nueva(casilla, orden as i64, None),
                ahora,
            )?;
        }
    }
    Ok(())
}

fn fila_nueva(casilla: &Casilla, orden: i64, tarea_id: Option<Id>) -> Fila {
    Fila {
        id: Id::nuevo(),
        tarea_id,
        orden,
        conocida: conocida(casilla),
    }
}

fn conocida(casilla: &Casilla) -> Conocida {
    Conocida {
        titulo: casilla.titulo.clone(),
        fecha: casilla.fecha.clone(),
        hecha: casilla.hecha,
    }
}

/// El título que el tablero le dio a la tarea, si cabe en su línea. Uno que se
/// leería de otra forma se queda solo en el tablero.
fn titulo_nuevo(cuerpo: &str, tarea: &Tarea, casilla: &Casilla) -> Option<String> {
    (tarea.titulo != casilla.titulo && con_titulo(cuerpo, casilla, &tarea.titulo).is_some())
        .then(|| tarea.titulo.clone())
}

/// De abajo arriba: así las posiciones de las de arriba siguen valiendo.
fn escribir_titulos(cuerpo: &mut String, titulos: Vec<(&Casilla, String)>) {
    for (casilla, titulo) in titulos.into_iter().rev() {
        if let Some((rango, linea)) = con_titulo(cuerpo, casilla, &titulo) {
            cuerpo.replace_range(rango, &linea);
        }
    }
}

fn esta_hecha(tarea: &Tarea) -> bool {
    tarea.columna == Columna::Hecho
}

/// Si nadie la ha tocado desde que salió de la nota.
fn sin_empezar(tarea: &Tarea, conocida: &Conocida) -> bool {
    tarea.columna == Columna::Bandeja
        && tarea.minutos_enfoque == 0
        && tarea.veces_pospuesta == 0
        && tarea.hora.is_none()
        && tarea.titulo == conocida.titulo
        && (tarea.fecha.is_none() || conocida.fecha.is_some())
}

/// Tareas que salieron de una nota y se quedaron sin línea.
struct Sueltas {
    enlazadas: HashSet<Id>,
    /// El último texto que tuvo la línea borrada de cada tarea.
    borradas: HashMap<Id, String>,
}

impl Sueltas {
    fn leer(conexion: &Connection) -> Resultado<Self> {
        let enlazadas = conexion
            .prepare_cached(
                "SELECT tarea_id FROM notas_casillas WHERE borrado = 0 AND tarea_id IS NOT NULL",
            )?
            .query_map([], |fila| fila.get(0))?
            .collect::<Result<_, _>>()?;
        let borradas = conexion
            .prepare_cached(
                "SELECT tarea_id, titulo FROM notas_casillas
                 WHERE borrado = 1 AND tarea_id IS NOT NULL ORDER BY actualizado_en",
            )?
            .query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Self {
            enlazadas,
            borradas,
        })
    }

    /// La tarea que corresponde a una línea que vuelve: se cortó y se pegó, o
    /// la app se cerró justo después de crearla. Una terminada solo vuelve con
    /// una línea `[x]`; "[ ] comprar pan" otra vez es otra compra.
    fn recuperar(
        &mut self,
        tareas: &HashMap<Id, Tarea>,
        nota: Id,
        casilla: &Casilla,
    ) -> Option<Id> {
        let id = tareas
            .values()
            .filter(|t| t.nota_id.is_some() && !self.enlazadas.contains(&t.id))
            .filter(|t| casilla.hecha || !esta_hecha(t))
            .filter(|t| match self.borradas.get(&t.id) {
                Some(titulo) => *titulo == casilla.titulo,
                None => t.nota_id == Some(nota) && t.titulo == casilla.titulo,
            })
            .min_by_key(|t| (t.nota_id != Some(nota), t.orden, t.id))?
            .id;
        self.enlazadas.insert(id);
        Some(id)
    }
}

impl Almacen {
    /// Pone de acuerdo las casillas de una nota y sus tareas. Se llama tras una
    /// pausa al escribir, no con cada tecla.
    pub fn sincronizar_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<Sincronizacion> {
        let nota = self.nota(id)?;
        let casillas = casillas(&nota.cuerpo);
        let filas = filas(&self.conexion, id)?;
        if casillas.is_empty() && filas.is_empty() {
            return Ok(Sincronizacion::default());
        }
        let antes: Vec<Conocida> = filas.iter().map(|f| f.conocida.clone()).collect();
        let parejas = emparejar(&antes, &casillas);
        let tareas: HashMap<Id, Tarea> = self.tareas()?.into_iter().map(|t| (t.id, t)).collect();
        let mut sueltas = Sueltas::leer(&self.conexion)?;

        let mut cuerpo = nota.cuerpo.clone();
        let mut cambio_cuerpo = false;
        let mut cambio_tareas = false;
        let mut por_guardar = Vec::new();
        let mut titulos = Vec::new();
        let mut quedan = vec![false; filas.len()];

        // Las tareas se cambian con las funciones públicas, cada una con su
        // transacción. Si algo se corta a medias, `recuperar` las reconoce.
        for (orden, (casilla, pareja)) in casillas.iter().zip(&parejas).enumerate() {
            let Some(i) = *pareja else {
                if casilla.titulo.is_empty() || casilla.en_codigo {
                    continue;
                }
                let mut tarea_id = sueltas.recuperar(&tareas, id, casilla);
                if let Some(tarea) = tarea_id.and_then(|t| tareas.get(&t)) {
                    self.actualizar_tarea(tarea, id, casilla, ahora)?;
                    cambio_tareas = true;
                } else if !casilla.hecha {
                    tarea_id = Some(self.crear_desde(id, casilla, ahora)?);
                    cambio_tareas = true;
                }
                por_guardar.push(fila_nueva(casilla, orden as i64, tarea_id));
                continue;
            };
            quedan[i] = true;
            let fila = &filas[i];
            // Se borró el texto para escribirlo de nuevo: la línea espera.
            if casilla.titulo.is_empty() {
                continue;
            }
            let mut nueva = Fila {
                orden: orden as i64,
                conocida: conocida(casilla),
                ..fila.clone()
            };
            let cambio_texto = nueva.conocida.titulo != fila.conocida.titulo
                || nueva.conocida.fecha != fila.conocida.fecha;
            let cambio_marca = casilla.hecha != fila.conocida.hecha;
            match fila.tarea_id.and_then(|t| tareas.get(&t)) {
                Some(tarea) => {
                    if nueva.conocida.titulo == fila.conocida.titulo
                        && let Some(titulo) = titulo_nuevo(&nota.cuerpo, tarea, casilla)
                    {
                        nueva.conocida.titulo = titulo.clone();
                        titulos.push((casilla, titulo));
                        cambio_cuerpo = true;
                    }
                    if !cambio_marca && esta_hecha(tarea) != casilla.hecha {
                        nueva.conocida.hecha = esta_hecha(tarea);
                        marcar(&mut cuerpo, casilla, nueva.conocida.hecha);
                        cambio_cuerpo = true;
                    }
                    if cambio_texto {
                        let con_fecha = nueva.conocida.fecha != fila.conocida.fecha;
                        let titulo = if casilla.titulo == fila.conocida.titulo {
                            &tarea.titulo
                        } else {
                            &casilla.titulo
                        };
                        self.editar_desde(tarea, id, casilla, titulo, con_fecha, ahora)?;
                        cambio_tareas = true;
                    }
                    if cambio_marca && esta_hecha(tarea) != casilla.hecha {
                        self.marcar_tarea(tarea.id, casilla.hecha, ahora)?;
                        cambio_tareas = true;
                    }
                }
                None if !casilla.hecha && !casilla.en_codigo && (cambio_texto || cambio_marca) => {
                    nueva.tarea_id = Some(self.crear_desde(id, casilla, ahora)?);
                    cambio_tareas = true;
                }
                None => {}
            }
            if nueva.orden != fila.orden
                || nueva.tarea_id != fila.tarea_id
                || nueva.conocida != fila.conocida
            {
                por_guardar.push(nueva);
            }
        }

        escribir_titulos(&mut cuerpo, titulos);

        let borradas: Vec<&Fila> = filas
            .iter()
            .zip(&quedan)
            .filter(|(_, queda)| !**queda)
            .map(|(fila, _)| fila)
            .collect();
        for fila in &borradas {
            if let Some(tarea) = fila.tarea_id.and_then(|t| tareas.get(&t))
                && sin_empezar(tarea, &fila.conocida)
            {
                self.borrar_tarea(tarea.id, ahora)?;
                cambio_tareas = true;
            }
        }

        if !por_guardar.is_empty() || !borradas.is_empty() || cambio_cuerpo {
            let tx = self.conexion.transaction()?;
            for fila in &por_guardar {
                guardar(&tx, id, fila, ahora)?;
            }
            for fila in borradas {
                tx.execute(
                    "UPDATE notas_casillas SET borrado = 1, actualizado_en = ?2 WHERE id = ?1",
                    params![fila.id, ahora.utc],
                )?;
            }
            if cambio_cuerpo {
                escribir_cuerpo(&tx, id, &cuerpo, ahora)?;
            }
            tx.commit()?;
        }
        Ok(Sincronizacion {
            cuerpo: cambio_cuerpo.then_some(cuerpo),
            tareas: cambio_tareas,
        })
    }

    /// Lleva a las notas lo que se marcó o renombró en el tablero. No crea ni cambia
    /// tareas, así que se puede llamar en cada refresco. Devuelve las notas que
    /// cambiaron.
    pub fn traer_marcas(&mut self, ahora: &Momento) -> Resultado<Vec<Id>> {
        let tareas: HashMap<Id, Tarea> = self.tareas()?.into_iter().map(|t| (t.id, t)).collect();
        let enlazadas: Vec<(Id, Id, bool, String)> = self
            .conexion
            .prepare_cached(
                "SELECT c.nota_id, c.tarea_id, c.hecha, c.titulo FROM notas_casillas c
                 JOIN notas n ON n.id = c.nota_id AND n.borrado = 0
                 WHERE c.borrado = 0 AND c.tarea_id IS NOT NULL",
            )?
            .query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?)))?
            .collect::<Result<_, _>>()?;
        let mut notas: Vec<Id> = enlazadas
            .into_iter()
            .filter(|(_, tarea, hecha, titulo)| {
                tareas
                    .get(tarea)
                    .is_some_and(|t| esta_hecha(t) != *hecha || t.titulo != *titulo)
            })
            .map(|(nota, ..)| nota)
            .collect();
        notas.sort_unstable();
        notas.dedup();

        let mut cambiadas = Vec::new();
        for id in notas {
            let original = self.nota(id)?.cuerpo;
            let mut cuerpo = original.clone();
            let casillas = casillas(&original);
            let filas = filas(&self.conexion, id)?;
            let antes: Vec<Conocida> = filas.iter().map(|f| f.conocida.clone()).collect();
            let mut nuevas = Vec::new();
            let mut titulos = Vec::new();
            for (casilla, pareja) in casillas.iter().zip(emparejar(&antes, &casillas)) {
                let Some(fila) = pareja.map(|i| &filas[i]) else {
                    continue;
                };
                let Some(tarea) = fila.tarea_id.and_then(|t| tareas.get(&t)) else {
                    continue;
                };
                let hecha = esta_hecha(tarea);
                let mut nueva = fila.clone();
                // Si también cambió en la nota, decide `sincronizar_nota`.
                if fila.conocida.hecha == casilla.hecha && hecha != casilla.hecha {
                    marcar(&mut cuerpo, casilla, hecha);
                    nueva.conocida.hecha = hecha;
                }
                if fila.conocida.titulo == casilla.titulo
                    && let Some(titulo) = titulo_nuevo(&original, tarea, casilla)
                {
                    nueva.conocida.titulo = titulo.clone();
                    titulos.push((casilla, titulo));
                }
                if nueva.conocida != fila.conocida {
                    nuevas.push(nueva);
                }
            }
            escribir_titulos(&mut cuerpo, titulos);
            if nuevas.is_empty() {
                continue;
            }
            let tx = self.conexion.transaction()?;
            for fila in &nuevas {
                guardar(&tx, id, fila, ahora)?;
            }
            escribir_cuerpo(&tx, id, &cuerpo, ahora)?;
            tx.commit()?;
            cambiadas.push(id);
        }
        Ok(cambiadas)
    }

    /// Cambia el nombre de una tarea desde el tablero. Su línea en la nota lo
    /// recibe en [`traer_marcas`](Self::traer_marcas). Si tiene línea, una fecha
    /// escrita al final cuenta igual que en la nota: allí se leería así.
    pub fn renombrar_tarea(&mut self, id: Id, titulo: &str, ahora: &Momento) -> Resultado<()> {
        let titulo = titulo.split_whitespace().collect::<Vec<_>>().join(" ");
        let tarea = self
            .tareas()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or(Error::NoExiste)?;
        if tarea.titulo == titulo {
            return Ok(());
        }
        let sin_fecha_escrita = self
            .conexion
            .prepare_cached(
                "SELECT 1 FROM notas_casillas
                 WHERE tarea_id = ?1 AND borrado = 0 AND fecha IS NULL",
            )?
            .exists([id])?;
        let mut detalles = DetallesTarea {
            titulo,
            fecha: tarea.fecha,
            hora: tarea.hora,
            nota_id: tarea.nota_id,
        };
        if sin_fecha_escrita
            && let (titulo, Some(palabra)) = fechas::separar(&detalles.titulo.clone())
        {
            detalles.titulo = titulo.to_owned();
            detalles.fecha = fechas::resolver(&palabra, ahora.dia);
        }
        self.editar_tarea(id, detalles, ahora)
    }

    /// Crea una nota vacía para una tarea, con su nombre, y las enlaza.
    pub fn crear_nota_de_tarea(&mut self, id: Id, ahora: &Momento) -> Resultado<Id> {
        let tarea = self
            .tareas()?
            .into_iter()
            .find(|t| t.id == id)
            .ok_or(Error::NoExiste)?;
        let nota = self.crear_nota(&tarea.titulo, "", "", ahora)?;
        let detalles = DetallesTarea {
            titulo: tarea.titulo,
            fecha: tarea.fecha,
            hora: tarea.hora,
            nota_id: Some(nota),
        };
        self.editar_tarea(id, detalles, ahora)?;
        Ok(nota)
    }

    fn crear_desde(&mut self, nota: Id, casilla: &Casilla, ahora: &Momento) -> Resultado<Id> {
        let detalles = DetallesTarea {
            titulo: casilla.titulo.clone(),
            fecha: dia(casilla, ahora),
            hora: None,
            nota_id: Some(nota),
        };
        Ok(self.crear_tarea(detalles, ahora)?.id)
    }

    fn editar_desde(
        &mut self,
        tarea: &Tarea,
        nota: Id,
        casilla: &Casilla,
        titulo: &str,
        con_fecha: bool,
        ahora: &Momento,
    ) -> Resultado<()> {
        let detalles = DetallesTarea {
            titulo: titulo.to_owned(),
            fecha: if con_fecha {
                dia(casilla, ahora)
            } else {
                tarea.fecha
            },
            hora: tarea.hora,
            nota_id: Some(nota),
        };
        self.editar_tarea(tarea.id, detalles, ahora)
    }

    /// Deja una tarea recuperada como dice su línea.
    fn actualizar_tarea(
        &mut self,
        tarea: &Tarea,
        nota: Id,
        casilla: &Casilla,
        ahora: &Momento,
    ) -> Resultado<()> {
        self.editar_desde(
            tarea,
            nota,
            casilla,
            &casilla.titulo,
            casilla.fecha.is_some(),
            ahora,
        )?;
        if esta_hecha(tarea) != casilla.hecha {
            self.marcar_tarea(tarea.id, casilla.hecha, ahora)?;
        }
        Ok(())
    }

    /// Al abrirla vuelve a la Bandeja: una nota nunca mete nada en Hoy.
    fn marcar_tarea(&mut self, id: Id, hecha: bool, ahora: &Momento) -> Resultado<()> {
        let destino = if hecha {
            Columna::Hecho
        } else {
            Columna::Bandeja
        };
        self.mover_tarea(id, destino, None, ahora)
    }
}

fn dia(casilla: &Casilla, ahora: &Momento) -> Option<chrono::NaiveDate> {
    casilla
        .fecha
        .as_deref()
        .and_then(|palabra| fechas::resolver(palabra, ahora.dia))
}
