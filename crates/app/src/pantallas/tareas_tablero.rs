//! El tablero, la semana y el mes: qué se ve, dónde, y lo que pasa al arrastrar.

#[path = "tareas_arrastre.rs"]
mod arrastre;
#[path = "tareas_dias.rs"]
mod dias;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{
    Almacen, Deshacer, Elemento, Estado, Fecha, Id, Momento, Proyecto, Resultado, Rutina,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel, Weak};

use super::{
    tareas_ficha::dentro_de,
    tareas_filtros::{Destino, Filtros, Grupo, Lista, Rango, filas},
    tareas_plano::{self as plano, Caja, Mes, Sitio, Tramo},
    tareas_selector::{lunes, nombre_proyecto},
    tareas_tarjeta::{alternar, cambiar_estado, cuando, cuenta_de, meter, titulo},
    texto,
};
use crate::{
    BarraTareas, ColumnaTareas, DatosTablero, DatosTareas, DiaTareas, FantasmaTareas, OpcionMenu,
    RutinaTareas, Seccion, TarjetaTareas, VentanaPrincipal, contexto::Contexto, formato,
    modelos::igualar,
};

/// Lo que tarda en deslizarse o irse una tarjeta: `Movimiento.medio`.
const IRSE: Duration = Duration::from_millis(200);
/// Un cuadro: que se vea dónde se soltó antes de deslizarse.
const CUADRO: Duration = Duration::from_millis(20);
const ANGOSTA: f32 = 640.0;
const SIN_FECHA: &str = "sin-fecha";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Vista {
    #[default]
    Tablero,
    Semana,
    Mes,
}

impl Vista {
    const TODAS: [Self; 3] = [Self::Tablero, Self::Semana, Self::Mes];

    fn clave(self) -> &'static str {
        match self {
            Self::Tablero => "tablero",
            Self::Semana => "semana",
            Self::Mes => "mes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Mirada {
    vista: Vista,
    filtros: Filtros,
    /// Cuántas semanas se movió el calendario.
    semanas: i64,
    con_rutinas: bool,
}

/// Lo último que se leyó, para volver a colocar sin leer otra vez.
struct Datos {
    elementos: Vec<Elemento>,
    proyectos: Vec<Proyecto>,
    rutinas: Vec<Rutina>,
    hoy: NaiveDate,
    en_proceso: usize,
    tope: usize,
}

struct Llevada {
    id: Id,
    /// El día por el que se tomó.
    desde: NaiveDate,
    /// Del ratón a la esquina de lo que se lleva.
    agarre: (f32, f32),
    clave: String,
}

/// Dónde quedó todo la última vez.
#[derive(Default)]
struct Plano {
    tramos: Vec<Tramo>,
    tarjetas: Vec<(Id, usize, Caja)>,
    cajas_barras: Vec<(Id, Caja)>,
    /// Los días de cada barra.
    barras: HashMap<String, (NaiveDate, NaiveDate)>,
    primer_dia: Option<NaiveDate>,
}

#[derive(Clone)]
pub struct Tablero(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    mirada: Cell<Mirada>,
    datos: RefCell<Option<Datos>>,
    /// La zona, en la ventana.
    zona: Cell<Caja>,
    /// La semana va como agenda. Lo dice la pantalla, que es la que la dibuja.
    agenda: Cell<bool>,
    altos: RefCell<HashMap<String, f32>>,
    filas_agenda: RefCell<Vec<f32>>,
    /// Dónde está cada barra de la agenda, en su fila.
    barras_agenda: RefCell<HashMap<String, Caja>>,
    desplazos: RefCell<HashMap<String, f32>>,
    corrido: Cell<f32>,
    escritos: RefCell<HashMap<String, String>>,
    plano: RefCell<Plano>,
    lleva: RefCell<Option<Llevada>>,
    recibe: Cell<Option<Id>>,
    por_colocar: Cell<bool>,
    columnas: Rc<VecModel<ColumnaTareas>>,
    tarjetas: Rc<VecModel<TarjetaTareas>>,
    barras: Rc<VecModel<BarraTareas>>,
    dias: Rc<VecModel<DiaTareas>>,
    /// Las listas de adentro, siempre las mismas para que nada se cree de nuevo.
    rutinas: Vec<Rc<VecModel<RutinaTareas>>>,
    tareas: Vec<Rc<VecModel<BarraTareas>>>,
    rangos: Rc<VecModel<OpcionMenu>>,
    grupos: Rc<VecModel<OpcionMenu>>,
    proyectos: Rc<VecModel<OpcionMenu>>,
}

/// Los días del mes, que son los que más listas necesitan.
const LISTAS: usize = 35;

impl Tablero {
    /// Con qué nace una tarea en lo que se mira.
    pub fn propuesta(&self, hoy: NaiveDate) -> (Option<Id>, Fecha) {
        let mirada = self.0.mirada.get();
        let fecha = match mirada.vista {
            Vista::Tablero => mirada.filtros.rango.fecha(hoy),
            _ => Fecha::Sin,
        };
        (mirada.filtros.proyecto, fecha)
    }

    /// Todas las tareas, para que se vea la que se va a abrir.
    pub fn mostrar_todas(&self) {
        let mut mirada = self.0.mirada.get();
        mirada.vista = Vista::Tablero;
        mirada.filtros.proyecto = None;
        mirada.filtros.rango = Rango::Todas;
        self.0.mirada.set(mirada);
        self.vaciar();
    }

    pub fn llevando(&self) -> bool {
        self.0.lleva.borrow().is_some()
    }

    /// Suelta lo que se lleva, sin moverlo.
    pub fn cancelar(&self) {
        if self.0.lleva.take().is_some() {
            self.0.recibe.set(None);
            self.ver_fantasma(None);
            self.colocar(false);
        }
    }

    fn mirar(&self, cambio: impl FnOnce(&mut Mirada)) {
        let mut mirada = self.0.mirada.get();
        cambio(&mut mirada);
        if self.0.mirada.replace(mirada) != mirada {
            self.vaciar();
        }
        self.colocar(true);
    }

    /// Lo nuevo aparece en su sitio, sin venir de lo que había.
    fn vaciar(&self) {
        let i = &self.0;
        i.columnas.set_vec(Vec::new());
        i.tarjetas.set_vec(Vec::new());
        i.barras.set_vec(Vec::new());
        i.dias.set_vec(Vec::new());
        i.desplazos.borrow_mut().clear();
        i.corrido.set(0.0);
    }

    fn leer(&self, almacen: &mut Almacen, ahora: &Momento) -> Resultado<()> {
        let datos = Datos {
            elementos: almacen.elementos()?,
            proyectos: almacen.proyectos()?,
            rutinas: almacen.rutinas()?,
            hoy: ahora.dia,
            en_proceso: almacen.en_proceso(ahora)?.len(),
            tope: almacen.ajustes()?.en_proceso as usize,
        };
        let mut mirada = self.0.mirada.get();
        let sigue = |id| datos.proyectos.iter().any(|p| p.id == id);
        if mirada.filtros.proyecto.is_some_and(|id| !sigue(id)) {
            mirada.filtros.proyecto = None;
            self.0.mirada.set(mirada);
        }
        self.0.datos.replace(Some(datos));
        Ok(())
    }

    /// Coloca enseguida, una sola vez aunque se pida muchas.
    fn colocar_pronto(&self) {
        if !self.0.por_colocar.replace(true) {
            let yo = self.clone();
            Timer::single_shot(Duration::ZERO, move || {
                yo.0.por_colocar.set(false);
                yo.colocar(false);
            });
        }
    }

    /// `quieto` no desliza nada.
    fn colocar(&self, quieto: bool) {
        let i = &*self.0;
        let datos = i.datos.borrow();
        let (Some(datos), Some(ventana)) = (datos.as_ref(), i.ventana.upgrade()) else {
            return;
        };
        let lista = Lista::de(&datos.elementos, datos.hoy);
        let mirada = i.mirada.get();
        self.encabezar(&ventana, datos, &lista, mirada);
        let zona = i.zona.get();
        if zona.ancho <= 0.0 || zona.alto <= 0.0 {
            return;
        }
        let global = ventana.global::<DatosTablero>();
        global.set_quieto(quieto);
        match mirada.vista {
            Vista::Tablero => self.colocar_tablero(datos, &lista, mirada),
            Vista::Semana if i.agenda.get() => {
                self.colocar_agenda(&ventana, datos, &lista, mirada);
            }
            Vista::Semana => self.colocar_semana(&ventana, datos, &lista, mirada),
            Vista::Mes => self.colocar_mes(datos, &lista, mirada),
        }
    }

    fn encabezar(&self, ventana: &VentanaPrincipal, datos: &Datos, lista: &Lista, mirada: Mirada) {
        let i = &*self.0;
        let global = ventana.global::<DatosTareas>();
        let Filtros {
            rango,
            grupo,
            proyecto,
            sin_fecha,
        } = mirada.filtros;
        global.set_sin_fecha(sin_fecha);
        global.set_puede_sin_fecha(mirada.filtros.puede_sin_fecha());
        global.set_vista(mirada.vista.clave().into());
        global.set_rango(rango.nombre().into());
        global.set_grupo(grupo.nombre().into());
        let opcion = |id: SharedString, nombre: String, cuenta: String, elegida| OpcionMenu {
            id,
            nombre: nombre.into(),
            cuenta: cuenta.into(),
            elegida,
            ..OpcionMenu::default()
        };
        igualar(
            &i.rangos,
            Rango::TODOS.map(|r| {
                let cuenta = lista.cuenta_rango(r, proyecto).to_string();
                opcion(r.clave().into(), r.nombre().into(), cuenta, r == rango)
            }),
        );
        igualar(
            &i.grupos,
            Grupo::TODOS.map(|g| {
                opcion(
                    g.clave().into(),
                    g.nombre().into(),
                    String::new(),
                    g == grupo,
                )
            }),
        );
        let todos = "Todos los proyectos".to_owned();
        let elegido = datos.proyectos.iter().find(|p| Some(p.id) == proyecto);
        global.set_proyecto(elegido.map_or(todos.clone(), nombre_proyecto).into());
        let cuenta = lista.cuenta_proyecto(None).to_string();
        let primera = opcion(SharedString::default(), todos, cuenta, proyecto.is_none());
        let demas = datos.proyectos.iter().map(|p| {
            let cuenta = lista.cuenta_proyecto(Some(p.id)).to_string();
            opcion(
                texto(Some(p.id)),
                nombre_proyecto(p),
                cuenta,
                Some(p.id) == proyecto,
            )
        });
        igualar(&i.proyectos, std::iter::once(primera).chain(demas));

        let base = base(datos.hoy, mirada.semanas);
        global.set_periodo(match mirada.vista {
            Vista::Mes => formato::mes(base + Days::new(14)).into(),
            _ => {
                let corta = |dia: NaiveDate| format!("{} {}", dia.day(), mes_corto(dia));
                let fin = base + Days::new(6);
                format!("{} a {}", corta(base), corta(fin)).into()
            }
        });
        global.set_movido(mirada.semanas != 0);
        global.set_con_rutinas(mirada.con_rutinas);
    }

    // Tableros de tarjetas

    fn altos(&self, tareas: &[&Elemento]) -> Vec<f32> {
        let altos = self.0.altos.borrow();
        let alto = |t: &&Elemento| altos.get(&t.id.to_string()).copied();
        tareas
            .iter()
            .map(|t| alto(t).unwrap_or(plano::TARJETA))
            .collect()
    }

    fn desplazo(&self, clave: &str, desborda: f32) -> f32 {
        let mut desplazos = self.0.desplazos.borrow_mut();
        let Some(desplazo) = desplazos.get_mut(clave) else {
            return 0.0;
        };
        *desplazo = desplazo.clamp(0.0, desborda);
        *desplazo
    }

    fn colocar_tablero(&self, datos: &Datos, lista: &Lista, mirada: Mirada) {
        let i = &*self.0;
        let zona = i.zona.get();
        let columnas = lista.columnas(&mirada.filtros, &datos.proyectos);
        let medidas: Vec<_> = columnas
            .iter()
            .map(|c| (c.destino, self.altos(&c.tareas)))
            .collect();
        let angosta = zona.ancho < ANGOSTA;
        let armar = |corrido| plano::tablero(zona.ancho, zona.alto, angosta, corrido, &medidas);
        let mut tramos = armar(i.corrido.get());
        let sobra = plano::sobra(&tramos, zona.ancho, i.corrido.get());
        if i.corrido.get() > sobra {
            i.corrido.set(sobra);
            tramos = armar(sobra);
        }
        let mut tarjetas = Vec::new();
        let mut filas = Vec::new();
        for (n, (columna, tramo)) in columnas.iter().zip(&tramos).enumerate() {
            let clave = columna.destino.clave();
            let desplazo = self.desplazo(&clave, tramo.desborda());
            let en_proceso = columna.destino == Destino::Estado(Estado::Proceso);
            filas.push(ColumnaTareas {
                clave: clave.as_str().into(),
                nombre: columna.nombre.as_str().into(),
                largo: columna.nombre.as_str().into(),
                cuenta: if en_proceso {
                    format!("{}/{}", datos.en_proceso, datos.tope).into()
                } else {
                    columna.tareas.len().to_string().into()
                },
                llena: en_proceso && datos.en_proceso >= datos.tope,
                enlace: matches!(columna.destino, Destino::Proyecto(Some(_))),
                x: tramo.caja.x,
                ancho: tramo.caja.ancho,
                agregar_y: tramo.fondo + 4.0,
                sigue: tramo.desborda() - desplazo,
                rutinas: ModelRc::from(i.rutinas[n % LISTAS].clone()),
                ..ColumnaTareas::default()
            });
            let sitios = tramo.filas(&medidas[n].1);
            for (tarea, y) in columna.tareas.iter().zip(sitios) {
                let mut tarjeta = self.tarjeta(datos, lista, tarea, None);
                if mirada.filtros.grupo == Grupo::Proyecto {
                    tarjeta.proyecto = SharedString::default();
                }
                tarjetas.push((n, en_tramo(tarjeta, tramo, y - desplazo)));
            }
        }
        igualar(&i.columnas, filas);
        i.barras.set_vec(Vec::new());
        self.poner_tarjetas(tarjetas, tramos, HashMap::new(), None);
    }

    /// Cambia las tarjetas por su id. Las que ya no están se van de a poco.
    fn poner_tarjetas(
        &self,
        nuevas: Vec<(usize, TarjetaTareas)>,
        tramos: Vec<Tramo>,
        barras: HashMap<String, (NaiveDate, NaiveDate)>,
        primer_dia: Option<NaiveDate>,
    ) {
        let i = &*self.0;
        let altos = i.altos.borrow();
        let cajas = nuevas
            .iter()
            .filter_map(|(tramo, t)| {
                let caja = Caja {
                    x: t.x,
                    y: t.y,
                    ancho: t.ancho,
                    alto: altos.get(t.id.as_str()).copied()?,
                };
                Some((t.id.parse().ok()?, *tramo, caja))
            })
            .collect();
        drop(altos);
        i.plano.replace(Plano {
            tramos,
            tarjetas: cajas,
            cajas_barras: self.cajas_barras(),
            barras,
            primer_dia,
        });
        let mut nuevas: Vec<_> = nuevas.into_iter().map(|(_, t)| Some(t)).collect();
        let lugar: HashMap<_, _> = nuevas
            .iter()
            .enumerate()
            .filter_map(|(n, t)| Some((t.as_ref()?.id.clone(), n)))
            .collect();
        let mut se_van = false;
        for fila in 0..i.tarjetas.row_count() {
            let Some(antes) = i.tarjetas.row_data(fila) else {
                continue;
            };
            let ahora = match lugar.get(&antes.id).and_then(|n| nuevas[*n].take()) {
                Some(mut tarjeta) => {
                    tarjeta.salta = !antes.medida || antes.saliendo;
                    tarjeta
                }
                None => {
                    se_van = true;
                    TarjetaTareas {
                        saliendo: true,
                        recibe: false,
                        ..antes.clone()
                    }
                }
            };
            if ahora != antes {
                i.tarjetas.set_row_data(fila, ahora);
            }
        }
        for mut tarjeta in nuevas.into_iter().flatten() {
            tarjeta.salta = true;
            i.tarjetas.push(tarjeta);
        }
        if se_van {
            let yo = self.clone();
            Timer::single_shot(IRSE, move || {
                let tarjetas = &yo.0.tarjetas;
                for fila in (0..tarjetas.row_count()).rev() {
                    if tarjetas.row_data(fila).is_some_and(|t| t.saliendo) {
                        tarjetas.remove(fila);
                    }
                }
            });
        }
    }

    /// Dónde están las barras de la semana o del mes.
    fn cajas_barras(&self) -> Vec<(Id, Caja)> {
        let caja = |barra: BarraTareas| {
            let caja = Caja {
                x: barra.x,
                y: barra.y,
                ancho: barra.ancho,
                alto: barra.alto,
            };
            Some((barra.id.parse().ok()?, caja))
        };
        self.0.barras.iter().filter_map(caja).collect()
    }

    /// `dia` es el de su columna: ahí la fecha sobra, salvo si quedó de antes.
    fn tarjeta(
        &self,
        datos: &Datos,
        lista: &Lista,
        tarea: &Elemento,
        dia: Option<NaiveDate>,
    ) -> TarjetaTareas {
        let vencida = tarea.vencida(datos.hoy);
        let madre = lista.madre(tarea);
        let proyecto = datos
            .proyectos
            .iter()
            .find(|p| dia.is_none() && Some(p.id) == tarea.proyecto);
        TarjetaTareas {
            id: texto(Some(tarea.id)),
            titulo: titulo(tarea).into(),
            de: madre
                .map(|madre| format!("de {}", dentro_de(tarea, madre)))
                .unwrap_or_default()
                .into(),
            proyecto: proyecto.map(nombre_proyecto).unwrap_or_default().into(),
            fecha: if dia.is_none() || vencida {
                cuando(tarea, datos.hoy).into()
            } else {
                tarea.hora.map(formato::hora).unwrap_or_default().into()
            },
            puntos: tarea.friccion.map_or(0, |f| f.nivel().into()),
            cuenta: cuenta_de(&datos.elementos, tarea.id).into(),
            hecha: tarea.estado == Estado::Hecha,
            vencida,
            pasada: madre.is_some_and(|madre| tarea.se_pasa_de(madre)),
            medida: self.0.altos.borrow().contains_key(&tarea.id.to_string()),
            recibe: self.0.recibe.get() == Some(tarea.id),
            ..TarjetaTareas::default()
        }
    }

    // Lo demás

    fn rueda(&self, x: f32, y: f32, dx: f32, dy: f32) {
        let i = &*self.0;
        let mirada = i.mirada.get();
        let clave = {
            let plano = i.plano.borrow();
            let tramo = plano
                .tramos
                .iter()
                .find(|t| t.caja.tiene(x, y) && t.desborda() > 0.0);
            match tramo.map(|t| t.sitio) {
                Some(Sitio::Columna(destino)) => Some(destino.clave()),
                Some(Sitio::Dia(dia)) => Some(dia.to_string()),
                Some(Sitio::SinFecha) => Some(SIN_FECHA.to_owned()),
                _ => None,
            }
        };
        let agenda = mirada.vista == Vista::Semana && i.agenda.get();
        let clave = if agenda {
            Some(SIN_FECHA.into())
        } else {
            clave
        };
        if dy != 0.0
            && let Some(clave) = clave
        {
            *i.desplazos.borrow_mut().entry(clave).or_default() -= dy;
        }
        i.corrido.set((i.corrido.get() - dx).max(0.0));
        self.colocar(true);
    }

    /// Pasa a las tareas que siguen en un día de la semana, y de las últimas a
    /// las primeras.
    fn ver_mas(&self, clave: &str) {
        let i = &*self.0;
        let se_ve = {
            let plano = i.plano.borrow();
            let suyo = |t: &&Tramo| matches!(t.sitio, Sitio::Dia(dia) if dia.to_string() == clave);
            plano.tramos.iter().find(suyo).map(|t| t.fondo - t.tope)
        };
        let Some(se_ve) = se_ve else {
            return;
        };
        let en = || i.desplazos.borrow().get(clave).copied().unwrap_or(0.0);
        let antes = en();
        i.desplazos.borrow_mut().insert(clave.into(), antes + se_ve);
        self.colocar(false);
        if en() == antes {
            i.desplazos.borrow_mut().insert(clave.into(), 0.0);
            self.colocar(false);
        }
    }

    fn agregar(&self, columna: &str, titulo: &str) -> bool {
        if titulo.trim().is_empty() {
            return false;
        }
        let i = &*self.0;
        let filtros = i.mirada.get().filtros;
        let detalles = {
            let datos = i.datos.borrow();
            let Some(hoy) = datos.as_ref().map(|d| d.hoy) else {
                return false;
            };
            if let Ok(dia) = columna.parse::<NaiveDate>() {
                nucleo::Detalles {
                    proyecto: filtros.proyecto,
                    fecha: Fecha::Entrega(dia),
                    ..Default::default()
                }
            } else {
                let plano = i.plano.borrow();
                let destino = plano.tramos.iter().find_map(|t| match t.sitio {
                    Sitio::Columna(destino) if destino.clave() == columna => Some(destino),
                    _ => None,
                });
                let Some(destino) = destino else { return false };
                destino.detalles(&filtros, hoy)
            }
        };
        let creada = i
            .ctx
            .cambiar(|almacen, ahora| almacen.crear_tarea(titulo, detalles, ahora));
        if creada.is_some() {
            i.escritos.borrow_mut().remove(columna);
        }
        creada.is_some()
    }
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) -> Tablero {
    fn listas<T: Clone + 'static>() -> Vec<Rc<VecModel<T>>> {
        (0..LISTAS).map(|_| Rc::default()).collect()
    }
    let tablero = Tablero(Rc::new(Interior {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        mirada: Cell::new(Mirada {
            vista: Vista::default(),
            filtros: Filtros::default(),
            semanas: 0,
            con_rutinas: true,
        }),
        datos: RefCell::default(),
        zona: Cell::default(),
        agenda: Cell::default(),
        altos: RefCell::default(),
        filas_agenda: RefCell::default(),
        barras_agenda: RefCell::default(),
        desplazos: RefCell::default(),
        corrido: Cell::default(),
        escritos: RefCell::default(),
        plano: RefCell::default(),
        lleva: RefCell::default(),
        recibe: Cell::default(),
        por_colocar: Cell::default(),
        columnas: Rc::default(),
        tarjetas: Rc::default(),
        barras: Rc::default(),
        dias: Rc::default(),
        rutinas: listas(),
        tareas: listas(),
        rangos: Rc::default(),
        grupos: Rc::default(),
        proyectos: Rc::default(),
    }));
    let i = &tablero.0;
    let menus = ventana.global::<DatosTareas>();
    menus.set_rangos(ModelRc::from(i.rangos.clone()));
    menus.set_grupos(ModelRc::from(i.grupos.clone()));
    menus.set_proyectos(ModelRc::from(i.proyectos.clone()));
    let datos = ventana.global::<DatosTablero>();
    datos.set_columnas(ModelRc::from(i.columnas.clone()));
    datos.set_tarjetas(ModelRc::from(i.tarjetas.clone()));
    datos.set_barras(ModelRc::from(i.barras.clone()));
    datos.set_dias(ModelRc::from(i.dias.clone()));

    let t = tablero.clone();
    ctx.al_refrescar(move |_, almacen, ahora| {
        t.leer(almacen, ahora)?;
        t.colocar(false);
        Ok(())
    });

    let t = tablero.clone();
    menus.on_ver(move |vista| {
        let elegida = Vista::TODAS.into_iter().find(|v| vista == v.clave());
        t.mirar(|m| m.vista = elegida.unwrap_or_default());
    });
    let t = tablero.clone();
    menus.on_elegir_rango(move |id| {
        let elegido = Rango::TODOS.into_iter().find(|r| id == r.clave());
        t.mirar(|m| m.filtros.rango = elegido.unwrap_or_default());
    });
    let t = tablero.clone();
    menus.on_elegir_grupo(move |id| {
        let elegido = Grupo::TODOS.into_iter().find(|g| id == g.clave());
        t.mirar(|m| m.filtros.grupo = elegido.unwrap_or_default());
    });
    let t = tablero.clone();
    menus.on_elegir_proyecto(move |id| t.mirar(|m| m.filtros.proyecto = id.parse().ok()));
    let t = tablero.clone();
    menus.on_pasar(move |adelante| {
        t.mirar(|m| {
            let salto = if m.vista == Vista::Mes { 4 } else { 1 };
            m.semanas += if adelante { salto } else { -salto };
        });
    });
    let t = tablero.clone();
    menus.on_volver_a_hoy(move || t.mirar(|m| m.semanas = 0));
    let t = tablero.clone();
    menus.on_alternar_rutinas(move || {
        let mut mirada = t.0.mirada.get();
        mirada.con_rutinas = !mirada.con_rutinas;
        t.0.mirada.set(mirada);
        t.colocar(false);
    });

    let t = tablero.clone();
    menus.on_alternar_sin_fecha(move || t.mirar(|m| m.filtros.sin_fecha = !m.filtros.sin_fecha));

    let t = tablero.clone();
    datos.on_medir(move |x, y, ancho, alto, agenda| {
        let zona = Caja { x, y, ancho, alto };
        let antes = t.0.zona.replace(zona);
        let cambia = t.0.agenda.replace(agenda) != agenda;
        if cambia || (antes.ancho, antes.alto) != (ancho, alto) {
            let yo = t.clone();
            Timer::single_shot(Duration::ZERO, move || yo.colocar(true));
        }
    });
    let t = tablero.clone();
    datos.on_medida(move |id, alto| {
        let antes = t.0.altos.borrow_mut().insert(id.into(), alto);
        if antes != Some(alto) {
            t.colocar_pronto();
        }
    });
    let t = tablero.clone();
    datos.on_medida_fila(move |fila, alto| {
        let fila = usize::try_from(fila).unwrap_or_default();
        let mut altos = t.0.filas_agenda.borrow_mut();
        if altos.len() <= fila {
            altos.resize(fila + 1, 0.0);
        }
        altos[fila] = alto;
        drop(altos);
        t.colocar_pronto();
    });
    let t = tablero.clone();
    datos.on_medida_barra(move |clave, x, y, ancho, alto| {
        let caja = Caja { x, y, ancho, alto };
        let antes = t.0.barras_agenda.borrow_mut().insert(clave.into(), caja);
        if antes != Some(caja) {
            t.colocar_pronto();
        }
    });
    let t = tablero.clone();
    datos.on_rueda(move |x, y, dx, dy| t.rueda(x, y, dx, dy));
    let t = tablero.clone();
    datos.on_ver_mas(move |columna| t.ver_mas(&columna));
    let c = ctx.clone();
    datos.on_marcar(move |id| {
        if let Ok(id) = id.parse() {
            alternar(&c, id);
        }
    });
    let c = ctx.clone();
    datos.on_abrir_proyecto(move |columna| {
        let id = columna
            .strip_prefix("proyecto-")
            .and_then(|id| id.parse().ok());
        if id.is_some() {
            c.ir(Seccion::Proyectos, id);
        }
    });
    let t = tablero.clone();
    datos.on_ver_semana(move |dia| {
        let hoy = t.0.datos.borrow().as_ref().map(|d| d.hoy);
        if let (Some(hoy), Ok(dia)) = (hoy, dia.parse::<NaiveDate>()) {
            t.mirar(|m| {
                m.vista = Vista::Semana;
                m.semanas = (lunes(dia) - lunes(hoy)).num_weeks();
            });
        }
    });
    let t = tablero.clone();
    datos.on_escrito(move |columna| {
        let escritos = t.0.escritos.borrow();
        escritos
            .get(columna.as_str())
            .cloned()
            .unwrap_or_default()
            .into()
    });
    let t = tablero.clone();
    datos.on_escribir(move |columna, texto| {
        t.0.escritos
            .borrow_mut()
            .insert(columna.into(), texto.into());
    });
    let t = tablero.clone();
    datos.on_agregar(move |columna, titulo| t.agregar(&columna, &titulo));

    let t = tablero.clone();
    datos.on_tomar(move |clave, x, y, ancho, alto, raton_x, raton_y| {
        let en = Caja { x, y, ancho, alto };
        t.tomar(&clave, en, (raton_x, raton_y));
    });
    let t = tablero.clone();
    datos.on_mover(move |x, y| t.mover(x, y));
    let t = tablero.clone();
    datos.on_soltar(move || t.soltar());
    let t = tablero.clone();
    datos.on_cancelar(move || t.cancelar());
    let t = tablero.clone();
    datos.on_pasar_rutina(move |x, y| t.pasar_rutina(x, y));
    let t = tablero.clone();
    datos.on_soltar_rutina(move || t.soltar_rutina());
    tablero
}

/// El lunes de la semana que se mira.
fn base(hoy: NaiveDate, semanas: i64) -> NaiveDate {
    lunes(hoy) + chrono::TimeDelta::weeks(semanas)
}

/// "dic"
fn mes_corto(dia: NaiveDate) -> String {
    formato::mes(dia)
        .chars()
        .take(3)
        .collect::<String>()
        .to_lowercase()
}

/// "+2", o nada.
fn cuantas_mas(faltan: usize) -> SharedString {
    if faltan > 0 {
        format!("+{faltan}").into()
    } else {
        SharedString::default()
    }
}

/// "Hoy" o "M 29"
fn en_calendario(dia: NaiveDate, hoy: NaiveDate) -> String {
    if dia == hoy {
        "Hoy".into()
    } else {
        formato::corto(dia)
    }
}

fn en_tramo(tarjeta: TarjetaTareas, tramo: &Tramo, y: f32) -> TarjetaTareas {
    TarjetaTareas {
        x: tramo.x,
        y,
        ancho: tramo.ancho,
        tope: tramo.tope,
        fondo: tramo.fondo,
        ..tarjeta
    }
}

/// Como `igualar`, pero cada fila sigue siendo la misma cosa: así se desliza.
fn por_clave<T: Clone + PartialEq + 'static>(
    modelo: &VecModel<T>,
    nuevas: Vec<T>,
    clave: impl Fn(&T) -> SharedString,
) {
    let mut faltan: HashMap<_, _> = nuevas.iter().map(|n| (clave(n), n.clone())).collect();
    for fila in (0..modelo.row_count()).rev() {
        let Some(antes) = modelo.row_data(fila) else {
            continue;
        };
        match faltan.remove(&clave(&antes)) {
            Some(ahora) if ahora == antes => {}
            Some(ahora) => modelo.set_row_data(fila, ahora),
            None => {
                modelo.remove(fila);
            }
        }
    }
    let mut puestas = HashSet::new();
    for nueva in nuevas {
        let suya = clave(&nueva);
        if faltan.contains_key(&suya) && puestas.insert(suya) {
            modelo.push(nueva);
        }
    }
}
