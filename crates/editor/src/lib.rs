//! Editor de notas en Markdown, con formato mientras se escribe.
//!
//! Slint no tiene un campo de texto con varios tamaños de letra. Aquí Rust
//! guarda el texto, mide cada letra y dice dónde va; Slint solo pinta. Un
//! `TextInput` invisible recibe el teclado, para que las tildes, el portapapeles
//! y el teclado de emojis funcionen como en cualquier otro campo.

pub mod analisis;
mod dibujo;
pub mod documento;
mod escala;
pub mod estilo;
mod hojas;
pub mod medida;
mod puente;
pub mod teclado;
pub mod vista;

pub use analisis::{Casilla, casillas};
pub use hojas::{Accion, Clic, Estado, Hojas, Titulo, Ventana, igualar};
