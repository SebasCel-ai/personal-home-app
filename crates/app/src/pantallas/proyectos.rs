use slint::ComponentHandle;

use super::texto;
use crate::{DatosProyectos, Seccion, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_llegar(Seccion::Proyectos, |ventana, id| {
        ventana.global::<DatosProyectos>().set_abierto(texto(id));
    });
}
