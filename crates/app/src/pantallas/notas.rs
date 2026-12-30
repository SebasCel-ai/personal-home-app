use slint::ComponentHandle;

use super::texto;
use crate::{DatosNotas, Seccion, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_llegar(Seccion::Notas, |ventana, id| {
        ventana.global::<DatosNotas>().set_abierta(texto(id));
    });
}
