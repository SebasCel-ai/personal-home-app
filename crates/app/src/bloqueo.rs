//! Une la base de datos con `guardian`: qué bloquear, qué tiempo guardar y la
//! ventana que tapa un sitio cerrado.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use guardian::{Cubierta, Guardian, Motivo, Politica, Salud, Uso, Ventana};
use nucleo::{Almacen, Estado, Momento, elementos::reglas};
use slint::{
    CloseRequestResponse, ComponentHandle, PhysicalPosition, PhysicalSize,
    winit_030::{
        WinitWindowAccessor,
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
    },
};

use crate::{Seccion, VentanaBloqueo, VentanaPrincipal, contexto::Contexto};

thread_local! {
    /// La próxima ventana que se cree no le quita el foco al navegador.
    static SIN_ACTIVAR: Cell<bool> = const { Cell::new(false) };
    /// Para volver aquí desde los avisos, que llegan de otro hilo.
    static ACTUAL: RefCell<Weak<Bloqueo>> = const { RefCell::new(Weak::new()) };
}

struct Bloqueo {
    ctx: Contexto,
    guardian: Guardian,
    principal: slint::Weak<VentanaPrincipal>,
    ventana: VentanaBloqueo,
    /// Existe desde la primera vez que se muestra `ventana`.
    colocable: Cell<Option<Ventana>>,
    creada: Cell<bool>,
    mostrada: RefCell<Option<Cubierta>>,
    /// Lo medido que todavía no se pudo guardar.
    por_guardar: RefCell<Vec<Uso>>,
    salud: Cell<Salud>,
}

/// Va antes de crear cualquier ventana.
pub fn preparar() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|atributos| {
            if SIN_ACTIVAR.get() {
                atributos.with_active(false)
            } else {
                atributos
            }
        })
        .select()
}

pub fn conectar(ctx: &Contexto, principal: &VentanaPrincipal) -> Result<(), slint::PlatformError> {
    let guardian = match Guardian::iniciar(avisar) {
        Ok(guardian) => guardian,
        Err(_) => {
            ctx.avisar("El bloqueo no pudo iniciar. Lo demás funciona igual.");
            return Ok(());
        }
    };
    let bloqueo = Rc::new(Bloqueo {
        ctx: ctx.clone(),
        guardian,
        principal: principal.as_weak(),
        ventana: VentanaBloqueo::new()?,
        colocable: Cell::default(),
        creada: Cell::default(),
        mostrada: RefCell::default(),
        por_guardar: RefCell::default(),
        salud: Cell::default(),
    });
    ACTUAL.set(Rc::downgrade(&bloqueo));

    let b = bloqueo.clone();
    bloqueo.ventana.on_volver(move || b.volver());
    let b = bloqueo.clone();
    bloqueo.ventana.window().on_close_requested(move || {
        b.volver();
        CloseRequestResponse::KeepWindowShown
    });

    // La ventana de bloqueo oculta no debe dejar la app abierta sin que se vea.
    let b = bloqueo.clone();
    principal.window().on_close_requested(move || {
        if !b.ctx.puede_cerrar() {
            return CloseRequestResponse::KeepWindowShown;
        }
        b.ctx.refrescar();
        b.ocultar();
        let _ = slint::quit_event_loop();
        CloseRequestResponse::HideWindow
    });

    ctx.al_refrescar(move |_, almacen, ahora| bloqueo.refrescar(almacen, ahora));
    avisar();
    Ok(())
}

/// Pide actualizar la ventana de bloqueo desde cualquier hilo.
fn avisar() {
    // Solo falla si la app ya se está cerrando.
    let _ = slint::invoke_from_event_loop(|| {
        if let Some(bloqueo) = ACTUAL.with_borrow(Weak::upgrade) {
            bloqueo.actualizar();
        }
    });
}

impl Bloqueo {
    fn refrescar(&self, almacen: &mut Almacen, ahora: &Momento) -> nucleo::Resultado<()> {
        let mut por_guardar = self.por_guardar.borrow_mut();
        por_guardar.extend(self.guardian.tomar());
        let guardado = guardar(&mut por_guardar, almacen, ahora);

        // Si no se pudo guardar, igual cuenta para el cupo.
        let sin_guardar: u32 = por_guardar
            .iter()
            .filter(|uso| uso.con_cupo && uso.dia == ahora.dia)
            .map(|uso| uso.segundos)
            .sum();

        almacen.anotar_dia_visto(ahora)?;
        let bloqueo = almacen.bloqueo(ahora.dia)?;
        let segundos = almacen.segundos_instagram(ahora.dia)?;
        self.guardian
            .aplicar(Politica::para(&bloqueo, segundos + sin_guardar));
        self.decir_que_sigue(almacen, ahora)?;
        guardado
    }

    /// Lo que está en proceso y su siguiente paso.
    fn decir_que_sigue(&self, almacen: &Almacen, ahora: &Momento) -> nucleo::Resultado<()> {
        let elementos = almacen.elementos()?;
        let en_proceso = almacen.en_proceso(ahora)?;
        let (tarea, sigue, boton) = match self.ctx.elegida(&en_proceso) {
            Some(una) if una.es_rutina => {
                let rutinas = almacen.rutinas()?;
                let rutina = rutinas.into_iter().find(|r| r.id == una.id);
                let nombre = rutina.map(|r| r.nombre).unwrap_or_default();
                (nombre, String::new(), "Volver a la tarea")
            }
            Some(una) => {
                let suya = elementos.iter().find(|e| e.id == una.id);
                let pasos = reglas::subtareas(&elementos, una.id);
                let paso = pasos.iter().find(|p| p.estado != Estado::Hecha);
                (
                    suya.map(|e| e.titulo.clone()).unwrap_or_default(),
                    paso.map(|p| format!("Sigue: {}", p.titulo))
                        .unwrap_or_default(),
                    "Volver a la tarea",
                )
            }
            None => {
                // Falta la lista para elegir una aquí mismo.
                let quedan = reglas::tareas(&elementos)
                    .any(|e| e.estado != Estado::Hecha && e.para_hoy(ahora.dia));
                let dice = if quedan {
                    "¿Con cuál sigues?"
                } else {
                    "Por hoy, todo listo"
                };
                (dice.into(), String::new(), "Abrir Moon")
            }
        };
        self.ventana.set_tarea(tarea.into());
        self.ventana.set_sigue(sigue.into());
        self.ventana.set_boton(boton.into());
        Ok(())
    }

    fn actualizar(&self) {
        let estado = self.guardian.estado();
        // Solo al cambiar, para no repetir el aviso.
        if self.salud.replace(estado.salud) != estado.salud && estado.salud == Salud::SinBarra {
            self.ctx
                .avisar("El bloqueo está en pausa: no se pudo leer la dirección del navegador");
        }
        match estado.cubierta {
            Some(cubierta) => self.mostrar(cubierta),
            None => self.ocultar(),
        }
    }

    fn mostrar(&self, cubierta: Cubierta) {
        let anterior = self.mostrada.replace(Some(cubierta.clone()));
        let motivo_nuevo = anterior.as_ref().map(|a| (&a.sitio, a.motivo))
            != Some((&cubierta.sitio, cubierta.motivo));
        if motivo_nuevo {
            self.ventana
                .set_dice(explicar(&cubierta.sitio, cubierta.motivo).into());
            // Guarda ya los minutos usados y la tarea que toca queda al día.
            self.ctx.refrescar();
        }
        if let Some(ventana) = self.colocable.get() {
            ventana.cubrir(cubierta.navegador, cubierta.area);
        } else if !self.creada.replace(true) {
            self.crear(&cubierta);
        }
    }

    /// Crea la ventana en su sitio, sin activarla. Windows la entrega después.
    fn crear(&self, cubierta: &Cubierta) {
        let area = cubierta.area;
        let ventana = self.ventana.window();
        ventana.set_position(PhysicalPosition::new(area.izquierda, area.arriba));
        ventana.set_size(PhysicalSize::new(area.ancho() as u32, area.alto() as u32));
        SIN_ACTIVAR.set(true);
        if self.ventana.show().is_err() {
            SIN_ACTIVAR.set(false);
            self.creada.set(false);
            return;
        }
        let debil = self.ventana.as_weak();
        let _ = slint::spawn_local(async move {
            let Some(ventana) = debil.upgrade() else {
                return;
            };
            let lista = ventana.window().winit_window().await.is_ok();
            SIN_ACTIVAR.set(false);
            if let Some(bloqueo) = ACTUAL.with_borrow(Weak::upgrade) {
                let colocable = numero(ventana.window()).filter(|_| lista);
                bloqueo.colocable.set(colocable);
                if let Some(ventana) = colocable {
                    bloqueo.guardian.registrar_cubierta(ventana);
                }
                bloqueo.actualizar();
            }
        });
    }

    /// Se oculta con Windows y no con Slint, que al mostrarla de nuevo la
    /// activaría.
    fn ocultar(&self) {
        if let Some(ventana) = self.colocable.get() {
            ventana.ocultar();
        }
        self.mostrada.take();
    }

    /// Lleva a la tarea en proceso, en Home.
    fn volver(&self) {
        let Some(principal) = self.principal.upgrade() else {
            return;
        };
        self.ctx.ir(Seccion::Home, None);
        if let Some(ventana) = numero(principal.window()) {
            ventana.traer_al_frente();
        }
    }
}

/// Guarda y quita de la lista uso por uso, para no sumar dos veces si uno falla.
fn guardar(usos: &mut Vec<Uso>, almacen: &mut Almacen, ahora: &Momento) -> nucleo::Resultado<()> {
    while let Some(uso) = usos.last_mut() {
        // Lo medido antes de medianoche es del día anterior.
        let momento = Momento {
            dia: uso.dia,
            ..*ahora
        };
        if uso.con_cupo {
            almacen.sumar_instagram(uso.segundos, &momento)?;
            uso.con_cupo = false;
        }
        almacen.sumar_sitio(&uso.dominio, uso.segundos, &momento)?;
        usos.pop();
    }
    Ok(())
}

fn numero(ventana: &slint::Window) -> Option<Ventana> {
    ventana
        .with_winit_window(|ventana| match ventana.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(manejador) => Some(Ventana(manejador.hwnd.get())),
            _ => None,
        })
        .flatten()
}

fn nombre(sitio: &str) -> &str {
    match sitio {
        "tiktok.com" => "TikTok",
        "youtube.com" => "YouTube",
        "instagram.com" => "Instagram",
        otro => otro,
    }
}

fn explicar(sitio: &str, motivo: Motivo) -> String {
    let nombre = nombre(sitio);
    match motivo {
        Motivo::Siempre => format!("{nombre} está bloqueado"),
        Motivo::AunNoAbre { abre } => format!("{nombre} abre a las {abre}:00"),
        Motivo::CupoAgotado { minutos } => format!("Ya usaste los {minutos} minutos de hoy"),
        Motivo::VentanaPrivada => {
            "En una ventana privada no se mide el tiempo. Ábrelo en una ventana normal".into()
        }
    }
}
