//! Ajustes: qué se bloquea, cuántas cosas caben en proceso y el pomodoro.

use std::{cell::Cell, rc::Rc};

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{
    Ajustes,
    bloqueo::{ABRE_INSTAGRAM, FIJOS, Instagram, MINUTOS_INSTAGRAM, Sitio},
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    DatosAjustes, SitioAjustes, VentanaPrincipal, contexto::Contexto, formato, modelos::igualar,
};

#[cfg(test)]
#[path = "ajustes_pruebas.rs"]
mod pruebas;

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let datos = ventana.global::<DatosAjustes>();
    let sitios = Rc::new(VecModel::default());
    datos.set_sitios(ModelRc::from(sitios.clone()));
    // Los minutos y la hora de Instagram que se eligieron y no se han guardado.
    let elegido: Rc<Cell<Option<(u32, u32)>>> = Rc::default();

    let e = elegido.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        let datos = ventana.global::<DatosAjustes>();
        let bloqueo = almacen.bloqueo(ahora.dia)?;
        let fijos = FIJOS.iter().map(|(nombre, dominio)| SitioAjustes {
            nombre: (*nombre).into(),
            dominio: (*dominio).into(),
            fijo: true,
            hasta: SharedString::default(),
        });
        let suyos = bloqueo.sitios.iter().map(|s| agregado(s, ahora.dia));
        igualar(&sitios, fijos.chain(suyos));

        let vigente = bloqueo.instagram;
        let (minutos, abre) = e.get().unwrap_or((vigente.minutos, vigente.abre));
        let (tope_minutos, tope_abre) = topes(&vigente, ahora.dia);
        datos.set_minutos(minutos as i32);
        datos.set_abre(abre as i32);
        datos.set_tope_minutos(tope_minutos as i32);
        datos.set_tope_abre(tope_abre as i32);
        datos.set_hay_cambio((minutos, abre) != (vigente.minutos, vigente.abre));
        datos.set_dice(explicar(&vigente, minutos, abre, ahora.dia).into());

        let ajustes = almacen.ajustes()?;
        datos.set_en_proceso(ajustes.en_proceso as i32);
        datos.set_trabajo(ajustes.trabajo as i32);
        datos.set_descanso(ajustes.descanso as i32);
        Ok(())
    });

    let (c, v) = (ctx.clone(), ventana.as_weak());
    datos.on_bloquear(move || {
        let Some(ventana) = v.upgrade() else { return };
        let datos = ventana.global::<DatosAjustes>();
        let escrito = datos.get_sitio_nuevo();
        if escrito.trim().is_empty() {
            return;
        }
        let nuevo = c.cambiar(|almacen, ahora| almacen.bloquear_sitio(&escrito, ahora));
        if let Some((dominio, cambio)) = nuevo {
            datos.set_sitio_nuevo(SharedString::default());
            c.avisar_deshacer(format!("{dominio} quedó bloqueado"), cambio);
        }
    });
    let c = ctx.clone();
    datos.on_alternar_sitio(move |dominio| {
        c.cambiar(|almacen, ahora| almacen.alternar_sitio(&dominio, ahora));
    });

    let (c, e) = (ctx.clone(), elegido.clone());
    datos.on_cambiar_instagram(move |minutos, abre| {
        let nuevo = (minutos.max(0) as u32, abre.max(0) as u32);
        if MINUTOS_INSTAGRAM.contains(&nuevo.0) && ABRE_INSTAGRAM.contains(&nuevo.1) {
            e.set(Some(nuevo));
            c.refrescar();
        }
    });
    let c = ctx.clone();
    datos.on_guardar_instagram(move || {
        let Some((minutos, abre)) = elegido.take() else {
            return;
        };
        let guardado = c.cambiar(|almacen, ahora| almacen.cambiar_instagram(minutos, abre, ahora));
        if guardado.is_none() {
            elegido.set(Some((minutos, abre)));
            c.refrescar();
        }
    });

    let c = ctx.clone();
    datos.on_poner_en_proceso(move |cuantas| {
        cambiar(&c, |ajustes| ajustes.en_proceso = cuantas.max(0) as u32);
    });
    let c = ctx.clone();
    datos.on_poner_pomodoro(move |trabajo, descanso| {
        cambiar(&c, |ajustes| {
            ajustes.trabajo = trabajo.max(0) as u32;
            ajustes.descanso = descanso.max(0) as u32;
        });
    });
}

fn cambiar(ctx: &Contexto, cambio: impl FnOnce(&mut Ajustes)) {
    ctx.cambiar(|almacen, ahora| {
        let mut ajustes = almacen.ajustes()?;
        cambio(&mut ajustes);
        almacen.guardar_ajustes(ajustes, ahora)
    });
}

fn agregado(sitio: &Sitio, hoy: NaiveDate) -> SitioAjustes {
    let hasta = match sitio.se_quita {
        None => String::new(),
        Some(dia) if dia <= hoy + Days::new(1) => "hasta mañana".into(),
        // El reloj del equipo se atrasó: la espera cuenta desde el último día visto.
        Some(dia) => format!("hasta el {}", fecha(dia)),
    };
    SitioAjustes {
        nombre: sitio.dominio.as_str().into(),
        dominio: sitio.dominio.as_str().into(),
        fijo: false,
        hasta: hasta.into(),
    }
}

/// Lo más que se puede aflojar hoy: minutos y hora en que abre.
fn topes(vigente: &Instagram, hoy: NaiveDate) -> (u32, u32) {
    if vigente.se_puede_aflojar(hoy) {
        (*MINUTOS_INSTAGRAM.end(), *ABRE_INSTAGRAM.start())
    } else {
        (vigente.minutos, vigente.abre)
    }
}

/// Qué pasa si se guarda lo elegido o, sin cambios, cuándo se puede aflojar.
fn explicar(vigente: &Instagram, minutos: u32, abre: u32, hoy: NaiveDate) -> String {
    let afloja = minutos > vigente.minutos || abre < vigente.abre;
    if afloja {
        return "Vale ya, pero luego esperas 2 semanas para volver a subirlo.".into();
    }
    if (minutos, abre) != (vigente.minutos, vigente.abre) {
        return "Vale ya. Volver a subirlo puede tardar 2 semanas.".into();
    }
    match vigente.aflojar_desde {
        Some(dia) if !vigente.se_puede_aflojar(hoy) => {
            format!("Puedes subirlo el {}. Bajarlo, cuando quieras.", fecha(dia))
        }
        _ => "Puedes subirlo una vez cada 2 semanas, hasta 30 min.".into(),
    }
}

/// "11 de enero"
fn fecha(dia: NaiveDate) -> String {
    format!("{} de {}", dia.day(), formato::mes(dia).to_lowercase())
}
