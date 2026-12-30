use slint::ComponentHandle;

use super::texto;
use crate::{DatosTareas, Seccion, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_llegar(Seccion::Tareas, |ventana, id| {
        ventana.global::<DatosTareas>().set_abierta(texto(id));
    });
}
