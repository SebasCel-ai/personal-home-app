use nucleo::{Almacen, Columna, DetallesTarea, Id, Momento, Tarea, tareas::reglas};
use slint::ComponentHandle;

use super::modelo;
use crate::{DatosHoy, TareaVista, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    ctx.al_refrescar(refrescar);
    let datos = ventana.global::<DatosHoy>();

    let c = ctx.clone();
    datos.on_crear(move |titulo| {
        c.cambiar(|almacen, ahora| almacen.crear_tarea(DetallesTarea::con_titulo(titulo), ahora))
            .is_some()
    });

    let c = ctx.clone();
    datos.on_terminar(move |id| {
        let Ok(id) = id.parse::<Id>() else { return };
        c.cambiar(|almacen, ahora| almacen.mover_tarea(id, Columna::Hecho, None, ahora));
    });
}

fn refrescar(
    ventana: &VentanaPrincipal,
    almacen: &mut Almacen,
    ahora: &Momento,
) -> nucleo::Resultado<()> {
    // Al empezar un día nuevo, lo que quedó en Hoy pasa a ser su compromiso.
    almacen.registro_de_hoy(ahora)?;

    let tareas = almacen.tareas()?;
    let siguiente = reglas::siguiente(&tareas);
    let columna = |columna| {
        let filas = tareas
            .iter()
            .filter(|t| t.columna == columna && Some(t.id) != siguiente.map(|s| s.id));
        modelo(filas.map(vista))
    };
    let datos = ventana.global::<DatosHoy>();
    datos.set_hay_siguiente(siguiente.is_some());
    datos.set_siguiente(siguiente.map(vista).unwrap_or_default());
    datos.set_en_hoy(columna(Columna::Hoy));
    datos.set_bandeja(columna(Columna::Bandeja));
    Ok(())
}

fn vista(tarea: &Tarea) -> TareaVista {
    TareaVista {
        id: tarea.id.to_string().into(),
        titulo: tarea.titulo.as_str().into(),
    }
}
