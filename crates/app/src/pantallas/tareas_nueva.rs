//! La ventanita de tarea nueva, sobre cualquier pantalla.

use std::{cell::Cell, rc::Rc};

use chrono::NaiveDate;
use nucleo::{Detalles, Fecha, Id, Momento};
use slint::{ComponentHandle, ModelRc, VecModel, Weak};

use super::tareas_selector::{Campo, Selectores, piezas};
use crate::{
    DatosNueva, PropuestaTarea, VentanaPrincipal, contexto::Contexto, formato, modelos::igualar,
    reloj,
};

#[derive(Clone)]
pub struct Nueva {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    al_abrir: Rc<dyn Fn()>,
    selectores: Selectores,
    /// Lo elegido hasta ahora, si está abierta.
    detalles: Rc<Cell<Option<Detalles>>>,
}

impl Nueva {
    pub fn abierta(&self) -> bool {
        self.detalles.get().is_some()
    }

    /// Hay que refrescar después.
    pub fn cerrar(&self) {
        if self.detalles.take().is_some() {
            self.selectores.cerrar();
        }
    }

    /// Con lo que ya se sabe de la tarea.
    pub fn abrir(&self, nombre: &str, detalles: Detalles) {
        if let Some(ventana) = self.ventana.upgrade() {
            self.selectores.cerrar();
            (self.al_abrir)();
            ventana.global::<DatosNueva>().set_nombre(nombre.into());
            self.detalles.set(Some(detalles));
            self.ctx.refrescar();
        }
    }

    /// La crea y se cierra. Nada si falta el nombre.
    fn crear(&self, nombre: &str) -> Option<Id> {
        let detalles = self.detalles.get()?;
        if nombre.trim().is_empty() {
            return None;
        }
        // Si falla, sigue abierta con lo escrito.
        let creada = self.ctx.cambiar(|almacen, ahora: &Momento| {
            let (id, _) = almacen.crear_tarea(nombre, detalles, ahora)?;
            Ok((id, formato::dicho(almacen.elemento(id)?.fecha, ahora.dia)))
        });
        let (id, cuando) = creada?;
        self.cerrar();
        self.ctx.refrescar();
        self.ctx.avisar(format!("Creada {cuando}"));
        Some(id)
    }
}

/// `al_abrir` cierra lo demás; `seguir` abre la ficha de la que se creó.
pub fn conectar(
    ctx: &Contexto,
    ventana: &VentanaPrincipal,
    selectores: &Selectores,
    al_abrir: impl Fn() + 'static,
    seguir: impl Fn(Id) + 'static,
) -> Nueva {
    let nueva = Nueva {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        al_abrir: Rc::new(al_abrir),
        selectores: selectores.clone(),
        detalles: Rc::default(),
    };
    let n = nueva.clone();
    let m = nueva.clone();
    selectores.registrar(
        "nueva",
        move |_| Ok(n.detalles.get()),
        move |cambio| {
            if let Some(mut detalles) = m.detalles.get() {
                cambio.en(&mut detalles, reloj::ahora().dia);
                m.detalles.set(Some(detalles));
            }
        },
    );

    let datos = ventana.global::<DatosNueva>();
    let botones = Rc::new(VecModel::default());
    datos.set_piezas(ModelRc::from(botones.clone()));
    let n = nueva.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        let detalles = n.detalles.get();
        if let Some(detalles) = detalles {
            let campos = [Campo::Proyecto, Campo::Friccion, Campo::Fecha];
            let proyectos = almacen.proyectos()?;
            igualar(&botones, piezas(&campos, &detalles, &proyectos, ahora.dia));
        }
        ventana
            .global::<DatosNueva>()
            .set_abierta(detalles.is_some());
        Ok(())
    });

    let n = nueva.clone();
    datos.on_abrir(move |propuesta| n.abrir(&propuesta.nombre, detalles(&propuesta)));
    let n = nueva.clone();
    datos.on_cerrar(move || {
        n.cerrar();
        n.ctx.refrescar();
    });
    let n = nueva.clone();
    let v = ventana.as_weak();
    datos.on_crear(move |quiere_seguir| {
        let Some(ventana) = v.upgrade() else { return };
        let nombre = ventana.global::<DatosNueva>().get_nombre();
        if let Some(id) = n.crear(&nombre)
            && quiere_seguir
        {
            seguir(id);
        }
    });
    nueva
}

fn detalles(propuesta: &PropuestaTarea) -> Detalles {
    let dia = |texto: &str| texto.parse::<NaiveDate>().ok();
    let (desde, hasta) = (dia(&propuesta.desde), dia(&propuesta.hasta));
    Detalles {
        proyecto: propuesta.proyecto.parse().ok(),
        fecha: match (desde, hasta) {
            (Some(desde), Some(hasta)) => Fecha::rango(desde, hasta),
            (Some(dia), None) | (None, Some(dia)) => Fecha::Entrega(dia),
            (None, None) => Fecha::Sin,
        },
        ..Detalles::default()
    }
}
