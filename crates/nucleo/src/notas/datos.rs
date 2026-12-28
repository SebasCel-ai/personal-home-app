use std::cmp::Reverse;

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::{Nota, ResumenNota, enlaces, texto::plegar};
use crate::{Almacen, Error, Id, Momento, Resultado};

const MAXIMO_RESULTADOS: usize = 200;

fn leer(fila: &Row<'_>) -> rusqlite::Result<Nota> {
    Ok(Nota {
        id: fila.get("id")?,
        titulo: fila.get("titulo")?,
        carpeta: fila.get("carpeta")?,
        cuerpo: fila.get("cuerpo")?,
        actualizado_en: fila.get("actualizado_en")?,
    })
}

/// Lo que se guarda en `busqueda`.
pub(super) fn para_buscar(titulo: &str, cuerpo: &str) -> String {
    plegar(&format!("{titulo}\n{cuerpo}"))
}

/// Cambia el texto sin mirar sus casillas.
pub(super) fn escribir_cuerpo(
    conexion: &Connection,
    id: Id,
    cuerpo: &str,
    ahora: &Momento,
) -> Resultado<()> {
    let titulo: String = conexion
        .query_row(
            "SELECT titulo FROM notas WHERE id = ?1 AND borrado = 0",
            [id],
            |fila| fila.get(0),
        )
        .optional()?
        .ok_or(Error::NoExiste)?;
    conexion.execute(
        "UPDATE notas SET cuerpo = ?2, busqueda = ?3, actualizado_en = ?4 WHERE id = ?1",
        params![id, cuerpo, para_buscar(&titulo, cuerpo), ahora.utc],
    )?;
    Ok(())
}

impl Almacen {
    pub fn notas(&self) -> Resultado<Vec<Nota>> {
        let notas = self
            .conexion
            .prepare_cached("SELECT * FROM notas WHERE borrado = 0 ORDER BY carpeta, titulo, id")?
            .query_map([], leer)?
            .collect::<Result<_, _>>()?;
        Ok(notas)
    }

    pub fn nota(&self, id: Id) -> Resultado<Nota> {
        self.conexion
            .prepare_cached("SELECT * FROM notas WHERE id = ?1 AND borrado = 0")?
            .query_row([id], leer)
            .optional()?
            .ok_or(Error::NoExiste)
    }

    /// Todas las notas sin su texto, la más reciente primero.
    pub fn resumen_notas(&self) -> Resultado<Vec<ResumenNota>> {
        let notas = self
            .conexion
            .prepare_cached(
                "SELECT id, titulo, carpeta, actualizado_en FROM notas
                 WHERE borrado = 0 ORDER BY actualizado_en DESC, id",
            )?
            .query_map([], |fila| {
                Ok(ResumenNota {
                    id: fila.get(0)?,
                    titulo: fila.get(1)?,
                    carpeta: fila.get(2)?,
                    actualizado_en: fila.get(3)?,
                    fragmento: String::new(),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(notas)
    }

    /// Notas con todas las palabras en el título o el texto, sin distinguir
    /// tildes ni mayúsculas. Primero las que las tienen en el título.
    pub fn buscar_notas(&self, texto: &str) -> Resultado<Vec<ResumenNota>> {
        self.completar_busqueda()?;
        let texto = plegar(texto);
        let mut palabras: Vec<&str> = texto.split_whitespace().collect();
        // SQLite descarta con la más larga, que es la que menos aparece.
        palabras.sort_by_key(|p| Reverse(p.len()));
        let Some(primera) = palabras.first() else {
            return Ok(Vec::new());
        };
        let mut consulta = self.conexion.prepare_cached(
            "SELECT id, titulo, carpeta, actualizado_en, cuerpo, busqueda FROM notas
             WHERE borrado = 0 AND instr(busqueda, ?1) > 0
             ORDER BY actualizado_en DESC, id",
        )?;
        let mut filas = consulta.query([primera])?;
        let mut encontradas = Vec::new();
        while let Some(fila) = filas.next()? {
            let busqueda = fila.get_ref("busqueda")?.as_str().unwrap_or_default();
            if !palabras.iter().all(|p| busqueda.contains(p)) {
                continue;
            }
            let titulo: String = fila.get("titulo")?;
            let plegado = plegar(&titulo);
            let en_titulo = palabras.iter().all(|p| plegado.contains(p));
            let cuerpo = fila.get_ref("cuerpo")?.as_str().unwrap_or_default();
            encontradas.push((
                !en_titulo,
                ResumenNota {
                    id: fila.get("id")?,
                    titulo,
                    carpeta: fila.get("carpeta")?,
                    actualizado_en: fila.get("actualizado_en")?,
                    fragmento: fragmento(cuerpo, &palabras),
                },
            ));
        }
        encontradas.sort_by_key(|(solo_texto, _)| *solo_texto);
        encontradas.truncate(MAXIMO_RESULTADOS);
        Ok(encontradas.into_iter().map(|(_, nota)| nota).collect())
    }

    /// Las notas anteriores a la búsqueda aún no tienen su texto plegado.
    fn completar_busqueda(&self) -> Resultado<()> {
        let faltan: Vec<(Id, String, String)> = self
            .conexion
            .prepare_cached("SELECT id, titulo, cuerpo FROM notas WHERE busqueda IS NULL")?
            .query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)))?
            .collect::<Result<_, _>>()?;
        for (id, titulo, cuerpo) in faltan {
            self.conexion.execute(
                "UPDATE notas SET busqueda = ?2 WHERE id = ?1",
                params![id, para_buscar(&titulo, &cuerpo)],
            )?;
        }
        Ok(())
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
            "INSERT INTO notas (id, titulo, carpeta, cuerpo, busqueda, creada_en, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                id,
                titulo,
                carpeta_limpia(carpeta),
                cuerpo,
                para_buscar(titulo, cuerpo),
                ahora.utc
            ],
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
            "UPDATE notas SET titulo = ?2, carpeta = ?3, cuerpo = ?4, busqueda = ?5,
                actualizado_en = ?6
             WHERE id = ?1 AND borrado = 0",
            params![
                id,
                titulo,
                carpeta_limpia(carpeta),
                cuerpo,
                para_buscar(titulo, cuerpo),
                ahora.utc
            ],
        )?;
        existe(cambiadas)
    }

    /// Guarda solo el texto. Es barato: se puede llamar mientras se escribe.
    /// Las casillas esperan a [`Almacen::sincronizar_nota`].
    pub fn guardar_cuerpo(&mut self, id: Id, cuerpo: &str, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        escribir_cuerpo(&tx, id, cuerpo, ahora)?;
        tx.commit()?;
        Ok(())
    }

    /// Cambia el título y los enlaces `[[ ]]` que llevaban a la nota.
    pub fn renombrar_nota(&mut self, id: Id, titulo: &str, ahora: &Momento) -> Resultado<()> {
        let titulo = titulo_limpio(titulo)?;
        let notas = self.resumen_notas()?;
        let anterior = notas.iter().find(|n| n.id == id).ok_or(Error::NoExiste)?;
        if anterior.titulo == titulo {
            return Ok(());
        }
        let tx = self.conexion.transaction()?;
        if enlaces::cabe_en_un_enlace(titulo) {
            let con_enlaces: Vec<Nota> = tx
                .prepare("SELECT * FROM notas WHERE borrado = 0 AND instr(cuerpo, '[[') > 0")?
                .query_map([], leer)?
                .collect::<Result<_, _>>()?;
            for nota in con_enlaces {
                let apunta = |destino: &str| {
                    // Barato primero: casi ningún enlace lleva a esta nota.
                    plegar(enlaces::partes(destino).1) == plegar(&anterior.titulo)
                        && destino_de(&notas, destino, &nota.carpeta) == Some(id)
                };
                if let Some(cuerpo) = enlaces::renombrar(&nota.cuerpo, titulo, apunta) {
                    escribir_cuerpo(&tx, nota.id, &cuerpo, ahora)?;
                }
            }
        }
        let cuerpo: String =
            tx.query_row("SELECT cuerpo FROM notas WHERE id = ?1", [id], |f| f.get(0))?;
        tx.execute(
            "UPDATE notas SET titulo = ?2, busqueda = ?3, actualizado_en = ?4 WHERE id = ?1",
            params![id, titulo, para_buscar(titulo, &cuerpo), ahora.utc],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Una carpeta existe mientras tenga notas: basta con escribir su nombre.
    pub fn mover_nota(&mut self, id: Id, carpeta: &str, ahora: &Momento) -> Resultado<()> {
        let cambiadas = self.conexion.execute(
            "UPDATE notas SET carpeta = ?2, actualizado_en = ?3 WHERE id = ?1 AND borrado = 0",
            params![id, carpeta_limpia(carpeta), ahora.utc],
        )?;
        existe(cambiadas)
    }

    /// Borrado lógico. Sus tareas siguen en el tablero.
    pub fn borrar_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let cambiadas = self.conexion.execute(
            "UPDATE notas SET borrado = 1, actualizado_en = ?2 WHERE id = ?1 AND borrado = 0",
            params![id, ahora.utc],
        )?;
        existe(cambiadas)
    }

    /// Deshace [`Almacen::borrar_nota`].
    pub fn restaurar_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let cambiadas = self.conexion.execute(
            "UPDATE notas SET borrado = 0, actualizado_en = ?2 WHERE id = ?1 AND borrado = 1",
            params![id, ahora.utc],
        )?;
        existe(cambiadas)
    }

    /// La nota a la que lleva un enlace `[[destino]]` escrito en `carpeta`.
    pub fn nota_enlazada(&self, destino: &str, carpeta: &str) -> Resultado<Option<Id>> {
        Ok(destino_de(&self.resumen_notas()?, destino, carpeta))
    }

    /// Como [`Almacen::nota_enlazada`], pero crea la nota si no existe: en la
    /// carpeta que diga el enlace o, si no dice, en `carpeta`.
    pub fn abrir_enlace(&mut self, destino: &str, carpeta: &str, ahora: &Momento) -> Resultado<Id> {
        if let Some(id) = self.nota_enlazada(destino, carpeta)? {
            return Ok(id);
        }
        let (suya, titulo) = enlaces::partes(destino);
        let carpeta = if suya.is_empty() { carpeta } else { suya };
        self.crear_nota(titulo, carpeta, "", ahora)
    }
}

fn destino_de(notas: &[ResumenNota], destino: &str, carpeta: &str) -> Option<Id> {
    let pares = notas
        .iter()
        .map(|n| (n.carpeta.as_str(), n.titulo.as_str()));
    enlaces::resolver(destino, carpeta, pares).map(|i| notas[i].id)
}

/// La primera línea del texto con alguna de las palabras.
fn fragmento(cuerpo: &str, palabras: &[&str]) -> String {
    let linea = cuerpo.lines().find(|linea| {
        let linea = plegar(linea);
        palabras.iter().any(|p| linea.contains(p))
    });
    let Some(linea) = linea.map(str::trim) else {
        return String::new();
    };
    // En un párrafo largo, empieza cerca de la palabra.
    let antes = palabras
        .iter()
        .filter_map(|p| plegar(linea).split(p).next().map(|s| s.chars().count()))
        .filter(|n| *n < linea.chars().count())
        .min()
        .unwrap_or(0);
    if antes <= 30 {
        return linea.chars().take(160).collect();
    }
    let resto = linea.chars().skip(antes - 20).take(160);
    "…".chars().chain(resto).collect()
}

fn existe(cambiadas: usize) -> Resultado<()> {
    if cambiadas == 0 {
        return Err(Error::NoExiste);
    }
    Ok(())
}

fn titulo_limpio(titulo: &str) -> Resultado<&str> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(Error::TextoVacio);
    }
    Ok(titulo)
}

/// "  Casa \ Ideas/ " queda como "Casa/Ideas".
pub(super) fn carpeta_limpia(carpeta: &str) -> String {
    let partes: Vec<&str> = carpeta
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|parte| !parte.is_empty())
        .collect();
    partes.join("/")
}
