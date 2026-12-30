//! Lo que pasa una sola vez y no debe repetirse al volver a abrir la app.

use rusqlite::params;

use crate::{Almacen, Id, Momento, Resultado};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaVez {
    /// Avisar que, al esconderse, Moon sigue activa.
    Escondida,
    /// Arrancar con Windows. Si la persona lo quita, no se vuelve a poner.
    Inicio,
}

impl UnaVez {
    fn clave(self) -> &'static str {
        match self {
            Self::Escondida => "escondida",
            Self::Inicio => "inicio",
        }
    }

    fn id(self) -> Id {
        Id::de_clave(&format!("una-vez/{}", self.clave()))
    }
}

impl Almacen {
    pub fn ya_paso(&self, que: UnaVez) -> Resultado<bool> {
        let paso = self
            .conexion
            .prepare_cached("SELECT EXISTS (SELECT 1 FROM una_vez WHERE id = ?1 AND borrado = 0)")?
            .query_row([que.id()], |fila| fila.get(0))?;
        Ok(paso)
    }

    /// Lo anota y dice si es la primera vez.
    pub fn primera_vez(&mut self, que: UnaVez, ahora: &Momento) -> Resultado<bool> {
        let nuevas = self.conexion.execute(
            "INSERT OR IGNORE INTO una_vez (id, que, actualizado_en) VALUES (?1, ?2, ?3)",
            params![que.id(), que.clave(), ahora.utc],
        )?;
        Ok(nuevas == 1)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_es_la_primera_vez_una_vez() {
        let mut almacen = Almacen::en_memoria().unwrap();
        let ahora = Momento::ahora();
        assert!(!almacen.ya_paso(UnaVez::Inicio).unwrap());
        assert!(almacen.primera_vez(UnaVez::Inicio, &ahora).unwrap());
        assert!(almacen.ya_paso(UnaVez::Inicio).unwrap());
        assert!(!almacen.primera_vez(UnaVez::Inicio, &ahora).unwrap());
        assert!(!almacen.ya_paso(UnaVez::Escondida).unwrap());
    }
}
