use std::{collections::HashSet, path::Path, time::Duration};

use chrono::Utc;
use rusqlite::{Connection, TransactionBehavior};

use crate::{
    Error, Resultado, ajustes, anteriores, bloqueo, carpetas, elementos, pomodoro, proyectos,
    rutinas,
};

/// Un cambio de esquema. Ya publicado, no se edita: se agrega otro.
///
/// El nombre es `area/numero_descripcion`. Cada área lleva su propia lista,
/// así dos ramas pueden agregar migraciones sin chocar.
pub(crate) struct Migracion {
    pub nombre: &'static str,
    pub sql: &'static str,
    /// Lo que no cabe en SQL. Va después y solo usa consultas propias: el resto
    /// del código puede esperar columnas que aún no existen.
    pub paso: Option<fn(&Connection) -> Resultado<()>>,
}

impl Migracion {
    pub const fn sql(nombre: &'static str, sql: &'static str) -> Self {
        Self {
            nombre,
            sql,
            paso: None,
        }
    }
}

const AREAS: [&[Migracion]; 8] = [
    anteriores::MIGRACIONES,
    ajustes::MIGRACIONES,
    bloqueo::MIGRACIONES,
    rutinas::MIGRACIONES,
    pomodoro::MIGRACIONES,
    proyectos::MIGRACIONES,
    carpetas::MIGRACIONES,
    elementos::MIGRACIONES,
];

/// La base de datos. Cada área agrega sus operaciones en su `datos.rs`.
pub struct Almacen {
    pub(crate) conexion: Connection,
}

impl Almacen {
    pub fn abrir(ruta: &Path) -> Resultado<Self> {
        let conexion = Connection::open(ruta)?;
        conexion.pragma_update(None, "journal_mode", "WAL")?;
        Self::preparar(conexion)
    }

    pub fn en_memoria() -> Resultado<Self> {
        Self::preparar(Connection::open_in_memory()?)
    }

    /// Junta en el archivo lo que SQLite deja aparte, en `-wal`. Si el programa
    /// termina sin esto no se pierde nada, pero una copia del archivo solo
    /// quedaría incompleta.
    pub fn cerrar(self) -> Resultado<()> {
        Ok(self.conexion.close().map_err(|(_, error)| error)?)
    }

    fn preparar(mut conexion: Connection) -> Resultado<Self> {
        // La ventana espera mientras tanto: mejor avisar pronto que congelarse.
        conexion.busy_timeout(Duration::from_secs(1))?;
        // Toda escritura lee antes de guardar: se reserva el turno al empezar.
        conexion.set_transaction_behavior(TransactionBehavior::Immediate);
        migrar(&mut conexion)?;
        Ok(Self { conexion })
    }
}

fn migrar(conexion: &mut Connection) -> Resultado<()> {
    let tx = conexion.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS migraciones (
            nombre TEXT PRIMARY KEY NOT NULL,
            aplicada_en TEXT NOT NULL
        )",
    )?;
    let mut aplicadas: HashSet<String> = tx
        .prepare("SELECT nombre FROM migraciones")?
        .query_map([], |fila| fila.get(0))?
        .collect::<Result<_, _>>()?;
    let mut cambio = false;
    for migracion in AREAS.into_iter().flatten() {
        if !aplicadas.remove(migracion.nombre) {
            tx.execute_batch(migracion.sql)?;
            if let Some(paso) = migracion.paso {
                paso(&tx)?;
            }
            cambio = true;
            tx.execute(
                "INSERT INTO migraciones (nombre, aplicada_en) VALUES (?1, ?2)",
                (migracion.nombre, Utc::now()),
            )?;
        }
    }
    if !aplicadas.is_empty() {
        return Err(Error::DatosMasNuevos);
    }
    if cambio {
        elementos::reparar(&tx)?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn migrar_dos_veces_no_repite_nada() {
        let mut almacen = Almacen::en_memoria().unwrap();
        migrar(&mut almacen.conexion).unwrap();
        let total: usize = AREAS.iter().map(|area| area.len()).sum();
        let guardadas: i64 = almacen
            .conexion
            .query_row("SELECT count(*) FROM migraciones", [], |f| f.get(0))
            .unwrap();
        assert_eq!(guardadas, total as i64);
    }

    #[test]
    fn al_cerrar_todo_queda_en_un_solo_archivo() {
        let carpeta = std::env::temp_dir().join(format!("moon-cierre-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let (ruta, aparte) = (carpeta.join("moon.db"), carpeta.join("moon.db-wal"));
        let almacen = Almacen::abrir(&ruta).unwrap();
        assert!(aparte.metadata().unwrap().len() > 0);
        almacen.cerrar().unwrap();
        assert!(!aparte.exists());

        let copia = carpeta.join("copia.db");
        std::fs::copy(&ruta, &copia).unwrap();
        let guardadas: i64 = Connection::open(&copia)
            .unwrap()
            .query_row("SELECT count(*) FROM migraciones", [], |f| f.get(0))
            .unwrap();
        assert!(guardadas > 0);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn rechaza_datos_de_una_version_mas_nueva() {
        let mut almacen = Almacen::en_memoria().unwrap();
        almacen
            .conexion
            .execute("INSERT INTO migraciones VALUES ('futuro/0001', '')", [])
            .unwrap();
        assert!(matches!(
            migrar(&mut almacen.conexion),
            Err(Error::DatosMasNuevos)
        ));
    }

    #[test]
    fn toda_tabla_esta_lista_para_sincronizar() {
        let almacen = Almacen::en_memoria().unwrap();
        let tablas: Vec<String> = almacen
            .conexion
            .prepare(
                "SELECT name FROM sqlite_master WHERE type = 'table'
                 AND name <> 'migraciones' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |f| f.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(!tablas.is_empty());
        for tabla in tablas {
            let comunes: i64 = almacen
                .conexion
                .query_row(
                    "SELECT count(*) FROM pragma_table_info(?1)
                     WHERE name IN ('id', 'actualizado_en', 'borrado')",
                    [&tabla],
                    |f| f.get(0),
                )
                .unwrap();
            assert_eq!(comunes, 3, "faltan columnas comunes en {tabla}");
        }
    }
}
