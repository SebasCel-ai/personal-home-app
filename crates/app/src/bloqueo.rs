//! Une la base de datos con `guardian`: qué bloquear y qué tiempo guardar.

use std::cell::RefCell;

use guardian::{Bloqueador, Inactivo, Politica};

use crate::contexto::Contexto;

/// Aplica la política en cada refresco. Pendiente: usar un bloqueador real y
/// guardar lo que mida `guardian::Medidor`.
pub fn conectar(ctx: &Contexto) {
    let bloqueador = RefCell::new(Inactivo);
    let avisos = ctx.clone();
    ctx.al_refrescar(move |_, almacen, ahora| {
        let politica = Politica::para(&almacen.ajustes()?, &almacen.registro_de_hoy(ahora)?);
        if let Err(error) = bloqueador.borrow_mut().aplicar(&politica) {
            avisos.mostrar_error(error);
        }
        Ok(())
    });
}
