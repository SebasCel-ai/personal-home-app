use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    ABRE_INSTAGRAM, Bloqueo, DIAS_PARA_AFLOJAR, INSTAGRAM, Instagram, MINUTOS_INSTAGRAM, Sitio,
    reglas,
};
use crate::{Almacen, Deshacer, Error, Id, Momento, Resultado};

fn leer(conexion: &Connection, dia: NaiveDate) -> Resultado<Bloqueo> {
    let sitios = conexion
        .prepare_cached(
            "SELECT dominio, se_quita FROM sitios_bloqueados
             WHERE borrado = 0 AND (se_quita IS NULL OR se_quita > ?1) ORDER BY creado_en, rowid",
        )?
        .query_map([dia], |fila| {
            Ok(Sitio {
                dominio: fila.get(0)?,
                se_quita: fila.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let instagram = conexion
        .prepare_cached("SELECT minutos, abre, aflojar_desde FROM instagram WHERE borrado = 0")?
        .query_row([], |fila| {
            Ok(Instagram {
                minutos: fila.get(0)?,
                abre: fila.get(1)?,
                aflojar_desde: fila.get(2)?,
            })
        })
        .optional()?
        .unwrap_or_default();
    Ok(Bloqueo { sitios, instagram })
}

fn ultimo_dia(conexion: &Connection) -> Resultado<Option<NaiveDate>> {
    let dia = conexion
        .prepare_cached("SELECT dia FROM ajustes_ultimo_dia WHERE borrado = 0")?
        .query_row([], |fila| fila.get(0))
        .optional()?;
    Ok(dia)
}

fn id_de(dominio: &str) -> Id {
    Id::de_clave(&format!("bloqueado:{dominio}"))
}

impl Almacen {
    /// Lo que vale ese día.
    pub fn bloqueo(&self, dia: NaiveDate) -> Resultado<Bloqueo> {
        leer(&self.conexion, dia)
    }

    /// Bloquea un sitio desde ya. Acepta una dirección pegada; devuelve el dominio.
    pub fn bloquear_sitio(
        &mut self,
        direccion: &str,
        ahora: &Momento,
    ) -> Resultado<(String, Deshacer)> {
        let dominio = reglas::dominio_de(direccion)
            .ok_or_else(|| Error::invalido("Escribe la dirección, como x.com"))?;
        if reglas::cubre(INSTAGRAM, reglas::sin_acortar(&dominio)) {
            return Err(Error::invalido("Instagram se ajusta aquí abajo"));
        }
        if self.bloqueo(ahora.dia)?.bloquea(&dominio) {
            return Err(Error::invalido("Ya está bloqueado"));
        }
        self.anotar(ahora, |l| {
            // Pudo estar antes: vuelve al final de la lista.
            let id = id_de(&dominio);
            l.foto("sitios_bloqueados", id)?;
            l.conexion.execute(
                "INSERT INTO sitios_bloqueados (id, dominio, creado_en, actualizado_en)
                 VALUES (?1, ?2, ?3, ?3)
                 ON CONFLICT (dominio) DO UPDATE SET se_quita = NULL, borrado = 0,
                    creado_en = excluded.creado_en, actualizado_en = excluded.actualizado_en",
                params![id, dominio, ahora.utc],
            )?;
            Ok(dominio)
        })
    }

    /// Deja de bloquear un sitio desde mañana o, si ya se estaba quitando, lo
    /// sigue bloqueando. Los fijos no se pueden quitar.
    pub fn alternar_sitio(&mut self, dominio: &str, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let bloqueo = leer(l.conexion, ahora.dia)?;
            let sitio = bloqueo.sitios.iter().find(|s| s.dominio == dominio);
            let se_quita = match sitio.ok_or(Error::NoExiste)?.se_quita {
                Some(_) => None,
                None => {
                    let hoy = reglas::dia_firme(ahora.dia, ultimo_dia(l.conexion)?);
                    Some(reglas::dentro_de(hoy, 1))
                }
            };
            let valores: [(&str, &dyn rusqlite::ToSql); 1] = [("se_quita", &se_quita)];
            l.cambiar("sitios_bloqueados", id_de(dominio), &valores)
        })
    }

    /// Bajar los minutos o abrir más tarde se puede siempre. Lo contrario, una
    /// vez cada dos semanas.
    pub fn cambiar_instagram(&mut self, minutos: u32, abre: u32, ahora: &Momento) -> Resultado<()> {
        if !MINUTOS_INSTAGRAM.contains(&minutos)
            || !minutos.is_multiple_of(5)
            || !ABRE_INSTAGRAM.contains(&abre)
        {
            return Err(Error::invalido("Ese valor no se puede usar"));
        }
        let tx = self.conexion.transaction()?;
        let vigente = leer(&tx, ahora.dia)?.instagram;
        let mut aflojar_desde = vigente.aflojar_desde;
        if minutos > vigente.minutos || abre < vigente.abre {
            if !vigente.se_puede_aflojar(ahora.dia) {
                return Err(Error::invalido("Todavía no puedes subirlo"));
            }
            let hoy = reglas::dia_firme(ahora.dia, ultimo_dia(&tx)?);
            aflojar_desde = Some(reglas::dentro_de(hoy, DIAS_PARA_AFLOJAR));
        }
        tx.execute(
            "INSERT OR REPLACE INTO instagram (id, minutos, abre, aflojar_desde, actualizado_en)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                Id::de_clave("instagram"),
                minutos,
                abre,
                aflojar_desde,
                ahora.utc
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Recuerda el día más avanzado que se ha visto. Hay que llamarla mientras
    /// la app está abierta, para que atrasar el reloj no acorte una espera.
    pub fn anotar_dia_visto(&mut self, ahora: &Momento) -> Resultado<()> {
        if ultimo_dia(&self.conexion)?.is_none_or(|visto| visto < ahora.dia) {
            self.conexion.execute(
                "INSERT OR REPLACE INTO ajustes_ultimo_dia (id, dia, actualizado_en)
                 VALUES (?1, ?2, ?3)",
                params![Id::de_clave("ajustes:ultimo_dia"), ahora.dia, ahora.utc],
            )?;
        }
        Ok(())
    }
}
