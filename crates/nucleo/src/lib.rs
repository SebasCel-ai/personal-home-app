//! Datos, reglas y almacenamiento de Quiet Home. No conoce la interfaz.
//!
//! Cada área vive en su carpeta con sus tipos, sus reglas y su parte de
//! [`Almacen`]. Las reglas son funciones puras; quien llama aporta el
//! [`Momento`], así las pruebas no dependen del reloj.

mod almacen;
mod error;
mod id;
mod momento;

pub mod ajustes;
pub mod dia;
pub mod habitos;
pub mod notas;
pub mod sitios;
pub mod tareas;

pub use ajustes::{Ajustes, Letra};
pub use almacen::Almacen;
pub use dia::RegistroDia;
pub use error::{Error, Resultado};
pub use habitos::{DiasSemana, Habito};
pub use id::Id;
pub use momento::Momento;
pub use notas::{Nota, ResumenNota};
pub use sitios::RegistroSitio;
pub use tareas::{Columna, DetallesTarea, Tarea};
