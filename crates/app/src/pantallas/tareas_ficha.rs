//! La ficha de una tarea, sobre cualquier pantalla.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use nucleo::{
    Almacen, Elemento, Estado, Fecha, Id, Momento, Resultado,
    elementos::{NIVELES, reglas},
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel, Weak};

use super::{
    tareas_selector::{Cambio, Campo, Selectores, nombre_proyecto, pieza_madre, piezas},
    tareas_tarjeta::{alternar, cambiar_estado, cuando, cuenta_de, meter, ramas, sacar, titulo},
    texto,
};
use crate::{
    DatosFicha, DatosNotas, DatosProyectos, DatosTareas, Navegacion, OpcionMenu, PiezaSelector,
    Seccion, SubtareaFicha, VentanaPrincipal, contexto::Contexto, formato, modelos::igualar,
};

const CAMPOS: [Campo; 4] = [
    Campo::Estado,
    Campo::Proyecto,
    Campo::Friccion,
    Campo::Fecha,
];

/// Dónde estaba la ficha de la que se abrió la nota.
struct Vuelta {
    tarea: Id,
    seccion: Seccion,
    /// El proyecto o la nota que se veía detrás.
    detras: Option<Id>,
    desplazo: f32,
    desplazo_de_atras: f32,
}

#[derive(Clone)]
pub struct Ficha(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    selectores: Selectores,
    abierta: Cell<Option<Id>>,
    /// El título que se mostró, para no pisar lo que se está escribiendo.
    titulo: RefCell<Option<(Id, String)>>,
    escribiendo: Cell<bool>,
    vuelta: RefCell<Option<Vuelta>>,
    piezas: Rc<VecModel<PiezaSelector>>,
    subtareas: Rc<VecModel<SubtareaFicha>>,
    opciones: Rc<VecModel<OpcionMenu>>,
}

impl Ficha {
    pub fn abierta(&self) -> Option<Id> {
        self.0.abierta.get()
    }

    /// Hay que refrescar después.
    pub fn poner(&self, id: Option<Id>) {
        if self.0.abierta.replace(id) != id {
            self.0.selectores.cerrar();
            self.0.titulo.take();
            if let Some(ventana) = self.0.ventana.upgrade() {
                let datos = ventana.global::<DatosFicha>();
                datos.set_nueva_subtarea(SharedString::default());
                datos.set_desplazo(0.0);
            }
        }
    }

    pub fn abrir(&self, id: Id) {
        self.poner(Some(id));
        self.0.ctx.refrescar();
    }

    fn con(&self, accion: impl FnOnce(&Contexto, Id)) {
        if let Some(id) = self.abierta() {
            accion(&self.0.ctx, id);
        }
    }

    fn pintar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        let elementos = almacen.elementos()?;
        let buscar = |id: Id| elementos.iter().find(|e| e.id == id);
        let tarea = self.abierta().and_then(buscar);
        let datos = ventana.global::<DatosFicha>();
        let Some(tarea) = tarea else {
            // Se cerró, o se borró en otra parte. Los datos quedan mientras sale.
            self.poner(None);
            datos.set_abierta(false);
            ventana
                .global::<DatosTareas>()
                .set_abierta(SharedString::default());
            return Ok(());
        };
        let i = &*self.0;
        let hoy = ahora.dia;
        let madre = tarea.padre.and_then(buscar);
        let subtareas = reglas::subtareas(&elementos, tarea.id);
        let proyectos = almacen.proyectos()?;

        let visto = Some((tarea.id, tarea.titulo.clone()));
        if i.titulo.replace(visto.clone()) != visto && !i.escribiendo.get() {
            datos.set_titulo(tarea.titulo.as_str().into());
        }
        datos.set_madre(
            madre
                .map(|m| dentro_de(tarea, m))
                .unwrap_or_default()
                .into(),
        );
        datos.set_hecha(tarea.estado == Estado::Hecha);
        datos.set_en_proceso(tarea.estado == Estado::Proceso);
        let suyas = piezas(&CAMPOS, &detalles(tarea), &proyectos, hoy);
        igualar(&i.piezas, suyas.into_iter().chain([pieza_madre(madre)]));
        let choque = choque(tarea, madre, &subtareas);
        let (arreglo, choca) = choque.map(|c| (c.arreglo(), c.dice)).unwrap_or_default();
        datos.set_choca(choca.into());
        datos.set_arreglo(arreglo.into());
        datos.set_cuenta(cuenta_de(&elementos, tarea.id).into());
        let familia = reglas::Familia::de(&elementos);
        datos.set_lleva_subtareas(familia.nivel(tarea) + 1 < NIVELES);
        let filas: Vec<_> = ramas(&elementos, tarea.id)
            .into_iter()
            .map(|rama| {
                let sub = rama.tarea;
                let otro = proyectos
                    .iter()
                    .find(|p| Some(p.id) == sub.proyecto && sub.proyecto != tarea.proyecto);
                SubtareaFicha {
                    id: texto(Some(sub.id)),
                    titulo: titulo(sub).into(),
                    subtitulo: rama.empieza.into(),
                    nivel: rama.nivel as i32,
                    hecha: sub.estado == Estado::Hecha,
                    proyecto: otro.map(nombre_proyecto).unwrap_or_default().into(),
                    puntos: sub.friccion.map_or(0, |f| f.nivel().into()),
                    fecha: cuando(sub, hoy).into(),
                    vencida: sub.vencida(hoy),
                    pasada: familia.madre(sub).is_some_and(|m| sub.se_pasa_de(m)),
                }
            })
            .collect();
        igualar(&i.subtareas, filas);
        igualar(&i.opciones, opciones(madre));

        ventana
            .global::<DatosTareas>()
            .set_abierta(texto(Some(tarea.id)));
        datos.set_abierta(true);
        datos.set_presente(true);
        Ok(())
    }

    fn titular(&self, nuevo: &str) {
        self.con(|ctx, id| {
            // Una subtarea no puede quedar sin título: guarda el último.
            let suelta = ctx.leer(|almacen, _| Ok(almacen.elemento(id)?.padre.is_none()));
            if nuevo.trim().is_empty() && suelta != Some(true) {
                return;
            }
            self.0.escribiendo.set(true);
            ctx.cambiar(|almacen, ahora| almacen.renombrar(id, nuevo, ahora));
            self.0.escribiendo.set(false);
        });
    }

    fn cambiar(&self, cambio: Cambio) {
        self.con(|ctx, id| match cambio {
            Cambio::Estado(estado) => {
                cambiar_estado(ctx, id, estado);
            }
            Cambio::Madre(Some(madre)) => meter(ctx, id, madre),
            Cambio::Madre(None) => sacar(ctx, id),
            Cambio::Hija(hija) => meter(ctx, hija, id),
            otro => {
                ctx.cambiar(|almacen, ahora| match otro {
                    Cambio::Proyecto(proyecto) => almacen.poner_proyecto(id, proyecto, ahora),
                    Cambio::Friccion(friccion) => almacen.poner_friccion(id, friccion, ahora),
                    Cambio::Fecha(fecha) => almacen.poner_fecha(id, fecha, ahora),
                    Cambio::Hora(hora) => almacen.poner_hora(id, hora, ahora),
                    Cambio::Estado(_) | Cambio::Madre(_) | Cambio::Hija(_) => {
                        Ok(Default::default())
                    }
                });
            }
        });
    }

    fn arreglar(&self) {
        self.con(|ctx, id| {
            let choque = ctx.leer(|almacen, _| {
                let elementos = almacen.elementos()?;
                let tarea = almacen.elemento(id)?;
                let madre = tarea.padre.map(|m| almacen.elemento(m)).transpose()?;
                let subtareas = reglas::subtareas(&elementos, id);
                Ok(choque(&tarea, madre.as_ref(), &subtareas))
            });
            let Some(choque) = choque.flatten() else {
                return;
            };
            let fecha = choque.alargada;
            let cambio = ctx.cambiar(|almacen, ahora| {
                almacen.poner_fecha(choque.quien_se_alarga, fecha, ahora)
            });
            if let Some(cambio) = cambio {
                let (inicio, fin) = (fecha.primer_dia(), fecha.fin());
                if let Some((inicio, fin)) = inicio.zip(fin) {
                    let (inicio, fin) = (formato::corto(inicio), formato::corto(fin));
                    ctx.avisar_deshacer(format!("Queda del {inicio} al {fin}"), cambio);
                }
            }
        });
    }

    fn elegir_opcion(&self, opcion: &str) {
        self.con(|ctx, id| match opcion {
            "sacar" => sacar(ctx, id),
            "nota" => {
                let cambio = ctx.cambiar(|almacen, ahora| almacen.volver_nota(id, ahora));
                if let Some(cambio) = cambio {
                    ctx.ir(Seccion::Notas, Some(id));
                    ctx.avisar_deshacer("Ahora es solo una nota", cambio);
                }
            }
            "borrar" => {
                let hecho = ctx.cambiar(|almacen, ahora| {
                    let madre = almacen.elemento(id)?.padre;
                    Ok((madre, almacen.borrar(id, ahora)?))
                });
                if let Some((madre, cambio)) = hecho {
                    self.poner(madre);
                    ctx.refrescar();
                    ctx.avisar_deshacer("Se borró", cambio);
                }
            }
            _ => {}
        });
    }

    fn agregar_subtarea(&self, titulo: &str) {
        if titulo.trim().is_empty() {
            return;
        }
        self.con(|ctx, id| {
            let creada = ctx.cambiar(|almacen, ahora| almacen.crear_subtarea(id, titulo, ahora));
            if creada.is_some()
                && let Some(ventana) = self.0.ventana.upgrade()
            {
                ventana
                    .global::<DatosFicha>()
                    .set_nueva_subtarea(SharedString::default());
            }
        });
    }

    fn abrir_nota(&self) {
        self.con(|ctx, id| {
            let Some(ventana) = self.0.ventana.upgrade() else {
                return;
            };
            let seccion = ventana.global::<Navegacion>().get_seccion();
            let notas = ventana.global::<DatosNotas>();
            let detras = match seccion {
                Seccion::Proyectos => ventana.global::<DatosProyectos>().get_abierto(),
                Seccion::Notas => notas.get_abierta(),
                _ => SharedString::default(),
            };
            let vuelta = Vuelta {
                tarea: id,
                seccion,
                detras: detras.parse().ok(),
                desplazo: ventana.global::<DatosFicha>().get_desplazo(),
                desplazo_de_atras: notas.get_desplazo(),
            };
            let listo = ctx.cambiar(|almacen, ahora| almacen.abrir_nota(id, ahora));
            if listo.is_some() {
                ctx.ir(Seccion::Notas, Some(id));
                // Llegar a cualquier parte la olvida: va después.
                notas.set_de_ficha(texto(Some(id)));
                self.0.vuelta.replace(Some(vuelta));
            }
        });
    }

    /// De la nota otra vez a la ficha, con lo que había detrás como estaba.
    fn volver(&self) {
        let vuelta = self.0.vuelta.take();
        let Some((vuelta, ventana)) = vuelta.zip(self.0.ventana.upgrade()) else {
            return;
        };
        self.0.ctx.ir(vuelta.seccion, vuelta.detras);
        self.abrir(vuelta.tarea);
        if vuelta.seccion == Seccion::Notas {
            let notas = ventana.global::<DatosNotas>();
            notas.set_desplazo(vuelta.desplazo_de_atras);
        }
        ventana.global::<DatosFicha>().set_desplazo(vuelta.desplazo);
    }

    fn olvidar_vuelta(&self) {
        self.0.vuelta.take();
        if let Some(ventana) = self.0.ventana.upgrade() {
            let notas = ventana.global::<DatosNotas>();
            notas.set_de_ficha(SharedString::default());
        }
    }

    fn empezar(&self) {
        self.con(|ctx, id| {
            if cambiar_estado(ctx, id, Estado::Proceso) {
                ctx.ir(Seccion::Home, None);
            }
        });
    }
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal, selectores: &Selectores) -> Ficha {
    let ficha = Ficha(Rc::new(Interior {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        selectores: selectores.clone(),
        abierta: Cell::default(),
        titulo: RefCell::default(),
        escribiendo: Cell::default(),
        vuelta: RefCell::default(),
        piezas: Rc::default(),
        subtareas: Rc::default(),
        opciones: Rc::default(),
    }));
    let datos = ventana.global::<DatosFicha>();
    datos.set_piezas(ModelRc::from(ficha.0.piezas.clone()));
    datos.set_subtareas(ModelRc::from(ficha.0.subtareas.clone()));
    datos.set_opciones(ModelRc::from(ficha.0.opciones.clone()));

    // Los de las propiedades y el de unir, que sale de otro sitio.
    for de in ["ficha", "union"] {
        let f = ficha.clone();
        let leer = move |almacen: &Almacen| {
            let tarea = f.abierta().map(|id| almacen.elemento(id)).transpose()?;
            Ok(tarea.as_ref().map(detalles))
        };
        let f = ficha.clone();
        selectores.registrar(de, leer, move |cambio| f.cambiar(cambio));
    }
    let f = ficha.clone();
    selectores.con_tarea(move || f.abierta());

    // Solo se llega con una tarea abierta a Tareas; las demás la cierran.
    for seccion in [
        Seccion::Home,
        Seccion::Tareas,
        Seccion::Proyectos,
        Seccion::Notas,
        Seccion::Rutinas,
        Seccion::Ajustes,
    ] {
        let f = ficha.clone();
        ctx.al_llegar(seccion, move |_, id| {
            f.olvidar_vuelta();
            f.poner(id.filter(|_| seccion == Seccion::Tareas));
        });
    }
    let f = ficha.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| f.pintar(ventana, almacen, ahora));

    let f = ficha.clone();
    ventana
        .global::<DatosNotas>()
        .on_volver_a_ficha(move || f.volver());
    let f = ficha.clone();
    datos.on_cerrar(move || {
        f.poner(None);
        f.0.ctx.refrescar();
    });
    let f = ficha.clone();
    datos.on_subir(move || {
        f.con(|ctx, id| {
            let madre = ctx.leer(|almacen, _| Ok(almacen.elemento(id)?.padre));
            if let Some(madre) = madre.flatten() {
                f.abrir(madre);
            }
        });
    });
    let f = ficha.clone();
    datos.on_marcar(move || f.con(alternar));
    let c = ctx.clone();
    datos.on_marcar_subtarea(move |id| {
        if let Ok(id) = id.parse() {
            alternar(&c, id);
        }
    });
    let f = ficha.clone();
    datos.on_titular(move |titulo| f.titular(&titulo));
    let f = ficha.clone();
    datos.on_elegir_opcion(move |opcion| f.elegir_opcion(&opcion));
    let f = ficha.clone();
    datos.on_arreglar(move || f.arreglar());
    let f = ficha.clone();
    datos.on_agregar_subtarea(move |titulo| f.agregar_subtarea(&titulo));
    let f = ficha.clone();
    datos.on_empezar(move || f.empezar());
    let f = ficha.clone();
    datos.on_abrir_nota(move || f.abrir_nota());
    ficha
}

fn detalles(tarea: &Elemento) -> nucleo::Detalles {
    nucleo::Detalles {
        estado: tarea.estado,
        proyecto: tarea.proyecto,
        friccion: tarea.friccion,
        fecha: tarea.fecha,
        hora: tarea.hora,
    }
}

/// "MVP de Moon · Pantallas"
pub fn dentro_de(subtarea: &Elemento, madre: &Elemento) -> String {
    if subtarea.subtitulo.is_empty() {
        madre.titulo.clone()
    } else {
        format!("{} · {}", madre.titulo, subtarea.subtitulo)
    }
}

fn opciones(madre: Option<&Elemento>) -> Vec<OpcionMenu> {
    let opcion = |id: &str, nombre: String| OpcionMenu {
        id: id.into(),
        nombre: nombre.into(),
        ..OpcionMenu::default()
    };
    let mut lista = match madre {
        Some(madre) => vec![opcion("sacar", format!("Sacar de “{}”", madre.titulo))],
        None => vec![opcion("nota", "Dejar solo como nota".into())],
    };
    lista.push(opcion("borrar", "Borrar".into()));
    lista
}

/// Una subtarea que queda para después de su tarea.
#[derive(Debug, PartialEq)]
struct Choque {
    dice: String,
    quien_se_alarga: Id,
    alargada: Fecha,
}

impl Choque {
    fn arreglo(&self) -> String {
        let fin = self.alargada.fin().map(formato::corto);
        format!("Alargar hasta el {}", fin.unwrap_or_default())
    }
}

fn choque(tarea: &Elemento, madre: Option<&Elemento>, subtareas: &[&Elemento]) -> Option<Choque> {
    let pasadas: Vec<_> = subtareas.iter().filter(|s| s.se_pasa_de(tarea)).collect();
    let (dice, jefe, fin) = if let Some(primera) = pasadas.first() {
        let fin = pasadas.iter().filter_map(|s| s.fecha.fin()).max()?;
        let dice = format!("“{}” queda después de esta tarea.", primera.titulo);
        (dice, tarea, fin)
    } else {
        let madre = madre.filter(|madre| tarea.se_pasa_de(madre))?;
        let dice = format!("Queda después de “{}”.", madre.titulo);
        (dice, madre, tarea.fecha.fin()?)
    };
    Some(Choque {
        dice,
        quien_se_alarga: jefe.id,
        alargada: Fecha::rango(jefe.fecha.primer_dia()?, fin),
    })
}
