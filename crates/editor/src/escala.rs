//! Las cuentas del diseño a la escala de la pantalla.
//!
//! El navegador calcula en pixeles de la pantalla, no en puntos: a 125 % un
//! borde de 1 px mide 0,8 y la altura de la letra se redondea a 0,8. Aquí todo
//! está en puntos, así que se convierte, se redondea y se devuelve.

/// Pixeles de la pantalla por punto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Escala(pub f32);

/// Lo que se pierde al dividir y volver a multiplicar.
const HOLGURA: f32 = 0.004;

impl Escala {
    /// El pixel entero más cercano.
    pub fn redondo(self, valor: f32) -> f32 {
        (valor * self.0 + 0.5 + HOLGURA).floor() / self.0
    }

    pub fn hacia_abajo(self, valor: f32) -> f32 {
        (valor * self.0 + HOLGURA).floor() / self.0
    }

    /// Las distancias se guardan en 1/64 de pixel.
    pub fn ajustado(self, valor: f32) -> f32 {
        (valor * self.0 * 64.0 + 0.01).floor() / 64.0 / self.0
    }

    /// El grueso de un borde: pixeles enteros, y al menos uno.
    pub fn borde(self, grueso: f32) -> f32 {
        (grueso * self.0 + HOLGURA).floor().max(1.0) / self.0
    }
}
