use nucleo::{Almacen, Momento};
use slint::ComponentHandle;

use super::modelo;
use crate::{DatosNotas, NotaVista, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal) {
    ctx.al_refrescar(refrescar);
}

fn refrescar(
    ventana: &VentanaPrincipal,
    almacen: &mut Almacen,
    _ahora: &Momento,
) -> nucleo::Resultado<()> {
    let filas = almacen.notas()?.into_iter().map(|nota| NotaVista {
        id: nota.id.to_string().into(),
        titulo: nota.titulo.into(),
        carpeta: nota.carpeta.into(),
    });
    ventana.global::<DatosNotas>().set_notas(modelo(filas));
    Ok(())
}
