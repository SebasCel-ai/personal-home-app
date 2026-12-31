//! Una pantalla por módulo. Cada una registra sus datos y sus acciones.

mod ajustes;
mod home;
mod notas;
mod notas_filas;
mod notas_lista;
#[cfg(test)]
mod notas_pruebas;
mod notas_subtareas;
mod pomodoro;
mod proyectos;
mod rutinas;
pub mod rutinas_frase;
mod rutinas_repetir;
mod tareas;
mod tareas_ficha;
mod tareas_filtros;
mod tareas_nueva;
mod tareas_plano;
#[cfg(test)]
mod tareas_pruebas;
mod tareas_selector;
mod tareas_tablero;
#[cfg(test)]
mod tareas_tablero_pruebas;
mod tareas_tarjeta;

pub use tareas_selector::repetir_toque;

use nucleo::Id;
use slint::SharedString;

use crate::{VentanaPrincipal, contexto::Contexto, papeles::Papeles};

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let papeles = Papeles::conectar(ctx, ventana);
    crate::trama::conectar(ventana);
    home::conectar(ctx, ventana, &papeles);
    pomodoro::conectar(ctx, ventana);
    let selectores = tareas_selector::conectar(ctx, ventana);
    tareas::conectar(ctx, ventana, &selectores);
    notas::conectar(ctx, ventana, &papeles, &selectores);
    proyectos::conectar(ctx, ventana);
    rutinas::conectar(ctx, ventana);
    ajustes::conectar(ctx, ventana);
}

/// El id como lo recibe Slint: vacío si no hay.
fn texto(id: Option<Id>) -> SharedString {
    id.map(|id| id.to_string()).unwrap_or_default().into()
}
