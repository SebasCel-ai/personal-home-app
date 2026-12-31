//! Lo que se puede hacer en Home, con el ratón o el teclado.

use std::rc::Rc;

use chrono::{NaiveDate, NaiveTime};
use nucleo::{Almacen, Deshacer, Detalles, Elemento, Estado, Fecha, Id, Momento, Resultado};
use slint::{ComponentHandle, DataTransfer, SharedString};

use super::{Home, SIN_FECHA, fecha_de, franja, se_ve_hoy};
use crate::pantallas::tareas_tarjeta::cambiar_estado;
use crate::{
    Arrastre, DatosHome, DatosNueva, DatosTareas, PropuestaTarea, Seccion, VentanaPrincipal,
    contexto::Contexto, formato,
};

/// La última hora que se le puede poner a algo de hoy.
const ULTIMA: i32 = 24 * 60 - 15;

pub(super) fn conectar(home: &Home, ventana: &VentanaPrincipal) {
    let arrastre = ventana.global::<Arrastre>();
    arrastre.on_empacar(|id| {
        let mut paquete = DataTransfer::default();
        if !id.is_empty() {
            paquete.set_user_data(Rc::new(id));
        }
        paquete
    });
    arrastre.on_abrir(|paquete| {
        let id = paquete.user_data();
        let id = id.and_then(|dato| dato.downcast::<SharedString>().ok());
        id.map(|id| (*id).clone()).unwrap_or_default()
    });

    let ui = ventana.global::<DatosHome>();
    let v = ventana.as_weak();
    let mirado = move || {
        let dia = v.upgrade().map(|v| v.global::<DatosHome>().get_dia());
        dia.unwrap_or(0) as usize
    };

    let (c, v) = (home.0.ctx.clone(), ventana.as_weak());
    ui.on_ver_dia(move |dia| {
        if let Some(ventana) = v.upgrade() {
            let ui = ventana.global::<DatosHome>();
            ui.set_dia(dia.clamp(0, SIN_FECHA as i32));
            ui.set_desde(-1.0);
            c.refrescar();
        }
    });

    let (c, v, m) = (home.0.ctx.clone(), ventana.as_weak(), mirado.clone());
    ui.on_crear(move |nombre| {
        if nombre.trim().is_empty() {
            return;
        }
        let creada = c.cambiar(|almacen, ahora| {
            let fecha = fecha_de(m(), ahora.dia).map_or(Fecha::Sin, Fecha::Entrega);
            let detalles = Detalles {
                fecha,
                ..Detalles::default()
            };
            almacen.crear_tarea(&nombre, detalles, ahora)
        });
        if let (Some(_), Some(ventana)) = (creada, v.upgrade()) {
            ventana.global::<DatosHome>().set_nueva("".into());
        }
    });

    let (v, m) = (ventana.as_weak(), mirado.clone());
    ui.on_abrir_nueva(move |nombre| {
        let Some(ventana) = v.upgrade() else { return };
        let dia = fecha_de(m(), crate::reloj::ahora().dia);
        ventana.global::<DatosHome>().set_nueva("".into());
        ventana.global::<DatosNueva>().invoke_abrir(PropuestaTarea {
            nombre,
            hasta: dia.map(|dia| dia.to_string()).unwrap_or_default().into(),
            ..PropuestaTarea::default()
        });
    });

    let (c, v) = (home.0.ctx.clone(), ventana.as_weak());
    ui.on_agregar(move |nombre| {
        if nombre.trim().is_empty() {
            return;
        }
        let creada = c.cambiar(|almacen, ahora| {
            let detalles = Detalles {
                fecha: Fecha::Entrega(ahora.dia),
                ..Detalles::default()
            };
            almacen.crear_tarea(&nombre, detalles, ahora)
        });
        if let (Some((id, _)), Some(ventana)) = (creada, v.upgrade()) {
            ventana.global::<DatosHome>().set_idea("".into());
            c.tomar(id);
        }
    });

    // Tu día
    let h = home.clone();
    ui.on_dibujar(move |ancho, alto, _| {
        h.0.franja
            .borrow()
            .dibujar(ancho.max(1) as u32, alto.max(1) as u32)
    });
    let h = home.clone();
    ui.on_quien(move |minuto, _| h.0.franja.borrow().quien(minuto).unwrap_or_default().into());
    ui.on_hora(|minuto| franja::reloj(minuto).into());
    let (c, m) = (home.0.ctx.clone(), mirado.clone());
    ui.on_poner_hora(move |id, minuto| con(&id, |id| poner_hora(&c, id, minuto, m())));

    // Por hacer
    let h = home.clone();
    ui.on_ordenar_por_friccion(move |si| {
        h.0.por_friccion.set(si);
        h.0.ctx.refrescar();
    });
    let (c, m) = (home.0.ctx.clone(), mirado.clone());
    ui.on_mover(move |id, dia| con(&id, |id| mover(&c, id, m(), dia as usize)));
    let (h, m) = (home.clone(), mirado);
    ui.on_ordenar(move |id, otra, despues| {
        con(&id, |id| {
            con(&otra, |otra| ordenar(&h, id, otra, despues, m()))
        });
    });
    let c = home.0.ctx.clone();
    ui.on_meter(move |id, en| con(&id, |id| con(&en, |en| meter(&c, id, en))));

    // En proceso y Hecho
    let c = home.0.ctx.clone();
    ui.on_elegir(move |id| {
        con(&id, |id| {
            c.tomar(id);
        });
    });
    let (c, v) = (home.0.ctx.clone(), ventana.as_weak());
    ui.on_tomar(move |id| {
        con(&id, |id| {
            if c.tomar(id)
                && let Some(ventana) = v.upgrade()
            {
                ventana.global::<DatosHome>().invoke_ver_dia(0);
            }
        });
    });
    let c = home.0.ctx.clone();
    ui.on_devolver(move |id| con(&id, |id| devolver(&c, id)));
    let c = home.0.ctx.clone();
    ui.on_terminar(move |id| con(&id, |id| terminar(&c, id)));
    let c = home.0.ctx.clone();
    ui.on_volver_a_pendiente(move |id| con(&id, |id| volver_a_pendiente(&c, id)));
    let c = home.0.ctx.clone();
    ui.on_marcar(move |id, hecha| {
        let estado = if hecha {
            Estado::Hecha
        } else {
            Estado::Pendiente
        };
        con(&id, |id| {
            cambiar_estado(&c, id, estado);
        });
    });
    let (c, v) = (home.0.ctx.clone(), ventana.as_weak());
    ui.on_abrir(move |id| {
        let Ok(cual) = id.parse::<Id>() else { return };
        if es_rutina(&c, cual) {
            c.ir(Seccion::Rutinas, Some(cual));
        } else if let Some(ventana) = v.upgrade() {
            ventana.global::<DatosTareas>().invoke_abrir(id);
        }
    });
    let c = home.0.ctx.clone();
    ui.on_abrir_proyecto(move || {
        let proyecto = c.leer(|almacen, ahora| {
            let lista = almacen.en_proceso(ahora)?;
            let elegida = c.elegida(&lista).filter(|una| !una.es_rutina);
            let tarea = elegida.map(|una| almacen.elemento(una.id)).transpose()?;
            Ok(tarea.and_then(|tarea| tarea.proyecto))
        });
        if let Some(Some(proyecto)) = proyecto {
            c.ir(Seccion::Proyectos, Some(proyecto));
        }
    });
}

fn con(id: &str, accion: impl FnOnce(Id)) {
    if let Ok(id) = id.parse() {
        accion(id);
    }
}

/// La tarea. Nada si es una rutina.
fn tarea(ctx: &Contexto, id: Id) -> Option<Elemento> {
    ctx.leer(|almacen, _| Ok(almacen.elementos()?.into_iter().find(|t| t.id == id)))?
}

fn es_rutina(ctx: &Contexto, id: Id) -> bool {
    let es = ctx.leer(|almacen, _| Ok(almacen.rutinas()?.iter().any(|r| r.id == id)));
    es.unwrap_or(false)
}

/// Termina una tarea o una rutina de hoy.
pub fn terminar(ctx: &Contexto, id: Id) {
    if es_rutina(ctx, id) {
        ctx.cambiar(|almacen, ahora| almacen.marcar_rutina(id, ahora.dia, true, ahora));
        return;
    }
    cambiar_estado(ctx, id, Estado::Hecha);
}

/// Lo que se marcó por error durante un pomodoro vuelve a estar en proceso.
pub fn retomar(ctx: &Contexto, id: Id) {
    if es_rutina(ctx, id) {
        ctx.tomar(id);
    } else {
        cambiar_estado(ctx, id, Estado::Proceso);
    }
}

/// Vuelve a Por hacer. Si no es de hoy, se dice dónde queda.
fn devolver(ctx: &Contexto, id: Id) {
    let cambio = ctx.cambiar(|almacen, ahora| almacen.devolver(id, ahora));
    let (Some(cambio), Some(tarea)) = (cambio, tarea(ctx, id)) else {
        return;
    };
    let hoy = crate::reloj::ahora().dia;
    if !tarea.para_hoy(hoy) {
        let donde = formato::dicho(tarea.fecha, hoy);
        ctx.avisar_deshacer(format!("Queda {donde}"), cambio);
    }
}

/// Lo que se terminó por error. Sin fecha, o con una pasada, queda para hoy.
/// Un solo «Deshacer» devuelve el estado, la fecha y lo de abajo.
fn volver_a_pendiente(ctx: &Contexto, id: Id) {
    let hecho = ctx.cambiar(|almacen, ahora| {
        let (cuantas, cambio) = almacen.cambiar_estado(id, Estado::Pendiente, ahora)?;
        let tarea = almacen.elemento(id)?;
        let dice = formato::tambien(0, cuantas);
        if tarea.fecha != Fecha::Sin && !tarea.vencida(ahora.dia) {
            return Ok((dice, cambio));
        }
        let hoy = Fecha::Entrega(ahora.dia);
        let fecha = almacen.poner_fecha(id, hoy, ahora)?;
        let queda = || format!("Queda {}", formato::dicho(hoy, ahora.dia));
        Ok((Some(dice.unwrap_or_else(queda)), cambio.y(fecha)))
    });
    if let Some((Some(dice), cambio)) = hecho {
        ctx.avisar_deshacer(dice, cambio);
    }
}

/// Se soltó en un día de la tira o en la lista del día que se mira.
fn mover(ctx: &Contexto, id: Id, visto: usize, lugar: usize) {
    if es_rutina(ctx, id) {
        if lugar != 0 {
            return ctx.avisar("Es una rutina: ya sale en sus días");
        }
        // Hoy deja de estar en proceso o hecha.
        ctx.cambiar(|almacen, ahora| {
            almacen.devolver(id, ahora)?;
            almacen.marcar_rutina(id, ahora.dia, false, ahora)
        });
        return;
    }
    let Some(tarea) = tarea(ctx, id) else { return };
    if tarea.estado == Estado::Proceso && lugar == 0 {
        return devolver(ctx, id);
    }
    ctx.cambiar(|almacen, ahora| llevar(almacen, &tarea, visto, lugar, ahora));
}

/// La deja en ese día, y pendiente si no es hoy. `visto` es el día que se mira.
fn llevar(
    almacen: &mut Almacen,
    tarea: &Elemento,
    visto: usize,
    lugar: usize,
    ahora: &Momento,
) -> Resultado<()> {
    let hoy = ahora.dia;
    let origen = donde_esta(tarea, visto, hoy);
    if origen == lugar {
        return Ok(());
    }
    if tarea.estado == Estado::Proceso {
        almacen.devolver(tarea.id, ahora)?;
    }
    let tomada_de = fecha_de(origen, hoy).unwrap_or(hoy);
    almacen.mover_a_dia(tarea.id, fecha_de(lugar, hoy), tomada_de, ahora)?;
    Ok(())
}

/// En qué lugar de la tira se tomó: el que se mira, si es uno de los suyos.
fn donde_esta(tarea: &Elemento, visto: usize, hoy: NaiveDate) -> usize {
    if tarea.estado == Estado::Proceso {
        return 0;
    }
    let suyo = fecha_de(visto, hoy).is_some_and(|dia| visto > 0 && tarea.toca(dia, dia));
    match tarea.fecha.primer_dia() {
        _ if suyo => visto,
        _ if tarea.para_hoy(hoy) => 0,
        Some(dia) => (dia - hoy).num_days() as usize,
        None => SIN_FECHA,
    }
}

/// Se soltó encima o debajo de otra: queda ahí, en el día que se mira.
fn ordenar(home: &Home, id: Id, otra: Id, despues: bool, lugar: usize) {
    let ctx = &home.0.ctx;
    if es_rutina(ctx, id) {
        ctx.cambiar(|almacen, ahora| almacen.devolver(id, ahora));
        return ctx.avisar("Las rutinas se quedan en su lista");
    }
    let Some(tarea) = tarea(ctx, id) else { return };
    home.0.por_friccion.set(false);
    let vuelve = tarea.estado == Estado::Proceso;
    let cambio = ctx.cambiar(|almacen, ahora| {
        if vuelve {
            almacen.devolver(id, ahora)?;
        }
        let tarea = almacen.elemento(id)?;
        llevar(almacen, &tarea, lugar, lugar, ahora)?;
        almacen.ordenar(id, otra, despues, ahora)
    });
    if cambio.is_none() {
        ctx.refrescar();
    }
}

fn meter(ctx: &Contexto, id: Id, en: Id) {
    if es_rutina(ctx, id) || es_rutina(ctx, en) {
        return ctx.avisar("Las rutinas no llevan subtareas");
    }
    let hecho = ctx.cambiar(|almacen, ahora| {
        let (tarea, madre) = (almacen.elemento(id)?, almacen.elemento(en)?);
        let cambio: Deshacer = almacen.meter(id, en, ahora)?;
        Ok((tarea.titulo, madre.titulo, cambio))
    });
    if let Some((tarea, madre, cambio)) = hecho {
        ctx.avisar_deshacer(format!("“{tarea}” quedó dentro de “{madre}”"), cambio);
    }
}

/// Se soltó sobre «Tu día». La hora se ajusta a los cuartos.
fn poner_hora(ctx: &Contexto, id: Id, minuto: f32, lugar: usize) {
    let es_hoy = se_ve_hoy(lugar);
    let ahora = if es_hoy {
        franja::minuto(crate::reloj::ahora().hora)
    } else {
        0
    };
    let elegido = ((minuto / 15.0).round() as i32 * 15).min(ULTIMA);
    if elegido <= ahora {
        return ctx.avisar("Esa hora ya pasó");
    }
    let hora = NaiveTime::from_num_seconds_from_midnight_opt(elegido as u32 * 60, 0);
    if es_rutina(ctx, id) {
        if !es_hoy {
            return ctx.avisar("La hora de una rutina se cambia tocando su nombre");
        }
        ctx.cambiar(|almacen, ahora| almacen.poner_hora_rutina(id, hora, ahora));
        return;
    }
    let Some(tarea) = tarea(ctx, id) else { return };
    let destino = if es_hoy { 0 } else { lugar };
    ctx.cambiar(|almacen, ahora| {
        llevar(almacen, &tarea, lugar, destino, ahora)?;
        almacen.poner_hora(id, hora, ahora)
    });
}
