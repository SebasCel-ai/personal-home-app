//! Lo que se dice de una tarea en las tarjetas, las filas y el calendario, y
//! marcarla como hecha.

use chrono::NaiveDate;
use nucleo::{Elemento, Estado, Fecha, Id};

use crate::{contexto::Contexto, formato};

/// "Hoy 16:00", "Hoy a V 1" o nada. Una terminada dice el día en que se terminó.
pub fn cuando(tarea: &Elemento, hoy: NaiveDate) -> String {
    let fecha = match (tarea.estado, tarea.fecha, tarea.hecha_dia) {
        (Estado::Hecha, Fecha::Entrega(_), Some(dia)) => Fecha::Entrega(dia),
        (_, fecha, _) => fecha,
    };
    let dias = formato::dias(fecha, hoy);
    match tarea.hora {
        Some(hora) if fecha != Fecha::Sin => format!("{dias} {}", formato::hora(hora)),
        _ => dias,
    }
}

pub fn titulo(tarea: &Elemento) -> &str {
    if tarea.titulo.is_empty() {
        "Sin título"
    } else {
        &tarea.titulo
    }
}

/// "1/4", o nada si no tiene subtareas.
pub fn cuenta(subtareas: &[&Elemento]) -> String {
    if subtareas.is_empty() {
        return String::new();
    }
    let hechas = subtareas
        .iter()
        .filter(|e| e.estado == Estado::Hecha)
        .count();
    format!("{hechas}/{}", subtareas.len())
}

/// Con su aviso, si con ella se terminaron sus subtareas.
pub fn cambiar_estado(ctx: &Contexto, id: Id, estado: Estado) {
    if estado == Estado::Proceso {
        ctx.tomar(id);
        return;
    }
    let hecho = ctx.cambiar(|almacen, ahora| almacen.cambiar_estado(id, estado, ahora));
    match hecho {
        Some((1, cambio)) => ctx.avisar_deshacer("También quedó hecha 1 subtarea", cambio),
        Some((n @ 2.., cambio)) => {
            ctx.avisar_deshacer(format!("También quedaron hechas {n} subtareas"), cambio);
        }
        _ => {}
    }
}

/// La marca como hecha o la vuelve a pendiente.
pub fn alternar(ctx: &Contexto, id: Id) {
    let tarea = ctx.leer(|almacen, _| almacen.elemento(id));
    if let Some(tarea) = tarea {
        let estado = match tarea.estado {
            Estado::Hecha => Estado::Pendiente,
            _ => Estado::Hecha,
        };
        cambiar_estado(ctx, id, estado);
    }
}
