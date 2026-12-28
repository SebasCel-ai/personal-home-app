//! Bloquea sitios y mide el tiempo por dominio.
//!
//! Un hilo mira qué ventana está al frente y, si es un navegador, lee su barra
//! de direcciones con UI Automation. No necesita administrador ni cambia nada
//! del sistema o del navegador. De ahí solo salen el dominio y los segundos.
//!
//! Aquí no se guarda en la base de datos ni se dibuja: de eso se encarga la app.

mod direccion;
mod medicion;
mod memoria;
mod navegador;
mod politica;
pub mod ventana;
mod vigia;

pub use medicion::Uso;
pub use politica::{Motivo, Politica};
pub use ventana::{Area, Ventana};
pub use vigia::{Cubierta, Estado, Guardian, Salud};
