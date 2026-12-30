use slint::ComponentHandle;

use crate::{DatosHome, VentanaPrincipal, contexto::Contexto, formato};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_refrescar(|ventana, _, ahora| {
        let datos = ventana.global::<DatosHome>();
        datos.set_dia(formato::largo(ahora.dia).into());
        datos.set_reloj(formato::hora(ahora.hora).into());
        Ok(())
    });
}
