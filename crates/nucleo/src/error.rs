/// Los mensajes se muestran tal cual en la ventana.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Escribe un nombre")]
    TextoVacio,
    #[error("Eso ya no existe")]
    NoExiste,
    #[error("Ya tienes {0} en proceso. Termina o devuelve una")]
    Tope(u32),
    #[error("{0}")]
    Invalido(String),
    #[error("Estos datos son de una versión más nueva de Moon.")]
    DatosMasNuevos,
    #[error("No se pudo usar la base de datos: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl Error {
    pub(crate) fn invalido(texto: impl Into<String>) -> Self {
        Self::Invalido(texto.into())
    }
}

pub type Resultado<T> = Result<T, Error>;
