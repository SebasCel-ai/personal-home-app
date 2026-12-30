use nucleo::Detalles;
use slint::ComponentHandle;

use super::{
    tareas_ficha, tareas_nueva, tareas_selector, tareas_selector::Selectores, tareas_tablero,
};
use crate::{
    DatosNueva, DatosTareas, Seccion, VentanaPrincipal, contexto::Contexto, papeles::Papeles, reloj,
};

pub fn conectar(
    ctx: &Contexto,
    ventana: &VentanaPrincipal,
    papeles: &Papeles,
    selectores: &Selectores,
) {
    let tablero = tareas_tablero::conectar(ctx, ventana);
    // Al llegar con una tarea, que se vea también en el tablero.
    let t = tablero.clone();
    ctx.al_llegar(Seccion::Tareas, move |_, id| {
        if id.is_some() {
            t.mostrar_todas();
        }
    });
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
    let (c, n, t) = (ctx.clone(), nueva.clone(), tablero.clone());
    datos.on_nueva(move || {
        if n.abierta() {
            n.cerrar();
            c.refrescar();
        } else {
            let (proyecto, fecha) = t.propuesta(reloj::ahora().dia);
            n.abrir(
                "",
                Detalles {
                    proyecto,
                    fecha,
                    ..Detalles::default()
                },
            );
        }
    });
    let (c, s, n) = (ctx.clone(), selectores.clone(), nueva.clone());
    datos.on_escapar(move || {
        if tablero.llevando() {
            tablero.cancelar();
        } else if s.esta_abierto() {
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
