//! Interfaz para bloquear sitios y medir el tiempo por dominio.
//!
//! Todavía no bloquea nada: [`Inactivo`] cumple los contratos sin hacer nada.
//! Aquí no se guarda en la base de datos; de eso se encarga la app.

mod politica;

pub use politica::Politica;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Falta permiso de Windows para bloquear sitios.")]
    SinPermiso,
    #[error("No se pudo aplicar el bloqueo: {0}")]
    Sistema(#[from] std::io::Error),
}

pub type Resultado<T> = Result<T, Error>;

/// Aplica en el equipo lo que dice la política.
pub trait Bloqueador {
    /// Reemplaza la política anterior. Repetirla con la misma no cambia nada.
    fn aplicar(&mut self, politica: &Politica) -> Resultado<()>;
}

/// Tiempo de uso de un dominio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uso {
    pub dominio: String,
    pub segundos: u32,
}

/// Mide qué sitios se usan. Solo entrega dominio y tiempo, nunca la dirección.
pub trait Medidor {
    /// Lo medido desde la última llamada.
    fn tomar(&mut self) -> Resultado<Vec<Uso>>;
}

/// No bloquea ni mide.
#[derive(Debug, Default)]
pub struct Inactivo;

impl Bloqueador for Inactivo {
    fn aplicar(&mut self, _politica: &Politica) -> Resultado<()> {
        Ok(())
    }
}

impl Medidor for Inactivo {
    fn tomar(&mut self) -> Resultado<Vec<Uso>> {
        Ok(Vec::new())
    }
}
