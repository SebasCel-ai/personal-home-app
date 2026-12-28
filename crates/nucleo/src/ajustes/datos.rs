use std::path::Path;

use chrono::{NaiveDate, NaiveTime};
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use super::{Ajustes, Cambio, Pendiente, SITIO_FIJO, reglas};
use crate::{Almacen, Error, Id, Momento, Resultado};

/// Los ajustes que valen hoy según el reloj del equipo.
pub(crate) fn leer(conexion: &Connection) -> Resultado<Ajustes> {
    vigentes(conexion, Momento::ahora().dia)
}

/// Lo guardado más los pendientes cuya fecha ya llegó.
fn vigentes(conexion: &Connection, dia: NaiveDate) -> Resultado<Ajustes> {
    let mut ajustes = guardados(conexion)?;
    for pendiente in pendientes(conexion)? {
        if pendiente.desde <= dia {
            pendiente.cambio.aplicar(&mut ajustes);
        }
    }
    // Por si se quitó con una versión que lo dejaba.
    if !reglas::cubre(&ajustes.sitios_bloqueados, SITIO_FIJO) {
        ajustes.sitios_bloqueados.insert(0, SITIO_FIJO.into());
    }
    Ok(ajustes)
}

fn guardados(conexion: &Connection) -> Resultado<Ajustes> {
    let lista = |texto: String| texto.lines().map(str::to_owned).collect();
    let guardados = conexion
        .prepare_cached("SELECT * FROM ajustes WHERE borrado = 0")?
        .query_row([], |fila| {
            Ok(Ajustes {
                letra: fila.get("letra")?,
                minutos_enfoque: fila.get("minutos_enfoque")?,
                minutos_descanso: fila.get("minutos_descanso")?,
                cerrar_desde: fila.get("cerrar_desde")?,
                minutos_instagram: fila.get("minutos_instagram")?,
                sitios_bloqueados: lista(fila.get("sitios_bloqueados")?),
                sitios_tras_cierre: lista(fila.get("sitios_tras_cierre")?),
            })
        })
        .optional()?;
    Ok(guardados.unwrap_or_default())
}

fn escribir(conexion: &Connection, ajustes: &Ajustes, ahora: &Momento) -> Resultado<()> {
    conexion.execute(
        "INSERT OR REPLACE INTO ajustes (id, letra, minutos_enfoque, minutos_descanso,
            cerrar_desde, minutos_instagram, sitios_bloqueados, sitios_tras_cierre,
            actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            Id::de_clave("ajustes"),
            ajustes.letra,
            ajustes.minutos_enfoque,
            ajustes.minutos_descanso,
            ajustes.cerrar_desde,
            ajustes.minutos_instagram,
            ajustes.sitios_bloqueados.join("\n"),
            ajustes.sitios_tras_cierre.join("\n"),
            ahora.utc,
        ],
    )?;
    Ok(())
}

fn pendientes(conexion: &Connection) -> Resultado<Vec<Pendiente>> {
    let pendientes = conexion
        .prepare_cached(
            "SELECT id, tipo, valor, desde FROM ajustes_pendientes WHERE borrado = 0
             ORDER BY desde, tipo, valor",
        )?
        .query_map([], |fila| {
            Ok(Pendiente {
                id: fila.get(0)?,
                cambio: cambio_de(fila)?,
                desde: fila.get(3)?,
            })
        })?
        .collect::<Result<Vec<Pendiente>, _>>()?;
    let fijo = Cambio::QuitarBloqueado(SITIO_FIJO.into());
    Ok(pendientes
        .into_iter()
        .filter(|p| p.cambio != fijo)
        .collect())
}

fn cambio_de(fila: &Row) -> rusqlite::Result<Cambio> {
    let invalido = |error| rusqlite::Error::FromSqlConversionFailure(2, Type::Text, error);
    let valor: String = fila.get(2)?;
    Ok(match fila.get::<_, String>(1)?.as_str() {
        "instagram" => {
            Cambio::MinutosInstagram(valor.parse().map_err(|e| invalido(Box::new(e) as _))?)
        }
        "cierre" => Cambio::CerrarDesde(
            valor
                .parse::<NaiveTime>()
                .map_err(|e| invalido(Box::new(e) as _))?,
        ),
        "bloqueado" => Cambio::QuitarBloqueado(valor),
        _ => Cambio::QuitarTrasCierre(valor),
    })
}

/// El tipo y el valor con que se guarda. Hay un solo pendiente de minutos y uno
/// de hora; de sitios, uno por sitio.
fn columnas(cambio: &Cambio) -> (&'static str, String, Id) {
    let (tipo, valor, sitio) = match cambio {
        Cambio::MinutosInstagram(minutos) => ("instagram", minutos.to_string(), ""),
        Cambio::CerrarDesde(hora) => ("cierre", hora.to_string(), ""),
        Cambio::QuitarBloqueado(sitio) => ("bloqueado", sitio.clone(), sitio.as_str()),
        Cambio::QuitarTrasCierre(sitio) => ("tras_cierre", sitio.clone(), sitio.as_str()),
    };
    let id = Id::de_clave(&format!("pendiente:{tipo}:{sitio}"));
    (tipo, valor, id)
}

fn dejar_pendiente(
    conexion: &Connection,
    cambio: &Cambio,
    desde: NaiveDate,
    ahora: &Momento,
) -> Resultado<()> {
    let (tipo, valor, id) = columnas(cambio);
    conexion.execute(
        "INSERT OR REPLACE INTO ajustes_pendientes (id, tipo, valor, desde, actualizado_en)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, tipo, valor, desde, ahora.utc],
    )?;
    Ok(())
}

fn descartar(conexion: &Connection, id: Id, ahora: &Momento) -> Resultado<bool> {
    let cambiados = conexion.execute(
        "UPDATE ajustes_pendientes SET borrado = 1, actualizado_en = ?2
         WHERE id = ?1 AND borrado = 0",
        params![id, ahora.utc],
    )?;
    Ok(cambiados > 0)
}

fn ultimo_dia(conexion: &Connection) -> Resultado<Option<NaiveDate>> {
    let dia = conexion
        .prepare_cached("SELECT dia FROM ajustes_ultimo_dia WHERE borrado = 0")?
        .query_row([], |fila| fila.get(0))
        .optional()?;
    Ok(dia)
}

fn anotar_dia(conexion: &Connection, ahora: &Momento) -> Resultado<()> {
    if ultimo_dia(conexion)?.is_none_or(|visto| visto < ahora.dia) {
        conexion.execute(
            "INSERT OR REPLACE INTO ajustes_ultimo_dia (id, dia, actualizado_en)
             VALUES (?1, ?2, ?3)",
            params![Id::de_clave("ajustes:ultimo_dia"), ahora.dia, ahora.utc],
        )?;
    }
    Ok(())
}

impl Almacen {
    /// Los ajustes vigentes hoy según el reloj del equipo. Es lo que debe usar
    /// el resto de la app: los cambios pendientes solo cuentan desde su fecha.
    pub fn ajustes(&self) -> Resultado<Ajustes> {
        leer(&self.conexion)
    }

    /// Igual que [`ajustes`](Self::ajustes), para un día dado.
    pub fn ajustes_vigentes(&self, dia: NaiveDate) -> Resultado<Ajustes> {
        vigentes(&self.conexion, dia)
    }

    /// Lo que se aflojó y todavía no vale.
    pub fn ajustes_pendientes(&self, dia: NaiveDate) -> Resultado<Vec<Pendiente>> {
        let mut pendientes = pendientes(&self.conexion)?;
        pendientes.retain(|p| p.desde > dia);
        Ok(pendientes)
    }

    /// Guarda los ajustes pedidos. Lo que endurece un bloqueo vale ya; lo que
    /// lo afloja queda pendiente hasta el día siguiente. Lo que llega igual a lo
    /// vigente no toca su pendiente: para quitarlo está
    /// [`cancelar_pendiente`](Self::cancelar_pendiente).
    pub fn guardar_ajustes(&mut self, pedidos: &Ajustes, ahora: &Momento) -> Resultado<()> {
        pedidos.validar()?;
        let tx = self.conexion.transaction()?;
        anotar_dia(&tx, ahora)?;
        let vigentes = vigentes(&tx, ahora.dia)?;
        let (ya, despues) = reglas::repartir(&vigentes, pedidos);
        escribir(&tx, &ya, ahora)?;

        for pendiente in pendientes(&tx)? {
            let sobra = match &pendiente.cambio {
                // Ya quedó incluido en lo que se acaba de escribir.
                _ if pendiente.desde <= ahora.dia => true,
                // Endurecer reemplaza lo que se había aflojado.
                Cambio::MinutosInstagram(_) => ya.minutos_instagram != vigentes.minutos_instagram,
                Cambio::CerrarDesde(_) => ya.cerrar_desde != vigentes.cerrar_desde,
                Cambio::QuitarBloqueado(sitio) => !ya.sitios_bloqueados.contains(sitio),
                Cambio::QuitarTrasCierre(sitio) => !ya.sitios_tras_cierre.contains(sitio),
            };
            if sobra {
                descartar(&tx, pendiente.id, ahora)?;
            }
        }
        let desde = reglas::primer_dia(ahora.dia, ultimo_dia(&tx)?);
        for cambio in &despues {
            dejar_pendiente(&tx, cambio, desde, ahora)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn cancelar_pendiente(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        if !descartar(&self.conexion, id, ahora)? {
            return Err(Error::NoExiste);
        }
        Ok(())
    }

    /// Recuerda el día más avanzado que se ha visto. Hay que llamarla mientras
    /// la app está abierta, para que atrasar el reloj no adelante un cambio.
    pub fn anotar_dia_visto(&mut self, ahora: &Momento) -> Resultado<()> {
        anotar_dia(&self.conexion, ahora)
    }

    /// Guarda una copia completa y consistente de la base en un archivo nuevo.
    pub fn copiar_en(&self, destino: &Path) -> Resultado<()> {
        if destino.exists() {
            return Err(Error::AjusteInvalido(
                "Ya hay un archivo con ese nombre.".into(),
            ));
        }
        let destino = destino
            .to_str()
            .ok_or_else(|| Error::AjusteInvalido("Esa ruta no se puede usar.".into()))?;
        self.conexion.execute("VACUUM INTO ?1", [destino])?;
        Ok(())
    }
}
