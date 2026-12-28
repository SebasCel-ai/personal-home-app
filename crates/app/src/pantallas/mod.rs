//! Un módulo por pantalla, con el mismo nombre que su archivo `.slint`.

mod ajustes;
mod habitos;
mod hoy;
mod notas;
#[cfg(test)]
mod recorrido;

use slint::{ModelRc, VecModel};

use crate::{VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    // Primero Notas: guarda lo escrito y cambia tareas antes de que otros lean.
    notas::conectar(ctx, ventana);
    hoy::conectar(ctx, ventana);
    habitos::conectar(ctx, ventana);
    ajustes::conectar(ctx, ventana);

    let ctx = ctx.clone();
    ventana.on_seccion_cambiada(move || ctx.refrescar());
}

/// Convierte un iterador en un modelo de Slint.
fn modelo<T: Clone + 'static>(filas: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(filas))
}
