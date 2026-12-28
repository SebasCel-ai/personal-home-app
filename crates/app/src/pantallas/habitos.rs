use nucleo::{Almacen, Momento};
use slint::ComponentHandle;

use super::modelo;
use crate::{DatosHabitos, HabitoVista, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_refrescar(refrescar);
}

fn refrescar(
    ventana: &VentanaPrincipal,
    almacen: &mut Almacen,
    ahora: &Momento,
) -> nucleo::Resultado<()> {
    let mut habitos = almacen.habitos()?;
    habitos.retain(|h| h.toca(ahora.dia));
    let pendiente = habitos.iter().position(|h| !h.cumplido(ahora.dia));
    let filas = habitos.iter().enumerate().map(|(i, h)| HabitoVista {
        id: h.id.to_string().into(),
        nombre: h.nombre.as_str().into(),
        cumplido: h.cumplido(ahora.dia),
        ahora: pendiente == Some(i),
    });
    ventana.global::<DatosHabitos>().set_de_hoy(modelo(filas));
    Ok(())
}
