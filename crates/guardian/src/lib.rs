//! Bloquea sitios y mide el tiempo por dominio.
//!
//! Un hilo mira las ventanas del navegador que están a la vista y lee su barra
//! de direcciones con UI Automation. No necesita administrador ni cambia nada
//! del sistema o del navegador. De ahí solo salen el dominio y los segundos.
//! La tapa deja libres las barras del navegador, también las que se deslizan.
//! Al tapar un sitio pausa lo que suene en ese navegador.
//!
//! Aquí no se guarda en la base de datos ni se dibuja: de eso se encarga la app.

mod barras;
mod cobertura;
mod direccion;
mod medicion;
mod memoria;
mod navegador;
mod politica;
mod sonido;
mod ventana;
mod vigia;
mod vigilada;

pub use barras::Huecos;
pub use cobertura::Cobertura;
pub use medicion::Uso;
pub use politica::{Motivo, Politica};
pub use ventana::{Area, Ventana, animaciones_activas};
pub use vigia::{Cubierta, Estado, Guardian};
