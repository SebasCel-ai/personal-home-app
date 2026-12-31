//! Lo que se dice de una tarea en las tarjetas, las filas y el calendario, y
//! marcarla como hecha.

use chrono::NaiveDate;
use nucleo::{Elemento, Estado, Fecha, Id, elementos::reglas};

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

/// Mete una tarea dentro de otra y lo dice.
pub fn meter(ctx: &Contexto, id: Id, en: Id) {
    let hecho = ctx.cambiar(|almacen, ahora| {
        let nombres = (almacen.elemento(id)?.titulo, almacen.elemento(en)?.titulo);
        Ok((nombres, almacen.meter(id, en, ahora)?))
    });
    if let Some(((suyo, otro), cambio)) = hecho {
        ctx.avisar_deshacer(format!("“{suyo}” quedó dentro de “{otro}”"), cambio);
    }
}

/// Saca una subtarea y lo dice.
pub fn sacar(ctx: &Contexto, id: Id) {
    let hecho = ctx.cambiar(|almacen, ahora| {
        let nombre = almacen.elemento(id)?.titulo;
        Ok((nombre, almacen.sacar(id, ahora)?))
    });
    if let Some((nombre, cambio)) = hecho {
        ctx.avisar_deshacer(format!("“{nombre}” ya no hace parte de otra"), cambio);
    }
}

/// "1/4", o nada si no hay ninguna.
pub fn cuenta(tareas: &[&Elemento]) -> String {
    if tareas.is_empty() {
        return String::new();
    }
    let hechas = tareas.iter().filter(|e| e.estado == Estado::Hecha).count();
    format!("{hechas}/{}", tareas.len())
}

/// Las subtareas de una tarea y las de ellas, como se ven en una lista.
pub struct Rama<'a> {
    /// 0 o, si está dentro de otra subtarea, 1.
    pub nivel: usize,
    pub tarea: &'a Elemento,
    /// El subtítulo que empieza en ella, o nada.
    pub empieza: &'a str,
}

pub fn ramas(elementos: &[Elemento], de: Id) -> Vec<Rama<'_>> {
    let mut anterior = "";
    reglas::arbol(elementos, de)
        .into_iter()
        .map(|(nivel, tarea)| {
            // Las unidas van al final y no son de ningún subtítulo.
            let suyo = match tarea.hoja {
                None if !anterior.is_empty() => "Unidas",
                _ => tarea.subtitulo.as_str(),
            };
            let empieza = if nivel == 0 && suyo != anterior {
                anterior = suyo;
                anterior
            } else {
                ""
            };
            Rama {
                nivel,
                tarea,
                empieza,
            }
        })
        .collect()
}

/// Las hechas y el total, con las subtareas de sus subtareas.
pub fn cuenta_de(elementos: &[Elemento], de: Id) -> String {
    let todas: Vec<_> = reglas::arbol(elementos, de)
        .into_iter()
        .map(|(_, tarea)| tarea)
        .collect();
    cuenta(&todas)
}

/// Con su aviso, si con ella cambiaron sus subtareas. Falso si no se pudo.
pub fn cambiar_estado(ctx: &Contexto, id: Id, estado: Estado) -> bool {
    let hecho = ctx.cambiar(|almacen, ahora| almacen.cambiar_estado(id, estado, ahora));
    let Some((n, cambio)) = hecho else {
        return false;
    };
    if estado == Estado::Proceso {
        // Ya está en proceso: solo la deja elegida.
        ctx.tomar(id);
    }
    let (hechas, pendientes) = match estado {
        Estado::Hecha => (n, 0),
        _ => (0, n),
    };
    if let Some(dice) = formato::tambien(hechas, pendientes) {
        ctx.avisar_deshacer(dice, cambio);
    }
    true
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
