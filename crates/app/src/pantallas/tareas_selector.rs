//! Los menús de proyecto, fricción, fecha y estado. Los usan la tarea nueva y la
//! ficha, y sirven a cualquier pantalla: `registrar` dice de dónde se leen los
//! valores y a dónde van los cambios.

#[path = "tareas_unir.rs"]
mod unir;

use std::{cell::RefCell, rc::Rc};

use chrono::{Datelike, Days, NaiveDate, NaiveTime, Timelike};
use nucleo::{
    Almacen, Detalles, Elemento, Estado, Fecha, Friccion, Id, Momento, Proyecto, Resultado,
    elementos::reglas, plegar,
};
use slint::{
    ComponentHandle, LogicalPosition, ModelRc, SharedString, Timer, VecModel,
    platform::{Key, PointerEventButton, WindowEvent},
};

use unir::{Como, candidatas};

use super::texto;
use crate::{
    DatosSelector, DiaSelector, OpcionSelector, PiezaSelector, VentanaPrincipal,
    contexto::Contexto, formato, modelos::igualar, reloj,
};

/// Los días que se ven a la vez, desde un lunes.
const DIAS: usize = 35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Campo {
    Estado,
    Proyecto,
    Friccion,
    Fecha,
    /// De qué tarea hace parte.
    Madre,
    /// Una que ya existe, para meterla dentro.
    Hija,
}

impl Campo {
    const TODOS: [Self; 6] = [
        Self::Estado,
        Self::Proyecto,
        Self::Friccion,
        Self::Fecha,
        Self::Madre,
        Self::Hija,
    ];

    fn clave(self) -> &'static str {
        match self {
            Self::Estado => "estado",
            Self::Proyecto => "proyecto",
            Self::Friccion => "friccion",
            Self::Fecha => "fecha",
            Self::Madre => "madre",
            Self::Hija => "hija",
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Self::Estado => "Estado",
            Self::Proyecto => "Proyecto",
            Self::Friccion => "Fricción",
            Self::Fecha => "Fecha",
            Self::Madre => "Parte de",
            Self::Hija => "Unir tarea",
        }
    }
}

/// Lo que se eligió en un menú.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cambio {
    Estado(Estado),
    Proyecto(Option<Id>),
    Friccion(Option<Friccion>),
    /// Conserva la hora, salvo que se quite la fecha.
    Fecha(Fecha),
    /// Sin fecha, la hora es de hoy.
    Hora(Option<NaiveTime>),
    /// Hace parte de esa tarea, o de ninguna.
    Madre(Option<Id>),
    /// Esa pasa a ser subtarea suya.
    Hija(Id),
}

impl Cambio {
    /// Para quien guarda los valores aparte, como una tarea que aún no existe.
    pub fn en(self, detalles: &mut Detalles, hoy: NaiveDate) {
        match self {
            Self::Estado(estado) => detalles.estado = estado,
            Self::Proyecto(proyecto) => detalles.proyecto = proyecto,
            Self::Friccion(friccion) => detalles.friccion = friccion,
            Self::Fecha(fecha) => {
                detalles.fecha = fecha;
                if fecha == Fecha::Sin {
                    detalles.hora = None;
                }
            }
            Self::Hora(hora) => {
                detalles.hora = hora;
                if detalles.fecha == Fecha::Sin {
                    detalles.fecha = Fecha::Entrega(hoy);
                }
            }
            // Solo las ofrece la ficha, que ya tiene su tarea.
            Self::Madre(_) | Self::Hija(_) => {}
        }
    }
}

type Leer = Box<dyn Fn(&Almacen) -> Resultado<Option<Detalles>>>;
type Poner = Rc<dyn Fn(Cambio)>;
/// La tarea que se une con otra, si hay una abierta.
type CualTarea = Box<dyn Fn() -> Option<Id>>;

struct Duenio {
    de: &'static str,
    leer: Leer,
    poner: Poner,
}

/// El menú abierto.
#[derive(Debug, Clone, Copy)]
struct Abierto {
    /// Cuál de los dueños.
    de: usize,
    campo: Campo,
    varios_dias: bool,
    /// El primer día de un rango a medio elegir.
    primero: Option<NaiveDate>,
    /// Cuántas semanas se adelantó el calendario.
    semanas: u64,
    hora: HoraEscrita,
}

#[derive(Default)]
struct Interior {
    duenios: RefCell<Vec<Duenio>>,
    abierto: RefCell<Option<Abierto>>,
    /// La tarea que se une con otra.
    tarea: RefCell<Option<CualTarea>>,
    /// Lo que se escribe para encontrar la otra.
    busca: RefCell<String>,
}

/// Se puede clonar: todas las copias son los mismos menús.
#[derive(Clone)]
pub struct Selectores {
    interior: Rc<Interior>,
    ctx: Contexto,
}

impl Selectores {
    /// `de` es el nombre que se pone en `Selectores` y `GloboSelector`.
    pub fn registrar(
        &self,
        de: &'static str,
        leer: impl Fn(&Almacen) -> Resultado<Option<Detalles>> + 'static,
        poner: impl Fn(Cambio) + 'static,
    ) {
        self.interior.duenios.borrow_mut().push(Duenio {
            de,
            leer: Box::new(leer),
            poner: Rc::new(poner),
        });
    }

    /// Cuál es la tarea de `Campo::Madre` y `Campo::Hija`.
    pub fn con_tarea(&self, tarea: impl Fn() -> Option<Id> + 'static) {
        self.interior.tarea.replace(Some(Box::new(tarea)));
    }

    pub fn esta_abierto(&self) -> bool {
        self.interior.abierto.borrow().is_some()
    }

    /// Hay que refrescar después.
    pub fn cerrar(&self) {
        self.interior.abierto.take();
    }

    fn abrir(&self, de: &str, clave: &str) {
        let duenios = self.interior.duenios.borrow();
        let Some(de) = duenios.iter().position(|duenio| duenio.de == de) else {
            return;
        };
        let Some(campo) = Campo::TODOS.into_iter().find(|c| c.clave() == clave) else {
            return;
        };
        let ya = *self.interior.abierto.borrow();
        if ya.is_some_and(|a| (a.de, a.campo) == (de, campo)) {
            self.cerrar();
        } else {
            let leido = self
                .ctx
                .leer(|almacen, _| (duenios[de].leer)(almacen))
                .flatten();
            let Some(detalles) = leido else { return };
            self.interior.busca.take();
            self.interior.abierto.replace(Some(Abierto {
                de,
                campo,
                varios_dias: detalles.fecha.es_rango(),
                primero: None,
                semanas: 0,
                hora: HoraEscrita::de(detalles.hora),
            }));
        }
        drop(duenios);
        self.ctx.refrescar();
    }

    /// Cambia lo que se ve del menú, sin elegir nada.
    fn ajustar(&self, cambio: impl FnOnce(&mut Abierto)) {
        if let Some(abierto) = self.interior.abierto.borrow_mut().as_mut() {
            cambio(abierto);
        }
        self.ctx.refrescar();
    }

    fn poner(&self, cambio: Cambio) {
        let abierto = *self.interior.abierto.borrow();
        let Some(abierto) = abierto else { return };
        let poner = self.interior.duenios.borrow()[abierto.de].poner.clone();
        poner(cambio);
    }

    fn poner_y_cerrar(&self, cambio: Cambio) {
        let abierto = *self.interior.abierto.borrow();
        let Some(abierto) = abierto else { return };
        self.cerrar();
        let poner = self.interior.duenios.borrow()[abierto.de].poner.clone();
        poner(cambio);
        self.ctx.refrescar();
    }

    fn elegir(&self, id: &str) {
        let Some(abierto) = *self.interior.abierto.borrow() else {
            return;
        };
        self.poner_y_cerrar(match abierto.campo {
            Campo::Estado => match Estado::TODOS.into_iter().find(|e| e.clave() == id) {
                Some(estado) => Cambio::Estado(estado),
                None => return,
            },
            Campo::Proyecto => Cambio::Proyecto(id.parse().ok()),
            Campo::Friccion => Cambio::Friccion(id.parse().ok().and_then(Friccion::de_nivel)),
            Campo::Madre => Cambio::Madre(id.parse().ok()),
            Campo::Hija => match id.parse() {
                Ok(id) => Cambio::Hija(id),
                Err(_) => return,
            },
            Campo::Fecha => return,
        });
    }

    /// Si ya hay uno con ese nombre, usa ese.
    fn crear_proyecto(&self, nombre: &str) {
        let busca = plegar(nombre.trim());
        if busca.is_empty() {
            return;
        }
        let id = self.ctx.cambiar(|almacen, ahora| {
            let ya = almacen.proyectos()?;
            match ya.iter().find(|p| plegar(&p.nombre) == busca) {
                Some(proyecto) => Ok(proyecto.id),
                None => Ok(almacen.crear_proyecto(nombre, ahora)?.0),
            }
        });
        if let Some(id) = id {
            self.poner_y_cerrar(Cambio::Proyecto(Some(id)));
        }
    }

    fn tocar_dia(&self, dia: NaiveDate) {
        let Some(abierto) = *self.interior.abierto.borrow() else {
            return;
        };
        match (abierto.varios_dias, abierto.primero) {
            (false, _) => self.poner_y_cerrar(Cambio::Fecha(Fecha::Entrega(dia))),
            (true, None) => self.ajustar(|a| a.primero = Some(dia)),
            (true, Some(primero)) => {
                self.poner_y_cerrar(Cambio::Fecha(Fecha::rango(primero, dia)));
            }
        }
    }

    fn tecla_hora(&self, tecla: &str) -> bool {
        let (antes, despues) = {
            let mut abierto = self.interior.abierto.borrow_mut();
            let Some(abierto) = abierto.as_mut() else {
                return false;
            };
            let antes = abierto.hora.hora();
            if !abierto.hora.tecla(tecla) {
                return false;
            }
            (antes, abierto.hora.hora())
        };
        if antes != despues {
            self.poner(Cambio::Hora(despues));
        }
        self.ctx.refrescar();
        true
    }

    fn pintar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &Almacen,
        ahora: &Momento,
        modelos: &Modelos,
    ) -> Resultado<()> {
        let datos = ventana.global::<DatosSelector>();
        let abierto = *self.interior.abierto.borrow();
        let duenios = self.interior.duenios.borrow();
        let leido = match abierto {
            Some(abierto) => (duenios[abierto.de].leer)(almacen)?.map(|d| (abierto, d)),
            None => None,
        };
        let Some((abierto, detalles)) = leido else {
            self.cerrar();
            datos.set_campo(SharedString::default());
            return Ok(());
        };
        if abierto.campo == Campo::Fecha {
            let hoy = ahora.dia;
            datos.set_varios_dias(abierto.varios_dias);
            datos.set_es_el_primero(abierto.semanas == 0);
            datos.set_pista(pista(&abierto, hoy).into());
            let (hora, minuto) = abierto.hora.partes();
            datos.set_hora(hora.into());
            datos.set_minuto(minuto.into());
            datos.set_en_minuto(abierto.hora.en_minuto);
            igualar(&modelos.rapidas, rapidas(&abierto, &detalles, hoy));
            let elementos = almacen.elementos()?;
            igualar(&modelos.dias, dias(&abierto, &detalles, &elementos, hoy));
        } else {
            let proyectos = almacen.proyectos()?;
            let como = match abierto.campo {
                Campo::Madre => Some(Como::Madre),
                Campo::Hija => Some(Como::Hija),
                _ => None,
            };
            let tarea = self.interior.tarea.borrow();
            let tarea = tarea.as_ref().and_then(|tarea| tarea());
            let opciones = if let Some((como, tarea)) = como.zip(tarea) {
                let busca = self.interior.busca.borrow();
                candidatas(&almacen.elementos()?, &proyectos, tarea, como, &busca)
            } else {
                opciones(abierto.campo, &detalles, &proyectos)
            };
            igualar(&modelos.opciones, opciones);
        }
        datos.set_de(duenios[abierto.de].de.into());
        datos.set_campo(abierto.campo.clave().into());
        Ok(())
    }
}

#[derive(Default)]
struct Modelos {
    opciones: Rc<VecModel<OpcionSelector>>,
    rapidas: Rc<VecModel<OpcionSelector>>,
    dias: Rc<VecModel<DiaSelector>>,
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) -> Selectores {
    let selectores = Selectores {
        interior: Rc::default(),
        ctx: ctx.clone(),
    };
    let datos = ventana.global::<DatosSelector>();
    let modelos = Modelos::default();
    datos.set_opciones(ModelRc::from(modelos.opciones.clone()));
    datos.set_rapidas(ModelRc::from(modelos.rapidas.clone()));
    datos.set_dias(ModelRc::from(modelos.dias.clone()));
    let s = selectores.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| s.pintar(ventana, almacen, ahora, &modelos));

    let s = selectores.clone();
    datos.on_abrir(move |de, campo| s.abrir(&de, &campo));
    let s = selectores.clone();
    datos.on_cerrar(move || {
        s.cerrar();
        s.ctx.refrescar();
    });
    let s = selectores.clone();
    datos.on_elegir(move |id| s.elegir(&id));
    let s = selectores.clone();
    datos.on_buscar(move |busca| {
        s.interior.busca.replace(busca.into());
        s.ctx.refrescar();
    });
    let s = selectores.clone();
    datos.on_crear_proyecto(move |nombre| s.crear_proyecto(&nombre));
    let s = selectores.clone();
    datos.on_poner_varios(move |varios| {
        s.ajustar(|a| (a.varios_dias, a.primero) = (varios, None));
    });
    let s = selectores.clone();
    datos.on_pasar_mes(move |adelante| {
        s.ajustar(|a| {
            a.semanas = if adelante {
                a.semanas + 4
            } else {
                a.semanas.saturating_sub(4)
            };
        });
    });
    let s = selectores.clone();
    datos.on_elegir_rapida(move |id| {
        let hoy = reloj::ahora().dia;
        let elegida = Rapida::TODAS.into_iter().find(|r| id == r.clave());
        if let Some(rapida) = elegida {
            s.poner_y_cerrar(Cambio::Fecha(rapida.fecha(hoy)));
        }
    });
    let s = selectores.clone();
    datos.on_tocar_dia(move |dia| {
        if let Ok(dia) = dia.parse() {
            s.tocar_dia(dia);
        }
    });
    let s = selectores.clone();
    datos.on_ir_a_parte(move |minuto| s.ajustar(|a| a.hora.ir(minuto)));
    let s = selectores.clone();
    datos.on_tecla_hora(move |tecla| s.tecla_hora(&tecla));
    selectores
}

/// Vuelve a tocar en ese punto, ya sin lo que estaba encima. El botón del ratón
/// sigue apretado: al soltarlo se completa el toque en lo de abajo.
pub fn repetir_toque(ventana: &VentanaPrincipal, x: f32, y: f32) {
    let ventana = ventana.as_weak();
    Timer::single_shot(Default::default(), move || {
        if let Some(ventana) = ventana.upgrade() {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            let ventana = ventana.window();
            ventana.dispatch_event(WindowEvent::PointerReleased { position, button });
            ventana.dispatch_event(WindowEvent::PointerPressed { position, button });
        }
    });
}

pub fn lunes(dia: NaiveDate) -> NaiveDate {
    dia - Days::new(dia.weekday().num_days_from_monday().into())
}

/// Lo que queda de esta semana.
pub fn esta_semana(hoy: NaiveDate) -> Fecha {
    Fecha::rango(hoy, lunes(hoy) + Days::new(6))
}

pub fn proxima_semana(hoy: NaiveDate) -> Fecha {
    Fecha::rango(lunes(hoy) + Days::new(7), lunes(hoy) + Days::new(13))
}

/// Lo que va en los botones.
pub fn piezas(
    campos: &[Campo],
    detalles: &Detalles,
    proyectos: &[Proyecto],
    hoy: NaiveDate,
) -> Vec<PiezaSelector> {
    campos
        .iter()
        .map(|campo| {
            let valor = match campo {
                Campo::Estado => nombre_estado(detalles.estado).to_owned(),
                Campo::Proyecto => proyectos
                    .iter()
                    .find(|p| Some(p.id) == detalles.proyecto)
                    .map(nombre_proyecto)
                    .unwrap_or_default(),
                Campo::Friccion => detalles
                    .friccion
                    .map(nombre_friccion)
                    .unwrap_or_default()
                    .into(),
                Campo::Fecha => fecha_dicha(detalles, hoy),
                Campo::Madre | Campo::Hija => String::new(),
            };
            let (nombre, vacia) = (campo.nombre(), valor.is_empty());
            PiezaSelector {
                campo: campo.clave().into(),
                nombre: if vacia {
                    nombre.into()
                } else {
                    format!("{nombre}: {valor}").into()
                },
                puntos: match campo {
                    Campo::Friccion => detalles.friccion.map_or(0, |f| f.nivel().into()),
                    _ => 0,
                },
                texto: if vacia {
                    format!("+ {nombre}").into()
                } else {
                    valor.into()
                },
                vacia,
            }
        })
        .collect()
}

/// El botón que dice de qué tarea hace parte.
pub fn pieza_madre(madre: Option<&Elemento>) -> PiezaSelector {
    let nombre = Campo::Madre.nombre();
    let Some(madre) = madre else {
        return PiezaSelector {
            campo: Campo::Madre.clave().into(),
            nombre: nombre.into(),
            texto: format!("+ {nombre}").into(),
            vacia: true,
            puntos: 0,
        };
    };
    // El botón no se encoge: un nombre largo se corta.
    let mut corto: String = madre.titulo.chars().take(24).collect();
    if corto.len() < madre.titulo.len() {
        corto = format!("{}…", corto.trim_end());
    }
    PiezaSelector {
        campo: Campo::Madre.clave().into(),
        nombre: format!("{nombre}: {}", madre.titulo).into(),
        texto: format!("De {corto}").into(),
        vacia: false,
        puntos: 0,
    }
}

pub fn nombre_estado(estado: Estado) -> &'static str {
    match estado {
        Estado::Pendiente => "Pendiente",
        Estado::Proceso => "En proceso",
        Estado::Hecha => "Hecha",
    }
}

pub fn nombre_friccion(friccion: Friccion) -> &'static str {
    match friccion {
        Friccion::Facil => "Fácil",
        Friccion::Normal => "Normal",
        Friccion::Dificil => "Difícil",
    }
}

pub fn nombre_proyecto(proyecto: &Proyecto) -> String {
    if proyecto.nombre.is_empty() {
        "Sin nombre".into()
    } else {
        proyecto.nombre.clone()
    }
}

/// "Entrega Hoy 16:00", "Hoy a V 1" o nada.
fn fecha_dicha(detalles: &Detalles, hoy: NaiveDate) -> String {
    let dias = match detalles.fecha {
        Fecha::Sin => return String::new(),
        Fecha::Entrega(dia) => format!("Entrega {}", formato::cerca(dia, hoy)),
        rango => formato::dias(rango, hoy),
    };
    match detalles.hora {
        Some(hora) => format!("{dias} {}", formato::hora(hora)),
        None => dias,
    }
}

fn opciones(campo: Campo, detalles: &Detalles, proyectos: &[Proyecto]) -> Vec<OpcionSelector> {
    let opcion = |id: SharedString, nombre: String, elegida: bool, puntos: i32| OpcionSelector {
        id,
        nombre: nombre.into(),
        elegida,
        puntos,
        ..OpcionSelector::default()
    };
    match campo {
        Campo::Estado => Estado::TODOS
            .into_iter()
            .map(|e| {
                let nombre = nombre_estado(e).into();
                opcion(e.clave().into(), nombre, e == detalles.estado, 0)
            })
            .collect(),
        Campo::Proyecto => proyectos
            .iter()
            .map(|p| {
                let elegido = detalles.proyecto == Some(p.id);
                opcion(texto(Some(p.id)), nombre_proyecto(p), elegido, 0)
            })
            .chain([opcion(
                SharedString::default(),
                "Sin proyecto".into(),
                detalles.proyecto.is_none(),
                0,
            )])
            .collect(),
        Campo::Friccion => Friccion::TODAS
            .into_iter()
            .map(|f| {
                let (nivel, nombre) = (f.nivel(), nombre_friccion(f).into());
                let elegida = detalles.friccion == Some(f);
                opcion(nivel.to_string().into(), nombre, elegida, nivel.into())
            })
            .chain([opcion(
                SharedString::default(),
                "Sin indicar".into(),
                detalles.friccion.is_none(),
                0,
            )])
            .collect(),
        Campo::Fecha | Campo::Madre | Campo::Hija => Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rapida {
    Hoy,
    Manana,
    EstaSemana,
    Proxima,
    Quitar,
}

impl Rapida {
    const TODAS: [Self; 5] = [
        Self::Hoy,
        Self::Manana,
        Self::EstaSemana,
        Self::Proxima,
        Self::Quitar,
    ];

    fn clave(self) -> &'static str {
        match self {
            Self::Hoy => "hoy",
            Self::Manana => "manana",
            Self::EstaSemana => "semana",
            Self::Proxima => "proxima",
            Self::Quitar => "quitar",
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Self::Hoy => "Hoy",
            Self::Manana => "Mañana",
            Self::EstaSemana => "Esta semana",
            Self::Proxima => "La próxima",
            Self::Quitar => "Quitar",
        }
    }

    fn fecha(self, hoy: NaiveDate) -> Fecha {
        match self {
            Self::Hoy => Fecha::Entrega(hoy),
            Self::Manana => Fecha::Entrega(hoy + Days::new(1)),
            Self::EstaSemana => esta_semana(hoy),
            Self::Proxima => proxima_semana(hoy),
            Self::Quitar => Fecha::Sin,
        }
    }
}

fn rapidas(abierto: &Abierto, detalles: &Detalles, hoy: NaiveDate) -> Vec<OpcionSelector> {
    let suyas = if abierto.varios_dias {
        [Rapida::EstaSemana, Rapida::Proxima]
    } else {
        [Rapida::Hoy, Rapida::Manana]
    };
    let quitar = (detalles.fecha != Fecha::Sin).then_some(Rapida::Quitar);
    suyas
        .into_iter()
        .chain(quitar)
        .map(|rapida| OpcionSelector {
            id: rapida.clave().into(),
            nombre: rapida.nombre().into(),
            elegida: rapida != Rapida::Quitar && detalles.fecha == rapida.fecha(hoy),
            ..OpcionSelector::default()
        })
        .collect()
}

fn primer_dia(abierto: &Abierto, hoy: NaiveDate) -> NaiveDate {
    lunes(hoy) + Days::new(abierto.semanas * 7)
}

fn pista(abierto: &Abierto, hoy: NaiveDate) -> String {
    let mes = formato::mes(primer_dia(abierto, hoy) + Days::new(14));
    match (abierto.varios_dias, abierto.primero) {
        (false, _) => mes.into(),
        (true, None) => format!("{mes}: elige el primer día"),
        (true, Some(_)) => "Ahora el último".into(),
    }
}

fn dias(
    abierto: &Abierto,
    detalles: &Detalles,
    elementos: &[Elemento],
    hoy: NaiveDate,
) -> Vec<DiaSelector> {
    let tareas = reglas::con_dia(elementos);
    primer_dia(abierto, hoy)
        .iter_days()
        .take(DIAS)
        .map(|dia| {
            let fecha = detalles.fecha;
            let elegido = match (abierto.varios_dias, abierto.primero) {
                (true, Some(primero)) => dia == primero,
                (true, None) => {
                    fecha.es_rango() && (fecha.inicio(), fecha.fin()).contiene_punta(dia)
                }
                (false, _) => fecha == Fecha::Entrega(dia),
            };
            let entre = fecha.inicio().is_some_and(|inicio| inicio <= dia)
                && fecha.fin().is_some_and(|fin| dia <= fin);
            let cuantas = reglas::carga(&tareas, dia, hoy);
            DiaSelector {
                dia: dia.to_string().into(),
                numero: dia.day().to_string().into(),
                nombre: format!("{}, {cuantas} tareas", formato::nombre(dia, hoy)).into(),
                puntos: cuantas.min(4) as i32,
                elegido,
                dentro: abierto.varios_dias && abierto.primero.is_none() && entre,
            }
        })
        .collect()
}

trait Puntas {
    fn contiene_punta(self, dia: NaiveDate) -> bool;
}

impl Puntas for (Option<NaiveDate>, Option<NaiveDate>) {
    fn contiene_punta(self, dia: NaiveDate) -> bool {
        self.0 == Some(dia) || self.1 == Some(dia)
    }
}

/// La hora mientras se escribe, en dos partes. Nunca queda una imposible.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HoraEscrita {
    hora: Option<u32>,
    minuto: Option<u32>,
    pub en_minuto: bool,
    /// Ya se escribió la primera cifra de esta parte.
    a_medias: bool,
}

impl HoraEscrita {
    pub fn de(hora: Option<NaiveTime>) -> Self {
        Self {
            hora: hora.map(|h| h.hour()),
            minuto: hora.map(|h| h.minute()),
            ..Self::default()
        }
    }

    /// Solo con las dos partes.
    fn hora(self) -> Option<NaiveTime> {
        NaiveTime::from_hms_opt(self.hora?, self.minuto?, 0)
    }

    pub fn partes(self) -> (String, String) {
        let parte = |valor: Option<u32>| valor.map_or("--".into(), |v| format!("{v:02}"));
        (parte(self.hora), parte(self.minuto))
    }

    pub fn ir(&mut self, minuto: bool) {
        (self.en_minuto, self.a_medias) = (minuto, false);
    }

    /// Falso si la tecla no es suya.
    pub fn tecla(&mut self, tecla: &str) -> bool {
        let es = |otra: Key| tecla == SharedString::from(otra).as_str();
        let tope = if self.en_minuto { 60 } else { 24 };
        let valor = if self.en_minuto {
            &mut self.minuto
        } else {
            &mut self.hora
        };
        if es(Key::UpArrow) {
            *valor = Some(valor.map_or(0, |v| (v + 1) % tope));
            self.a_medias = false;
        } else if es(Key::DownArrow) {
            *valor = Some(valor.map_or(tope - 1, |v| (v + tope - 1) % tope));
            self.a_medias = false;
        } else if es(Key::Backspace) || es(Key::Delete) {
            *valor = None;
            self.a_medias = false;
        } else if es(Key::LeftArrow) || (es(Key::Backtab) && self.en_minuto) {
            self.ir(false);
        } else if es(Key::RightArrow) || tecla == ":" || (es(Key::Tab) && !self.en_minuto) {
            self.ir(true);
        } else if let Some(cifra) = tecla.parse().ok().filter(|cifra| *cifra < 10_u32) {
            let junta = valor.filter(|_| self.a_medias).map(|v| v * 10 + cifra);
            match junta {
                Some(junta) if junta < tope => {
                    *valor = Some(junta);
                    self.ir(true);
                }
                // La segunda cifra no cabe: no se escribe.
                Some(_) => {}
                None => {
                    *valor = Some(cifra);
                    // Con 3 a 9 de hora, o 6 a 9 de minuto, no cabe otra cifra.
                    if cifra * 10 < tope {
                        self.a_medias = true;
                    } else {
                        self.ir(true);
                    }
                }
            }
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn escrita(teclas: &str) -> HoraEscrita {
        let mut hora = HoraEscrita::default();
        for tecla in teclas.chars() {
            assert!(hora.tecla(&tecla.to_string()));
        }
        hora
    }

    fn partes(teclas: &str) -> (String, String) {
        escrita(teclas).partes()
    }

    #[test]
    fn la_hora_se_escribe_y_nunca_queda_una_imposible() {
        assert_eq!(partes("1630"), ("16".into(), "30".into()));
        assert_eq!(partes("9:05"), ("09".into(), "05".into()));
        assert_eq!(partes("905"), ("09".into(), "05".into()));
        // Ni las 25 ni el minuto 75.
        assert_eq!(partes("25"), ("02".into(), "--".into()));
        assert_eq!(partes("2375"), ("23".into(), "05".into()));
        assert_eq!(escrita("16").hora(), None);
        assert_eq!(escrita("1630").hora(), NaiveTime::from_hms_opt(16, 30, 0));
        assert!(!HoraEscrita::default().tecla("a"));
    }

    #[test]
    fn la_hora_se_cambia_con_las_flechas_y_se_puede_vaciar() {
        let tecla = |k: Key| SharedString::from(k);
        let mut hora = HoraEscrita::de(NaiveTime::from_hms_opt(23, 0, 0));
        hora.tecla(&tecla(Key::UpArrow));
        assert_eq!(hora.partes().0, "00");
        hora.tecla(&tecla(Key::RightArrow));
        hora.tecla(&tecla(Key::DownArrow));
        assert_eq!(hora.hora(), NaiveTime::from_hms_opt(0, 59, 0));
        hora.tecla(&tecla(Key::Backspace));
        assert_eq!(hora.hora(), None);
        hora.tecla(&tecla(Key::LeftArrow));
        hora.tecla(&tecla(Key::Delete));
        assert_eq!(hora, HoraEscrita::default());
    }

    #[test]
    fn las_semanas_van_de_lunes_a_domingo() {
        let dia = |texto: &str| texto.parse::<NaiveDate>().unwrap();
        let miercoles = dia("2026-12-30");
        assert_eq!(
            esta_semana(miercoles),
            Fecha::rango(miercoles, dia("2027-01-03"))
        );
        assert_eq!(
            proxima_semana(miercoles),
            Fecha::rango(dia("2027-01-04"), dia("2027-01-10"))
        );
        let domingo = dia("2027-01-03");
        assert_eq!(esta_semana(domingo), Fecha::Entrega(domingo));
    }
}
