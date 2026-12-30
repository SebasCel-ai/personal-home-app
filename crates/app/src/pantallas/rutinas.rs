use slint::ComponentHandle;

use super::texto;
use crate::{DatosRutinas, Seccion, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_llegar(Seccion::Rutinas, |ventana, id| {
        ventana.global::<DatosRutinas>().set_abierta(texto(id));
    });
}
