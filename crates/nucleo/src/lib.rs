//! Datos, reglas y almacenamiento de Moon. No conoce la interfaz.
//!
//! Cada área vive en su carpeta con sus tipos, sus reglas y su parte de
//! [`Almacen`]. Las reglas son funciones puras; quien llama aporta el
//! [`Momento`], así las pruebas no dependen del reloj.
//!
//! Todo cambio que la ventana ofrece deshacer devuelve un [`Deshacer`].

mod almacen;
mod anteriores;
mod deshacer;
mod error;
mod id;
mod momento;
mod texto;
mod unir;

pub mod ajustes;
pub mod bloqueo;
pub mod carpetas;
pub mod elementos;
pub mod pomodoro;
pub mod proyectos;
pub mod rutinas;
pub mod uso;

pub use ajustes::Ajustes;
pub use almacen::Almacen;
pub use bloqueo::Bloqueo;
pub use carpetas::Carpeta;
pub use deshacer::Deshacer;
pub use elementos::{Detalles, Elemento, EnProceso, Estado, Fecha, Friccion};
pub use error::{Error, Resultado};
pub use id::Id;
pub use momento::Momento;
pub use pomodoro::Pomodoro;
pub use proyectos::Proyecto;
pub use rutinas::{DiasSemana, Repeticion, Rutina};
pub use texto::plegar;
