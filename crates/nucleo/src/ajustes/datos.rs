use rusqlite::{Connection, OptionalExtension, params};

use super::Ajustes;
use crate::{Almacen, Id, Momento, Resultado};

pub(crate) fn leer(conexion: &Connection) -> Resultado<Ajustes> {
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

impl Almacen {
    pub fn ajustes(&self) -> Resultado<Ajustes> {
        leer(&self.conexion)
    }

    pub fn guardar_ajustes(&mut self, ajustes: &Ajustes, ahora: &Momento) -> Resultado<()> {
        ajustes.validar()?;
        self.conexion.execute(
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
}
