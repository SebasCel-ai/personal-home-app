use nucleo::{Detalles, Fecha};
use slint::ComponentHandle;

use super::{tareas_ficha, tareas_nueva, tareas_selector, tareas_selector::Selectores};
use crate::{
    DatosNueva, DatosTareas, VentanaPrincipal, contexto::Contexto, papeles::Papeles, reloj,
};

pub fn conectar(
    ctx: &Contexto,
    ventana: &VentanaPrincipal,
    papeles: &Papeles,
    selectores: &Selectores,
) {
    let ficha = tareas_ficha::conectar(ctx, ventana, selectores, papeles);
    let f = ficha.clone();
    let nueva = tareas_nueva::conectar(
        ctx,
        ventana,
        selectores,
        {
            let f = ficha.clone();
            move || f.poner(None)
        },
        move |id| f.abrir(id),
    );

    let datos = ventana.global::<DatosTareas>();
    let (f, n) = (ficha.clone(), nueva.clone());
    datos.on_abrir(move |id| {
        if let Ok(id) = id.parse() {
            n.cerrar();
            f.abrir(id);
        }
    });
    let (c, n) = (ctx.clone(), nueva.clone());
    datos.on_nueva(move || {
        if n.abierta() {
            n.cerrar();
            c.refrescar();
        } else {
            let fecha = Fecha::Entrega(reloj::ahora().dia);
            n.abrir(
                "",
                Detalles {
                    fecha,
                    ..Detalles::default()
                },
            );
        }
    });
    let (c, s, n) = (ctx.clone(), selectores.clone(), nueva.clone());
    datos.on_escapar(move || {
        if s.esta_abierto() {
            s.cerrar();
        } else if n.abierta() {
            n.cerrar();
        } else {
            ficha.poner(None);
        }
        c.refrescar();
    });
    let (c, s, n) = (ctx.clone(), selectores.clone(), nueva);
    let v = ventana.as_weak();
    datos.on_tocar_fuera(move |x, y| {
        let Some(ventana) = v.upgrade() else { return };
        s.cerrar();
        let nombre = ventana.global::<DatosNueva>().get_nombre();
        if nombre.trim().is_empty() {
            n.cerrar();
        }
        c.refrescar();
        tareas_selector::repetir_toque(&ventana, x, y);
    });
}
