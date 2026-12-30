use nucleo::{Detalles, Fecha};
use slint::ComponentHandle;

use super::{tareas_nueva, tareas_selector, tareas_selector::Selectores, texto};
use crate::{DatosNueva, DatosTareas, Seccion, VentanaPrincipal, contexto::Contexto, reloj};

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal, selectores: &Selectores) {
    ctx.al_llegar(Seccion::Tareas, |ventana, id| {
        ventana.global::<DatosTareas>().set_abierta(texto(id));
    });
    let v = ventana.as_weak();
    let nueva = tareas_nueva::conectar(ctx, ventana, selectores, move |id| {
        if let Some(ventana) = v.upgrade() {
            ventana.global::<DatosTareas>().set_abierta(texto(Some(id)));
        }
    });

    let datos = ventana.global::<DatosTareas>();
    let n = nueva.clone();
    let c = ctx.clone();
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
        }
        c.refrescar();
    });
    let (c, s, n) = (ctx.clone(), selectores.clone(), nueva);
    let v = ventana.as_weak();
    datos.on_tocar_fuera(move |x, y| {
        let Some(ventana) = v.upgrade() else { return };
        s.cerrar();
        if ventana
            .global::<DatosNueva>()
            .get_nombre()
            .trim()
            .is_empty()
        {
            n.cerrar();
        }
        c.refrescar();
        tareas_selector::repetir_toque(&ventana, x, y);
    });
}
