//! Lleva a `elementos` las tareas y las notas de las versiones anteriores. Las
//! tablas de antes quedan como estaban.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use crate::{Id, Resultado, texto::plegar};

struct NotaVieja {
    titulo: String,
    cuerpo: String,
    carpeta: Option<Id>,
}

pub(super) fn desde_tareas_y_notas(conexion: &Connection) -> Resultado<()> {
    conexion.execute_batch(
        "INSERT INTO elementos (id, titulo, texto, es_nota, en_notas, orden, creada_en,
            actualizado_en, borrado)
         SELECT id, titulo, cuerpo, 1, 1,
            (row_number() OVER (ORDER BY creada_en, id)) << 20, creada_en, actualizado_en, borrado
         FROM notas;

         INSERT INTO elementos (id, titulo, texto, estado, fin, hora, hecha_dia, tomada_en, orden,
            creada_en, actualizado_en, borrado)
         SELECT id, titulo, coalesce(primer_paso, ''),
            CASE columna WHEN 'curso' THEN 'proceso' WHEN 'hecho' THEN 'hecha' ELSE 'pendiente' END,
            -- Estar en Hoy sin fecha era tenerla para hoy.
            CASE WHEN columna = 'hoy' OR hora IS NOT NULL
                THEN coalesce(fecha, date('now', 'localtime')) ELSE fecha END,
            hora,
            CASE columna WHEN 'hecho'
                THEN date(coalesce(terminada_en, actualizado_en), 'localtime') END,
            CASE columna WHEN 'curso' THEN actualizado_en END,
            ((SELECT count(*) FROM notas) + row_number() OVER (
                ORDER BY CASE columna WHEN 'curso' THEN 0 WHEN 'hoy' THEN 1 ELSE 2 END, orden, id
            )) << 20,
            creada_en, actualizado_en, borrado
         FROM tareas;",
    )?;
    crear_carpetas(conexion)?;
    unir_notas_de_tareas(conexion)
}

/// Las carpetas eran una ruta escrita en cada nota: "Casa/Ideas".
fn crear_carpetas(conexion: &Connection) -> Resultado<()> {
    let rutas: Vec<String> = conexion
        .prepare("SELECT DISTINCT carpeta FROM notas WHERE carpeta <> '' ORDER BY carpeta")?
        .query_map([], |fila| fila.get(0))?
        .collect::<Result<_, _>>()?;
    for ruta in rutas {
        let mut padre: Option<Id> = None;
        let mut hasta = String::new();
        for nombre in ruta.split('/') {
            hasta.push_str(nombre);
            let id = Id::de_clave(&format!("carpeta:{hasta}"));
            conexion.execute(
                "INSERT OR IGNORE INTO carpetas (id, nombre, padre, creada_en, actualizado_en)
                 SELECT ?1, ?2, ?3, min(creada_en), min(creada_en) FROM notas",
                params![id, nombre, padre],
            )?;
            padre = Some(id);
            hasta.push('/');
        }
        conexion.execute(
            "UPDATE elementos SET carpeta = ?2 WHERE id IN (SELECT id FROM notas WHERE carpeta = ?1)",
            params![ruta, padre],
        )?;
    }
    // Una carpeta existía mientras tuviera notas.
    conexion.execute(
        "WITH RECURSIVE usadas(id) AS (
            SELECT carpeta FROM elementos WHERE borrado = 0 AND carpeta IS NOT NULL
            UNION SELECT padre FROM carpetas JOIN usadas USING (id) WHERE padre IS NOT NULL)
         UPDATE carpetas SET borrado = 1 WHERE id NOT IN (SELECT id FROM usadas)",
        [],
    )?;
    Ok(())
}

/// Una tarea y su nota pasan a ser lo mismo cuando la nota era solo de ella. Si
/// tenía varias tareas, o salieron de sus casillas, cada una queda por su lado.
fn unir_notas_de_tareas(conexion: &Connection) -> Resultado<()> {
    let parejas: Vec<(Id, String, Id)> = conexion
        .prepare(
            "SELECT t.id, t.titulo, t.nota_id FROM tareas t
             JOIN notas n ON n.id = t.nota_id AND n.borrado = 0
             WHERE t.borrado = 0
                AND NOT EXISTS (SELECT 1 FROM tareas otra
                    WHERE otra.nota_id = t.nota_id AND otra.id <> t.id AND otra.borrado = 0)
                AND NOT EXISTS (SELECT 1 FROM notas_casillas c
                    WHERE c.nota_id = t.nota_id AND c.tarea_id IS NOT NULL AND c.borrado = 0)",
        )?
        .query_map([], |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut notas: HashMap<Id, NotaVieja> = conexion
        .prepare("SELECT id, titulo, texto, carpeta FROM elementos WHERE es_nota = 1")?
        .query_map([], |fila| {
            Ok((
                fila.get(0)?,
                NotaVieja {
                    titulo: fila.get(1)?,
                    cuerpo: fila.get(2)?,
                    carpeta: fila.get(3)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (tarea, titulo, id) in parejas {
        let Some(nota) = notas.remove(&id) else {
            continue;
        };
        let paso: String = conexion.query_row(
            "SELECT texto FROM elementos WHERE id = ?1",
            [tarea],
            |fila| fila.get(0),
        )?;
        let encabezado = if plegar(nota.titulo.trim()) == plegar(titulo.trim()) {
            String::new()
        } else {
            format!("# {}", nota.titulo)
        };
        let partes = [paso, encabezado, nota.cuerpo];
        let texto: Vec<&str> = partes
            .iter()
            .map(String::as_str)
            .filter(|parte| !parte.trim().is_empty())
            .collect();
        conexion.execute(
            "UPDATE elementos SET texto = ?2, carpeta = ?3, en_notas = 1 WHERE id = ?1",
            params![tarea, texto.join("\n\n"), nota.carpeta],
        )?;
        conexion.execute("DELETE FROM elementos WHERE id = ?1", [id])?;
    }
    Ok(())
}
