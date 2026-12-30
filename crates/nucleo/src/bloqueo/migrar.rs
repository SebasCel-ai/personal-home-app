//! Trae los bloqueos de los ajustes de antes, que eran listas de texto.

use rusqlite::{Connection, OptionalExtension, params};

use super::{FIJOS, INSTAGRAM, reglas::cubre};
use crate::{Id, Resultado};

/// Los sitios que solo se abrían al cerrar el día quedan bloqueados siempre: el
/// cierre ya no existe. Una espera por aflojar Instagram se pierde.
pub(super) fn desde_ajustes(conexion: &Connection) -> Resultado<()> {
    let guardados: Option<(String, String, u32, String)> = conexion
        .query_row(
            "SELECT sitios_bloqueados, sitios_tras_cierre, minutos_instagram, actualizado_en
             FROM ajustes WHERE borrado = 0",
            [],
            |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?, fila.get(3)?)),
        )
        .optional()?;
    let Some((bloqueados, tras_cierre, minutos, actualizado_en)) = guardados else {
        return Ok(());
    };
    for sitio in bloqueados.lines().chain(tras_cierre.lines()) {
        let ya = FIJOS.iter().any(|(_, fijo)| cubre(fijo, sitio)) || cubre(INSTAGRAM, sitio);
        if ya {
            continue;
        }
        conexion.execute(
            "INSERT OR IGNORE INTO sitios_bloqueados (id, dominio, se_quita, creado_en,
                actualizado_en)
             VALUES (?1, ?2, (SELECT desde FROM ajustes_pendientes
                WHERE tipo = 'bloqueado' AND valor = ?2 AND borrado = 0), ?3, ?3)",
            params![
                Id::de_clave(&format!("bloqueado:{sitio}")),
                sitio,
                actualizado_en
            ],
        )?;
    }
    conexion.execute(
        "INSERT INTO instagram (id, minutos, abre, actualizado_en) VALUES (?1, ?2, 19, ?3)",
        params![
            Id::de_clave("instagram"),
            (minutos / 5 * 5).clamp(5, 30),
            actualizado_en
        ],
    )?;
    Ok(())
}
