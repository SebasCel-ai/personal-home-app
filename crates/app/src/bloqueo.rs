//! Une la base de datos con `guardian`: qué bloquear, qué tiempo guardar y las
//! ventanas que tapan los sitios cerrados.

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};

use guardian::{
    Cobertura, Cubierta, Guardian, Motivo, Politica, Uso, Ventana, animaciones_activas,
};
use nucleo::{Almacen, Elemento, Estado, Momento, elementos::reglas};
use slint::{
    CloseRequestResponse, ComponentHandle, ModelRc, PhysicalPosition, PhysicalSize, VecModel,
    winit_030::{
        WinitWindowAccessor,
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
    },
};

use crate::{
    DatosHome, OpcionBloqueo, Seccion, VentanaBloqueo, VentanaPrincipal, contexto::Contexto,
    residente,
};
use aviso::Aviso;

#[path = "bloqueo_aviso.rs"]
mod aviso;

/// Cuánto se espera al abrir la app para crear la primera tapa.
const PRIMERA_TAPA: Duration = Duration::from_secs(2);
/// Una tapa nace fuera de la pantalla y de ahí pasa a su sitio.
const LEJOS: PhysicalPosition = PhysicalPosition {
    x: -32000,
    y: -32000,
};

thread_local! {
    /// Cuántas ventanas se están creando que no deben quitarle el foco al
    /// navegador.
    static SIN_ACTIVAR: Cell<u32> = const { Cell::new(0) };
    /// Para volver aquí desde los avisos, que llegan de otro hilo.
    static ACTUAL: RefCell<Weak<Bloqueo>> = const { RefCell::new(Weak::new()) };
}

struct Bloqueo {
    ctx: Contexto,
    guardian: Guardian,
    principal: slint::Weak<VentanaPrincipal>,
    /// Una por cada ventana del navegador que se ha tapado a la vez. Se guardan
    /// para la próxima.
    tapas: RefCell<Vec<Rc<Tapa>>>,
    sigue: RefCell<Sigue>,
    /// Lo medido que todavía no se pudo guardar.
    por_guardar: RefCell<Vec<Uso>>,
    aviso: Rc<Aviso>,
}

struct Tapa {
    ventana: VentanaBloqueo,
    /// Existe un momento después de crearla.
    colocable: OnceCell<Cobertura>,
    sobre: RefCell<Option<Cubierta>>,
}

/// Lo que se dice en vez de la página.
#[derive(Debug, Clone, Default, PartialEq)]
struct Sigue {
    tarea: String,
    paso: String,
    boton: &'static str,
    /// Las de hoy, si no hay nada en proceso.
    opciones: Vec<OpcionBloqueo>,
}

/// Va antes de crear cualquier ventana.
pub fn preparar() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .renderer_name(crate::motor::elegir())
        .with_winit_window_attributes_hook(|atributos| {
            if SIN_ACTIVAR.get() > 0 {
                atributos.with_active(false)
            } else {
                atributos
            }
        })
        .select()
}

pub fn conectar(ctx: &Contexto, principal: &VentanaPrincipal) {
    let guardian = match Guardian::iniciar(avisar) {
        Ok(guardian) => guardian,
        Err(_) => {
            ctx.avisar("El bloqueo no pudo iniciar. Lo demás funciona igual.");
            return;
        }
    };
    let bloqueo = Rc::new(Bloqueo {
        ctx: ctx.clone(),
        guardian,
        principal: principal.as_weak(),
        tapas: RefCell::default(),
        sigue: RefCell::default(),
        por_guardar: RefCell::default(),
        aviso: Rc::default(),
    });
    ACTUAL.set(Rc::downgrade(&bloqueo));

    if crate::motor::con_tarjeta() {
        let b = Rc::downgrade(&bloqueo);
        slint::Timer::single_shot(PRIMERA_TAPA, move || {
            if let Some(bloqueo) = b.upgrade() {
                bloqueo.tener_lista();
            }
        });
    }
    ctx.al_refrescar(move |_, almacen, ahora| bloqueo.refrescar(almacen, ahora));
    avisar();
}

/// Al salir de Moon no queda nada tapado.
pub fn destapar() {
    if let Some(bloqueo) = ACTUAL.with_borrow(Weak::upgrade) {
        for tapa in bloqueo.tapas.borrow().iter() {
            tapa.ocultar();
        }
        bloqueo.aviso.ocultar();
    }
}

/// Pide actualizar las tapas desde cualquier hilo.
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

        let sigue = que_sigue(&self.ctx, almacen, ahora)?;
        if *self.sigue.borrow() != sigue {
            for tapa in self.tapas.borrow().iter() {
                tapa.decir(&sigue);
            }
            self.sigue.replace(sigue);
        }
        guardado
    }

    fn actualizar(self: &Rc<Self>) {
        let estado = self.guardian.estado();
        self.aviso.actualizar(estado.sin_barra);
        for tapa in self.tapas.borrow().iter() {
            let sobra = |c: &Cubierta| estado.cubiertas.iter().all(|e| e.navegador != c.navegador);
            if tapa.sobre.borrow().as_ref().is_some_and(sobra) {
                tapa.ocultar();
            }
        }
        let mut otro_motivo = false;
        for cubierta in estado.cubiertas {
            if let Some(tapa) = self.tapa_para(cubierta.navegador) {
                otro_motivo |= tapa.cubrir(cubierta);
            }
        }
        if otro_motivo {
            // Guarda ya los minutos usados y la tarea que toca queda al día.
            self.ctx.refrescar();
        }
    }

    /// Con la tarjeta, crear una tapa tarda más que por procesador. La primera se
    /// crea antes de que haga falta.
    fn tener_lista(self: &Rc<Self>) {
        if self.tapas.borrow().is_empty()
            && let Ok(tapa) = self.crear()
        {
            self.tapas.borrow_mut().push(tapa);
        }
    }

    /// La que ya tapa ese navegador, una libre o una nueva.
    fn tapa_para(self: &Rc<Self>, navegador: Ventana) -> Option<Rc<Tapa>> {
        let suya = |t: &&Rc<Tapa>| {
            let sobre = t.sobre.borrow();
            sobre.as_ref().is_some_and(|c| c.navegador == navegador)
        };
        let tapas = self.tapas.borrow();
        let hay = tapas.iter().find(suya);
        let hay = hay.or_else(|| tapas.iter().find(|t| t.sobre.borrow().is_none()));
        if let Some(tapa) = hay {
            return Some(tapa.clone());
        }
        drop(tapas);
        let tapa = self.crear().ok()?;
        self.tapas.borrow_mut().push(tapa.clone());
        Some(tapa)
    }

    /// Crea una tapa sin activarla. Windows entrega la ventana después.
    fn crear(self: &Rc<Self>) -> Result<Rc<Tapa>, slint::PlatformError> {
        let ventana = nueva_ventana()?;
        let b = Rc::downgrade(self);
        ventana.on_volver(move || {
            if let Some(bloqueo) = b.upgrade() {
                bloqueo.volver();
            }
        });
        let b = Rc::downgrade(self);
        ventana.on_elegir(move |id| {
            if let (Some(bloqueo), Ok(id)) = (b.upgrade(), id.parse()) {
                bloqueo.ctx.tomar(id);
                bloqueo.volver();
            }
        });
        let b = Rc::downgrade(self);
        ventana.window().on_close_requested(move || {
            if let Some(bloqueo) = b.upgrade() {
                bloqueo.volver();
            }
            CloseRequestResponse::KeepWindowShown
        });
        let tapa = Rc::new(Tapa {
            ventana,
            colocable: OnceCell::new(),
            sobre: RefCell::default(),
        });
        tapa.decir(&self.sigue.borrow());

        tapa.ventana.window().set_position(LEJOS);
        SIN_ACTIVAR.set(SIN_ACTIVAR.get() + 1);
        let mostrada = tapa.ventana.show();
        if let Err(error) = mostrada {
            SIN_ACTIVAR.set(SIN_ACTIVAR.get() - 1);
            return Err(error);
        }
        let (b, suya) = (Rc::downgrade(self), tapa.clone());
        let _ = slint::spawn_local(async move {
            let lista = suya.ventana.window().winit_window().await.is_ok();
            SIN_ACTIVAR.set(SIN_ACTIVAR.get() - 1);
            let colocable = numero(suya.ventana.window()).filter(|_| lista);
            let (Some(bloqueo), Some(ventana)) = (b.upgrade(), colocable) else {
                return;
            };
            let _ = suya.colocable.set(Cobertura::nueva(ventana));
            bloqueo.guardian.registrar_tapa(ventana);
            // Pudo dejar de hacer falta mientras se creaba.
            if suya.sobre.borrow().is_none() {
                suya.ocultar();
            }
            bloqueo.actualizar();
        });
        Ok(tapa)
    }

    /// Lleva a la tarea en proceso, en Home.
    fn volver(&self) {
        let Some(principal) = self.principal.upgrade() else {
            return;
        };
        // Con la ventana angosta, la tarea es una de las pestañas.
        principal.global::<DatosHome>().set_pestana("nota".into());
        self.ctx.ir(Seccion::Home, None);
        residente::abrir();
    }
}

impl Tapa {
    fn decir(&self, sigue: &Sigue) {
        decir(&self.ventana, sigue);
    }

    /// La pone en su sitio. Devuelve si cambió el motivo.
    fn cubrir(&self, cubierta: Cubierta) -> bool {
        let anterior = self.sobre.replace(Some(cubierta.clone()));
        let motivo_nuevo = anterior.as_ref().map(|a| (&a.sitio, a.motivo))
            != Some((&cubierta.sitio, cubierta.motivo));
        if motivo_nuevo {
            let dice = explicar(&cubierta.sitio, cubierta.motivo);
            self.ventana.set_dice(dice.into());
        }
        let area = cubierta.area;
        match self.colocable.get() {
            Some(cobertura) => {
                cobertura.cubrir(&cubierta);
                if anterior.is_none() {
                    mostrar_ya_visible(&self.ventana);
                    cobertura.ventana().no_activar();
                }
                self.ventana.set_a_la_vista(true);
            }
            // Así su primer cuadro ya tiene el tamaño que toca.
            None => self
                .ventana
                .window()
                .set_size(PhysicalSize::new(area.ancho() as u32, area.alto() as u32)),
        }
        motivo_nuevo
    }

    fn ocultar(&self) {
        if let Some(cobertura) = self.colocable.get() {
            cobertura.ocultar();
            let _ = self.ventana.hide();
        }
        self.ventana.set_a_la_vista(false);
        self.sobre.take();
    }
}

/// Slint debe saber cuándo una ventana está oculta: si cree que se ve, insiste
/// en dibujarla en cada cuadro del monitor. Pero al mostrarla la activaría, así
/// que antes se muestra con Windows y entonces ya no hace nada. Después hay que
/// reponer sus estilos, que se pierden.
fn mostrar_ya_visible(ventana: &impl ComponentHandle) {
    let _ = ventana.show();
}

fn nueva_ventana() -> Result<VentanaBloqueo, slint::PlatformError> {
    let ventana = VentanaBloqueo::new()?;
    ventana.set_quieta(!animaciones_activas());
    let debil = ventana.as_weak();
    ventana.on_repartir(move || {
        if let Some(ventana) = debil.upgrade() {
            repartir(&ventana);
        }
    });
    Ok(ventana)
}

fn decir(ventana: &VentanaBloqueo, sigue: &Sigue) {
    ventana.set_tarea(sigue.tarea.as_str().into());
    ventana.set_sigue(sigue.paso.as_str().into());
    ventana.set_boton(sigue.boton.into());
    let opciones = VecModel::from(sigue.opciones.clone());
    ventana.set_opciones(ModelRc::new(opciones));
}

/// Un título de varios renglones queda parejo, sin una palabra sola al final:
/// usa el menor ancho en que no necesita otro renglón.
fn repartir(ventana: &VentanaBloqueo) {
    let alto = |ancho: f32| {
        ventana.set_prueba(ancho);
        ventana.get_alto_de_prueba()
    };
    let tope = ventana.get_tope();
    let completo = alto(tope);
    let (mut corto, mut cabe) = (0.0, tope);
    if completo > alto(f32::from(u16::MAX)) {
        while cabe - corto > 1.0 {
            let medio = (corto + cabe) / 2.0;
            if alto(medio) > completo {
                corto = medio;
            } else {
                cabe = medio;
            }
        }
    }
    ventana.set_ancho_titulo(cabe);
}

/// La tarea en proceso y su siguiente paso. Sin ninguna, hasta tres de hoy.
fn que_sigue(ctx: &Contexto, almacen: &Almacen, ahora: &Momento) -> nucleo::Resultado<Sigue> {
    let elementos = almacen.elementos()?;
    let en_proceso = almacen.en_proceso(ahora)?;
    if let Some(una) = ctx.elegida(&en_proceso) {
        let (tarea, paso) = if una.es_rutina {
            let rutinas = almacen.rutinas()?;
            let rutina = rutinas.into_iter().find(|r| r.id == una.id);
            (rutina.map(|r| r.nombre).unwrap_or_default(), None)
        } else {
            let suya = elementos.iter().find(|e| e.id == una.id);
            // De una con subtareas, el paso que sigue es la primera de ellas.
            let pasos = reglas::arbol(&elementos, una.id);
            let paso = pasos.into_iter().map(|(_, paso)| paso).find(|p| {
                let faltan = |e: &&Elemento| e.estado != Estado::Hecha;
                faltan(p) && !reglas::subtareas(&elementos, p.id).iter().any(faltan)
            });
            (suya.map(titulo).unwrap_or_default(), paso)
        };
        return Ok(Sigue {
            tarea,
            paso: paso
                .map(|p| format!("Sigue: {}", titulo(p)))
                .unwrap_or_default(),
            boton: "Volver a la tarea",
            opciones: Vec::new(),
        });
    }
    let familia = reglas::Familia::de(&elementos);
    let opciones: Vec<_> = reglas::tareas(&elementos)
        .filter(|e| e.estado != Estado::Hecha && e.para_hoy(ahora.dia))
        // Una subtarea sobra si su tarea ya sale por su cuenta, como en Home.
        .filter(|e| {
            let mut madres = familia.madres(e);
            !madres.any(|m| m.estado != Estado::Hecha && m.para_hoy(ahora.dia))
        })
        .take(3)
        .map(|e| OpcionBloqueo {
            id: e.id.to_string().into(),
            nombre: titulo(e).into(),
        })
        .collect();
    let tarea = if opciones.is_empty() {
        "Por hoy, todo listo"
    } else {
        "¿Con cuál sigues?"
    };
    Ok(Sigue {
        tarea: tarea.into(),
        paso: String::new(),
        boton: "Abrir Moon",
        opciones,
    })
}

fn titulo(elemento: &Elemento) -> String {
    if elemento.titulo.is_empty() {
        "Sin título".into()
    } else {
        elemento.titulo.clone()
    }
}

/// Solo al desarrollar: la ventana de MOON_BLOQUEO, un sitio como `tiktok.com`,
/// para capturarla en vez de la app.
#[cfg(debug_assertions)]
pub fn para_captura(ctx: &Contexto) -> Result<Option<VentanaBloqueo>, slint::PlatformError> {
    let Ok(sitio) = std::env::var("MOON_BLOQUEO") else {
        return Ok(None);
    };
    let ventana = nueva_ventana()?;
    // Como en las capturas del diseño.
    ventana.set_quieta(true);
    ventana.set_a_la_vista(true);
    let que = ctx.leer(|almacen, ahora| {
        let gastado = almacen.segundos_instagram(ahora.dia)?;
        let politica = Politica::para(&almacen.bloqueo(ahora.dia)?, gastado);
        let motivo = politica.motivo(&sitio, ahora.hora);
        Ok((motivo, que_sigue(ctx, almacen, ahora)?))
    });
    if let Some((motivo, sigue)) = que {
        ventana.set_dice(explicar(&sitio, motivo.unwrap_or(Motivo::Siempre)).into());
        decir(&ventana, &sigue);
    }
    Ok(Some(ventana))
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

pub fn numero(ventana: &slint::Window) -> Option<Ventana> {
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

#[cfg(test)]
#[path = "bloqueo_pruebas.rs"]
mod pruebas;
