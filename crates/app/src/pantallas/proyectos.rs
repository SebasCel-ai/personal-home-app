//! Proyectos: las tarjetas de todos y la página de uno.

use std::{cell::Cell, cmp::Reverse, rc::Rc, time::Duration};

use chrono::NaiveDate;
use nucleo::{
    Almacen, Detalles, Elemento, Estado, Id, Momento, Proyecto, Resultado, proyectos::tareas_de,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};

use super::{
    tareas_selector::nombre_proyecto,
    tareas_tarjeta::{alternar, cuando, cuenta, cuenta_de, titulo},
    texto,
};
use crate::{
    CajaProyecto, DatosFicha, DatosNotas, DatosProyectos, DatosTareas, Navegacion, NotaProyecto,
    PideNotas, PideProyectos, Seccion, TareaProyecto, VentanaPrincipal,
    contexto::{Contexto, Escrito},
    formato,
    modelos::igualar,
};

#[cfg(test)]
#[path = "proyectos_pruebas.rs"]
mod pruebas;

/// Lo que tarda una fila en llegar a su lugar, y un poco más.
const DESLIZA: Duration = Duration::from_millis(300);

#[derive(Clone)]
struct Proyectos(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    /// Sigue siendo el mismo después de borrarlo: si se deshace, se vuelve a ver.
    abierto: Cell<Option<Id>>,
    cajas: Rc<VecModel<CajaProyecto>>,
    tareas: Rc<VecModel<TareaProyecto>>,
    notas: Rc<VecModel<NotaProyecto>>,
    por_ordenar: Timer,
}

impl Proyectos {
    fn con_datos(&self, accion: impl FnOnce(DatosProyectos)) {
        if let Some(ventana) = self.0.ventana.upgrade() {
            accion(ventana.global::<DatosProyectos>());
        }
    }

    fn con(&self, accion: impl FnOnce(&Contexto, Id)) {
        if let Some(id) = self.0.abierto.get() {
            accion(&self.0.ctx, id);
        }
    }

    // Lo que se ve

    fn pintar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        if ventana.global::<Navegacion>().get_seccion() != Seccion::Proyectos {
            return Ok(());
        }
        let elementos = almacen.elementos()?;
        let proyectos = almacen.proyectos()?;
        let datos = ventana.global::<DatosProyectos>();
        let cajas = proyectos.iter().map(|p| caja(p, &elementos, ahora.dia));
        igualar(&self.0.cajas, cajas);
        let abierto = self.0.abierto.get();
        let abierto = proyectos.iter().find(|p| Some(p.id) == abierto);
        if let Some(proyecto) = abierto {
            self.pintar_pagina(&datos, proyecto, &elementos, ahora.dia);
        }
        datos.set_abierto(texto(abierto.map(|p| p.id)));
        Ok(())
    }

    fn pintar_pagina(
        &self,
        datos: &DatosProyectos,
        proyecto: &Proyecto,
        elementos: &[Elemento],
        hoy: NaiveDate,
    ) {
        let i = &*self.0;
        let escrito = |que, guardado: &String| {
            let falta = i.ctx.sin_guardar(proyecto.id, que);
            falta.unwrap_or_else(|| guardado.clone())
        };
        // Ponerlos de nuevo movería el cursor. Al guardar un nombre pueden
        // cambiar sus espacios, y eso no cuenta.
        let nombre = escrito(Escrito::Titulo, &proyecto.nombre);
        if !datos
            .get_nombre()
            .split_whitespace()
            .eq(nombre.split_whitespace())
        {
            datos.set_nombre(nombre.into());
        }
        let descripcion = escrito(Escrito::Texto, &proyecto.descripcion);
        if datos.get_descripcion() != descripcion {
            datos.set_descripcion(descripcion.into());
        }

        let tareas = en_orden(tareas_de(elementos, proyecto.id), hoy);
        datos.set_cuenta(cuenta(&tareas).into());
        let filas = tareas
            .iter()
            .zip(0..)
            .map(|(tarea, lugar)| fila(tarea, lugar, elementos, hoy));
        self.deslizar(datos, filas.collect());
        let notas = elementos
            .iter()
            .filter(|e| e.es_nota && e.proyecto == Some(proyecto.id))
            .map(|nota| NotaProyecto {
                id: texto(Some(nota.id)),
                titulo: titulo(nota).into(),
            });
        igualar(&i.notas, notas);
    }

    /// Cada tarea conserva su fila en el modelo y solo cambia de `lugar`: así se
    /// desliza en vez de saltar.
    fn deslizar(&self, datos: &DatosProyectos, mut filas: Vec<TareaProyecto>) {
        let i = &*self.0;
        let antes: Vec<_> = i.tareas.iter().map(|fila| fila.id).collect();
        filas.sort_by_key(|fila| {
            antes
                .iter()
                .position(|id| *id == fila.id)
                .unwrap_or(usize::MAX)
        });
        datos.set_quieto(false);
        let ordenadas = filas.is_sorted_by_key(|fila| fila.lugar);
        igualar(&i.tareas, filas);
        if ordenadas {
            return i.por_ordenar.stop();
        }
        let yo = self.clone();
        i.por_ordenar
            .start(TimerMode::SingleShot, DESLIZA, move || yo.ordenar());
    }

    /// Cuando ya se deslizaron, cada fila pasa al puesto en que se ve. El
    /// teclado sigue en la misma tarea.
    fn ordenar(&self) {
        let mut filas: Vec<_> = self.0.tareas.iter().collect();
        filas.sort_by_key(|fila| fila.lugar);
        self.con_datos(|datos| {
            let enfocada = datos.get_enfocada();
            datos.set_quieto(true);
            igualar(&self.0.tareas, filas);
            datos.set_enfocar(enfocada);
        });
    }

    // Todos los proyectos

    fn llegar(&self, id: Option<Id>) {
        self.0.abierto.set(id);
        self.0.tareas.clear();
        self.con_datos(|datos| datos.set_tarea_nueva(SharedString::default()));
    }

    fn abrir(&self, id: Id) {
        if !self.terminar_nuevo() {
            self.0.ctx.ir(Seccion::Proyectos, Some(id));
        }
    }

    fn nuevo(&self) {
        self.terminar_nuevo();
        self.0.ctx.ir(Seccion::Proyectos, None);
        self.con_datos(|datos| {
            datos.set_nombre_nuevo(SharedString::default());
            datos.set_creando(true);
            datos.set_pide(PideProyectos::Nuevo);
        });
    }

    /// Crea el que se estaba nombrando. Nada si no había, si no tiene nombre o
    /// si ya hay uno igual.
    fn crear_nuevo(&self) -> Option<Id> {
        let mut nombre = SharedString::default();
        self.con_datos(|datos| {
            if datos.get_creando() {
                datos.set_creando(false);
                nombre = datos.get_nombre_nuevo();
            }
        });
        if nombre.trim().is_empty() {
            return None;
        }
        let creado = self
            .0
            .ctx
            .cambiar(|almacen, ahora| almacen.crear_proyecto(&nombre, ahora));
        creado.map(|(id, _)| id)
    }

    /// Lo crea y lo abre, listo para decir de qué trata. Falso si no se creó.
    fn terminar_nuevo(&self) -> bool {
        let Some(id) = self.crear_nuevo() else {
            return false;
        };
        self.con_datos(|datos| datos.set_pide(PideProyectos::Descripcion));
        self.0.ctx.ir(Seccion::Proyectos, Some(id));
        true
    }

    // El que se mira

    fn escribir(&self, que: Escrito, nuevo: &str) {
        self.con(|ctx, id| {
            let guardar = move |almacen: &mut Almacen, escrito: &str, ahora: &Momento| {
                let p = almacen.proyecto(id)?;
                let (nombre, descripcion) = match que {
                    Escrito::Titulo => (escrito, p.descripcion.as_str()),
                    Escrito::Texto => (p.nombre.as_str(), escrito),
                };
                almacen
                    .editar_proyecto(id, nombre, descripcion, ahora)
                    .map(drop)
            };
            ctx.escribir(id, que, nuevo.into(), guardar);
        });
    }

    fn borrar(&self) {
        self.con(|ctx, id| {
            let cambio = ctx.cambiar(|almacen, ahora| almacen.borrar_proyecto(id, ahora));
            if let Some(cambio) = cambio {
                if let Some(ventana) = self.0.ventana.upgrade() {
                    ventana.global::<DatosFicha>().invoke_cerrar();
                }
                ctx.avisar_deshacer("Se borró el proyecto. Sus tareas y notas siguen", cambio);
            }
        });
    }

    fn crear_tarea(&self, titulo: &str) {
        if titulo.trim().is_empty() {
            return;
        }
        self.con(|ctx, id| {
            let detalles = Detalles {
                proyecto: Some(id),
                ..Detalles::default()
            };
            let creada = ctx.cambiar(|almacen, ahora| almacen.crear_tarea(titulo, detalles, ahora));
            if creada.is_some() {
                self.con_datos(|datos| datos.set_tarea_nueva(SharedString::default()));
            }
        });
    }

    fn crear_nota(&self) {
        self.con(|ctx, id| {
            let nota = ctx.cambiar(|almacen, ahora| almacen.crear_nota("", None, Some(id), ahora));
            if let Some((nota, _)) = nota {
                ctx.ir(Seccion::Notas, Some(nota));
                if let Some(ventana) = self.0.ventana.upgrade() {
                    let datos = ventana.global::<DatosNotas>();
                    datos.set_pide(PideNotas::Titulo);
                }
            }
        });
    }

    fn escapar(&self) {
        let Some(ventana) = self.0.ventana.upgrade() else {
            return;
        };
        let datos = ventana.global::<DatosProyectos>();
        if datos.get_creando() {
            datos.set_creando(false);
        } else {
            datos.set_tarea_nueva(SharedString::default());
            ventana.global::<DatosTareas>().invoke_escapar();
        }
    }
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let proyectos = Proyectos(Rc::new(Interior {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        abierto: Cell::default(),
        cajas: Rc::default(),
        tareas: Rc::default(),
        notas: Rc::default(),
        por_ordenar: Timer::default(),
    }));
    let datos = ventana.global::<DatosProyectos>();
    datos.set_cajas(ModelRc::from(proyectos.0.cajas.clone()));
    datos.set_tareas(ModelRc::from(proyectos.0.tareas.clone()));
    datos.set_notas(ModelRc::from(proyectos.0.notas.clone()));

    // Salir con un nombre a medias también crea el proyecto, y cerrar la app.
    let p = proyectos.clone();
    ctx.al_cerrar(move || {
        p.crear_nuevo();
    });
    for seccion in [
        Seccion::Home,
        Seccion::Tareas,
        Seccion::Proyectos,
        Seccion::Notas,
        Seccion::Rutinas,
        Seccion::Ajustes,
    ] {
        let p = proyectos.clone();
        ctx.al_llegar(seccion, move |_, id| {
            p.crear_nuevo();
            if seccion == Seccion::Proyectos {
                p.llegar(id);
            }
        });
    }
    let p = proyectos.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| p.pintar(ventana, almacen, ahora));

    let p = proyectos.clone();
    datos.on_abrir(move |id| {
        if let Ok(id) = id.parse() {
            p.abrir(id);
        }
    });
    let p = proyectos.clone();
    datos.on_nuevo(move || p.nuevo());
    let p = proyectos.clone();
    datos.on_terminar_nuevo(move || {
        p.terminar_nuevo();
    });
    let p = proyectos.clone();
    datos.on_titular(move |nombre| p.escribir(Escrito::Titulo, &nombre));
    let p = proyectos.clone();
    datos.on_describir(move |descripcion| p.escribir(Escrito::Texto, &descripcion));
    let p = proyectos.clone();
    datos.on_borrar(move || p.borrar());
    let c = ctx.clone();
    datos.on_marcar(move |id| {
        if let Ok(id) = id.parse() {
            alternar(&c, id);
        }
    });
    let p = proyectos.clone();
    datos.on_crear_tarea(move |titulo| p.crear_tarea(&titulo));
    let p = proyectos.clone();
    datos.on_crear_nota(move || p.crear_nota());
    datos.on_escapar(move || proyectos.escapar());
}

fn caja(proyecto: &Proyecto, elementos: &[Elemento], hoy: NaiveDate) -> CajaProyecto {
    let tareas = tareas_de(elementos, proyecto.id);
    let faltan = tareas.iter().filter(|t| t.estado != Estado::Hecha);
    let proxima = faltan.filter_map(|t| t.fecha.fin()).min();
    CajaProyecto {
        id: texto(Some(proyecto.id)),
        nombre: nombre_proyecto(proyecto).into(),
        descripcion: proyecto.descripcion.as_str().into(),
        cuenta: cuenta(&tareas).into(),
        proxima: proxima
            .map(|dia| formato::cerca(dia, hoy))
            .unwrap_or_default()
            .into(),
        vencida: proxima.is_some_and(|dia| dia < hoy),
    }
}

fn fila(tarea: &Elemento, lugar: i32, elementos: &[Elemento], hoy: NaiveDate) -> TareaProyecto {
    let madre = elementos.iter().find(|e| Some(e.id) == tarea.padre);
    TareaProyecto {
        id: texto(Some(tarea.id)),
        titulo: titulo(tarea).into(),
        hecha: tarea.estado == Estado::Hecha,
        cuenta: cuenta_de(elementos, tarea.id).into(),
        fecha: cuando(tarea, hoy).into(),
        vencida: tarea.vencida(hoy),
        pasada: madre.is_some_and(|madre| tarea.se_pasa_de(madre)),
        con_nota: tarea.tiene_nota(),
        lugar,
    }
}

/// Primero lo que quedó de antes; luego, por fecha. Al final las hechas, con la
/// última arriba.
fn en_orden(mut tareas: Vec<&Elemento>, hoy: NaiveDate) -> Vec<&Elemento> {
    tareas.sort_by_key(|t| {
        let hecha = t.estado == Estado::Hecha;
        let dia = t.fecha.primer_dia().unwrap_or(NaiveDate::MAX);
        let por_hacer = (!hecha).then_some((!t.vencida(hoy), dia));
        (hecha, por_hacer, Reverse(t.hecha_dia))
    });
    tareas
}
