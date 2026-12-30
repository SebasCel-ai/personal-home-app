//! Lo que hace posible el aviso «Deshacer».
//!
//! Cada cambio pasa por una [`Libreta`], que guarda cómo estaba cada fila antes
//! de tocarla. Al terminar entrega un [`Deshacer`] que las devuelve a su sitio.
//!
//! Deshacer no borra lo que se escribió después: solo devuelve las columnas que
//! tocó el cambio, y en un texto une las dos ediciones.

use rusqlite::{Connection, ToSql, params_from_iter, types::Value};

use crate::{Almacen, Error, Id, Momento, Resultado, elementos, unir::unir};

/// Los días y la hora se devuelven juntos: la tabla no admite unos sin otros.
const FECHA: [&str; 3] = ["inicio", "fin", "hora"];
/// Nombres que se escriben: si cambiaron después, se quedan.
const NOMBRES: [&str; 2] = ["titulo", "nombre"];
/// Aquí se unen las dos ediciones.
const TEXTOS: [&str; 2] = ["texto", "descripcion"];

/// Las columnas de una fila con sus valores.
type Fila = Vec<(String, Value)>;

/// Cómo devolver las cosas a como estaban. Solo sirve en la base de donde salió.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deshacer {
    fotos: Vec<Foto>,
}

#[derive(Debug, Clone, PartialEq)]
struct Foto {
    tabla: &'static str,
    id: Id,
    /// Sin fila: la creó el cambio, y deshacerlo la borra.
    antes: Option<Fila>,
    /// Cómo la dejó el cambio.
    despues: Option<Fila>,
}

impl Deshacer {
    /// El cambio no tocó nada.
    pub fn vacio(&self) -> bool {
        self.fotos.is_empty()
    }

    /// Une dos cambios seguidos para deshacerlos a la vez.
    pub fn y(mut self, despues: Self) -> Self {
        for foto in despues.fotos {
            let misma = |f: &&mut Foto| (f.tabla, f.id) == (foto.tabla, foto.id);
            match self.fotos.iter_mut().find(misma) {
                // Así estaba antes de los dos, y así quedó tras el segundo.
                Some(primera) => primera.despues = foto.despues,
                None => self.fotos.push(foto),
            }
        }
        self
    }
}

/// Un cambio en curso, dentro de su transacción.
pub(crate) struct Libreta<'a> {
    pub conexion: &'a Connection,
    pub ahora: &'a Momento,
    fotos: Vec<Foto>,
}

impl<'a> Libreta<'a> {
    pub fn nueva(conexion: &'a Connection, ahora: &'a Momento) -> Self {
        Self {
            conexion,
            ahora,
            fotos: Vec::new(),
        }
    }

    /// Hay que llamarla antes de escribir una fila. Repetirla no cambia nada.
    pub fn foto(&mut self, tabla: &'static str, id: Id) -> Resultado<()> {
        if self.fotos.iter().any(|f| f.tabla == tabla && f.id == id) {
            return Ok(());
        }
        self.fotos.push(Foto {
            tabla,
            id,
            antes: leer_fila(self.conexion, tabla, id)?,
            despues: None,
        });
        Ok(())
    }

    /// Las fotos completas, con el cambio ya hecho.
    fn terminar(mut self) -> Resultado<Vec<Foto>> {
        for foto in &mut self.fotos {
            foto.despues = leer_fila(self.conexion, foto.tabla, foto.id)?;
        }
        Ok(self.fotos)
    }

    /// Cambia columnas de una fila que no esté borrada.
    pub fn cambiar(
        &mut self,
        tabla: &'static str,
        id: Id,
        valores: &[(&str, &dyn ToSql)],
    ) -> Resultado<()> {
        self.actualizar(tabla, id, valores, " AND borrado = 0")
    }

    /// Como [`cambiar`](Self::cambiar), pero también sobre una fila borrada.
    pub fn escribir(
        &mut self,
        tabla: &'static str,
        id: Id,
        valores: &[(&str, &dyn ToSql)],
    ) -> Resultado<()> {
        self.actualizar(tabla, id, valores, "")
    }

    fn actualizar(
        &mut self,
        tabla: &'static str,
        id: Id,
        valores: &[(&str, &dyn ToSql)],
        condicion: &str,
    ) -> Resultado<()> {
        self.foto(tabla, id)?;
        let cambios: String = valores
            .iter()
            .enumerate()
            .map(|(i, (columna, _))| format!("{columna} = ?{}, ", i + 3))
            .collect();
        let consulta =
            format!("UPDATE {tabla} SET {cambios}actualizado_en = ?2 WHERE id = ?1{condicion}");
        let mut parametros: Vec<&dyn ToSql> = vec![&id, &self.ahora.utc];
        parametros.extend(valores.iter().map(|(_, valor)| *valor));
        let cambiadas = self
            .conexion
            .prepare_cached(&consulta)?
            .execute(parametros.as_slice())?;
        if cambiadas == 0 {
            return Err(Error::NoExiste);
        }
        Ok(())
    }

    pub fn insertar(
        &mut self,
        tabla: &'static str,
        id: Id,
        valores: &[(&str, &dyn ToSql)],
    ) -> Resultado<()> {
        self.foto(tabla, id)?;
        let columnas: String = valores.iter().map(|(c, _)| format!(", {c}")).collect();
        let lugares: String = (3..valores.len() + 3).map(|i| format!(", ?{i}")).collect();
        let consulta =
            format!("INSERT INTO {tabla} (id, actualizado_en{columnas}) VALUES (?1, ?2{lugares})");
        let mut parametros: Vec<&dyn ToSql> = vec![&id, &self.ahora.utc];
        parametros.extend(valores.iter().map(|(_, valor)| *valor));
        self.conexion
            .prepare_cached(&consulta)?
            .execute(parametros.as_slice())?;
        Ok(())
    }
}

fn leer_fila(conexion: &Connection, tabla: &str, id: Id) -> Resultado<Option<Fila>> {
    let mut consulta = conexion.prepare_cached(&format!("SELECT * FROM {tabla} WHERE id = ?1"))?;
    let columnas: Vec<String> = consulta.column_names().map(str::to_owned).collect();
    let mut filas = consulta.query([id])?;
    let Some(fila) = filas.next()? else {
        return Ok(None);
    };
    let valores = columnas
        .into_iter()
        .enumerate()
        .map(|(i, columna)| Ok((columna, fila.get(i)?)))
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(valores))
}

impl Foto {
    /// Lo que hay que devolver, según cómo está la fila ahora.
    fn por_devolver(&self, antes: &Fila, actual: &Fila) -> Fila {
        let vacia = Vec::new();
        let despues = self.despues.as_ref().unwrap_or(&vacia);
        let cambio = |columna: &str| valor(antes, columna) != valor(despues, columna);
        let toco_fecha = FECHA.iter().any(|columna| cambio(columna));
        antes
            .iter()
            .filter(|(columna, _)| columna != "id" && columna != "actualizado_en")
            .filter(|(columna, _)| {
                cambio(columna) || toco_fecha && FECHA.contains(&columna.as_str())
            })
            .filter_map(|(columna, de_antes)| {
                let (dejado, hoy) = (valor(despues, columna), valor(actual, columna));
                let escrito = dejado != hoy;
                if escrito && NOMBRES.contains(&columna.as_str()) {
                    return None;
                }
                let devuelto = match (dejado, hoy, de_antes) {
                    (Some(Value::Text(dejado)), Some(Value::Text(hoy)), Value::Text(de_antes))
                        if escrito && TEXTOS.contains(&columna.as_str()) =>
                    {
                        Value::Text(unir(dejado, hoy, de_antes))
                    }
                    _ => de_antes.clone(),
                };
                Some((columna.clone(), devuelto))
            })
            .collect()
    }

    /// Verdadero si después del cambio se siguió escribiendo su texto.
    fn devolver(&self, conexion: &Connection, ahora: &Momento) -> Resultado<bool> {
        let tabla = self.tabla;
        let (Some(antes), Some(actual)) = (&self.antes, leer_fila(conexion, tabla, self.id)?)
        else {
            conexion.execute(
                &format!("UPDATE {tabla} SET borrado = 1, actualizado_en = ?2 WHERE id = ?1"),
                (self.id, ahora.utc),
            )?;
            return Ok(false);
        };
        let despues = self.despues.as_ref();
        let escrito = despues.is_some_and(|d| valor(d, "texto") != valor(&actual, "texto"));
        let columnas = self.por_devolver(antes, &actual);
        if columnas.is_empty() {
            return Ok(escrito);
        }
        let cambios: String = columnas
            .iter()
            .enumerate()
            .map(|(i, (columna, _))| format!("{columna} = ?{}, ", i + 1))
            .collect();
        let total = columnas.len();
        let consulta = format!(
            "UPDATE {tabla} SET {cambios}actualizado_en = ?{} WHERE id = ?{}",
            total + 1,
            total + 2
        );
        // Al sincronizar gana lo más reciente: deshacer también es un cambio nuevo.
        let hora = conexion.query_row("SELECT ?1", [ahora.utc], |fila| fila.get::<_, Value>(0))?;
        let valores = columnas
            .into_iter()
            .map(|(_, valor)| valor)
            .chain([hora, Value::Text(self.id.to_string())]);
        conexion.execute(&consulta, params_from_iter(valores))?;
        Ok(escrito)
    }
}

fn valor<'a>(fila: &'a Fila, columna: &str) -> Option<&'a Value> {
    fila.iter().find(|(c, _)| c == columna).map(|(_, v)| v)
}

impl Almacen {
    /// Hace un cambio completo o ninguno, y dice cómo deshacerlo.
    pub(crate) fn anotar<T>(
        &mut self,
        ahora: &Momento,
        cambio: impl FnOnce(&mut Libreta) -> Resultado<T>,
    ) -> Resultado<(T, Deshacer)> {
        let tx = self.conexion.transaction()?;
        let mut libreta = Libreta::nueva(&tx, ahora);
        let valor = cambio(&mut libreta)?;
        let fotos = libreta.terminar()?;
        tx.commit()?;
        Ok((valor, Deshacer { fotos }))
    }

    /// Devuelve todo lo que tocó ese cambio a como estaba antes. Lo que se
    /// escribió después se conserva.
    pub fn deshacer(&mut self, cambio: &Deshacer, ahora: &Momento) -> Resultado<()> {
        let tx = self.conexion.transaction()?;
        let mut escritos = Vec::new();
        for foto in &cambio.fotos {
            if foto.devolver(&tx, ahora)? && foto.tabla == "elementos" {
                escritos.push(foto.id);
            }
        }
        for id in escritos {
            elementos::releer(&tx, id, ahora)?;
        }
        // Mientras tanto se pudo empezar otra.
        let vueltas: Vec<Id> = cambio.fotos.iter().map(|f| f.id).collect();
        elementos::respetar_tope(&tx, &vueltas, ahora)?;
        tx.commit()?;
        Ok(())
    }
}
