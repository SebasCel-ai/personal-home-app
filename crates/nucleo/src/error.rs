/// Los mensajes se muestran tal cual en la ventana.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Hoy ya tiene 3 tareas. Termina o mueve una antes de sumar otra.")]
    HoyLleno,
    #[error("Escribe un nombre.")]
    TextoVacio,
    #[error("Eso ya no existe.")]
    NoExiste,
    #[error("Todavía no se puede cerrar el día.")]
    AunNoSePuedeCerrar,
    #[error("El día ya está cerrado.")]
    DiaYaCerrado,
    #[error("{0}")]
    AjusteInvalido(String),
    #[error("Estos datos son de una versión más nueva de Quiet Home.")]
    DatosMasNuevos,
    #[error("No se pudo usar la base de datos: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub type Resultado<T> = Result<T, Error>;
