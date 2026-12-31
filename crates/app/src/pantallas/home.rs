//! Home: los días, «Tu día» y las tres columnas.

#[path = "home_acciones.rs"]
mod acciones;
#[path = "home_dia.rs"]
mod dia;
#[path = "home_franja.rs"]
mod franja;
#[path = "home_lista.rs"]
mod lista;
#[cfg(test)]
#[path = "home_pruebas.rs"]
mod pruebas;

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

use chrono::{Days, NaiveDate};
use nucleo::{
    Almacen, Elemento, EnProceso, Estado, Friccion, Id, Momento, Proyecto, Resultado, Rutina,
    elementos::{NIVELES, casillas::casillas, reglas},
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use super::{
    rutinas_frase::al_lado,
    tareas_tarjeta::{cuenta_de, ramas},
};
use crate::{
    DatosHome, DiaHome, FilaHome, NombreDia, RutinaHome, SubtareaHome, SugerenciaHome,
    VentanaPrincipal,
    contexto::Contexto,
    formato,
    modelos::igualar,
    papeles::{self, Papel, Papeles},
};
pub use acciones::{retomar, terminar};
use dia::{Dias, SIN_FECHA};
use franja::{Cita, Franja};
use lista::Lista;

/// Lo que Home recuerda mientras la app está abierta.
#[derive(Clone)]
struct Home(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    papeles: Papeles,
    por_friccion: Cell<bool>,
    franja: RefCell<Franja>,
    /// Lo que había en proceso, para notar lo que se acaba de tomar.
    tomadas: RefCell<Option<HashSet<Id>>>,
    por_hacer: Lista,
    en_proceso: Lista,
    hechas: Lista,
    dias: Rc<VecModel<DiaHome>>,
    bloques: Rc<VecModel<NombreDia>>,
    citas: Rc<VecModel<NombreDia>>,
    rutinas: Rc<VecModel<RutinaHome>>,
    subtareas: Rc<VecModel<SubtareaHome>>,
    sugerencias: Rc<VecModel<SugerenciaHome>>,
    pomodoros: Rc<VecModel<i32>>,
    letras: Rc<VecModel<SharedString>>,
}

/// Lo que se lee de la base en cada refresco.
struct Datos {
    hoy: NaiveDate,
    elementos: Vec<Elemento>,
    rutinas: Vec<Rutina>,
    proyectos: Vec<Proyecto>,
    en_proceso: Vec<EnProceso>,
    elegida: Option<Id>,
}

impl Datos {
    fn tarea(&self, id: Id) -> Option<&Elemento> {
        self.elementos.iter().find(|tarea| tarea.id == id)
    }

    fn rutina(&self, id: Id) -> Option<&Rutina> {
        self.rutinas.iter().find(|rutina| rutina.id == id)
    }
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal, papeles: &Papeles) {
    let home = Home(Rc::new(Interior {
        ctx: ctx.clone(),
        papeles: papeles.clone(),
        por_friccion: Cell::default(),
        franja: RefCell::default(),
        tomadas: RefCell::default(),
        por_hacer: Lista::nueva(),
        en_proceso: Lista::nueva(),
        hechas: Lista::nueva(),
        dias: Rc::default(),
        bloques: Rc::default(),
        citas: Rc::default(),
        rutinas: Rc::default(),
        subtareas: Rc::default(),
        sugerencias: Rc::default(),
        pomodoros: Rc::default(),
        letras: Rc::default(),
    }));
    let datos = ventana.global::<DatosHome>();
    datos.set_por_hacer(home.0.por_hacer.modelo());
    datos.set_en_proceso(home.0.en_proceso.modelo());
    datos.set_hechas(home.0.hechas.modelo());
    datos.set_dias(ModelRc::from(home.0.dias.clone()));
    datos.set_bloques(ModelRc::from(home.0.bloques.clone()));
    datos.set_citas(ModelRc::from(home.0.citas.clone()));
    datos.set_rutinas_del_dia(ModelRc::from(home.0.rutinas.clone()));
    datos.set_subtareas(ModelRc::from(home.0.subtareas.clone()));
    datos.set_sugerencias(ModelRc::from(home.0.sugerencias.clone()));
    datos.set_pomodoros(ModelRc::from(home.0.pomodoros.clone()));
    datos.set_letras(ModelRc::from(home.0.letras.clone()));

    let h = home.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        h.refrescar(&ventana.global::<DatosHome>(), almacen, ahora)
    });
    acciones::conectar(&home, ventana);
}

impl Home {
    fn refrescar(&self, ui: &DatosHome, almacen: &mut Almacen, ahora: &Momento) -> Resultado<()> {
        let h = &self.0;
        let en_proceso = almacen.en_proceso(ahora)?;
        let datos = Datos {
            hoy: ahora.dia,
            elementos: almacen.elementos()?,
            rutinas: almacen.rutinas()?,
            proyectos: almacen.proyectos()?,
            elegida: h.ctx.elegida(&en_proceso).map(|una| una.id),
            en_proceso,
        };
        // Al tomar algo se vuelve a hoy, que es donde está.
        let tomadas: HashSet<Id> = datos.en_proceso.iter().map(|una| una.id).collect();
        let antes = h.tomadas.replace(Some(tomadas.clone()));
        if antes.is_some_and(|antes| !tomadas.is_subset(&antes)) {
            ui.set_dia(0);
        }
        let dias = Dias::de(&datos.elementos, ahora.dia);
        self.cabecera(ui, &dias, ahora);
        self.tu_dia(ui, &dias, &datos, almacen, ahora)?;
        self.listas(ui, &dias, &datos);
        self.la_elegida(ui, &datos);
        self.sin_nada_en_proceso(ui, &dias, ahora.dia);
        self.pomodoros(ui, almacen, ahora.dia)?;
        ui.set_tope(almacen.ajustes()?.en_proceso as i32);
        Ok(())
    }

    fn cabecera(&self, ui: &DatosHome, dias: &Dias, ahora: &Momento) {
        let filas = (0..=SIN_FECHA).map(|lugar| {
            let dia = fecha_de(lugar, ahora.dia);
            let cuantas = dias.todas(lugar).len();
            let nombre = match (lugar, dia) {
                (0, _) => "Hoy".into(),
                (_, Some(dia)) => formato::largo(dia),
                (_, None) => "Sin fecha".into(),
            };
            DiaHome {
                nombre: dia.map_or("Sin fecha".into(), formato::corto).into(),
                puntos: cuantas.min(3) as i32,
                dicho: format!("{nombre}, {cuantas} tareas").into(),
            }
        });
        igualar(&self.0.dias, filas);

        let lugar = ui.get_dia() as usize;
        let es_hoy = se_ve_hoy(lugar);
        let mirado = fecha_de(lugar, ahora.dia).unwrap_or(ahora.dia);
        ui.set_titulo(formato::largo(mirado).into());
        let reloj = es_hoy.then(|| formato::hora(ahora.hora));
        ui.set_reloj(reloj.unwrap_or_default().into());
        let nombre = match (lugar, fecha_de(lugar, ahora.dia)) {
            (0, _) => "Por hacer".into(),
            (_, Some(dia)) => formato::largo(dia),
            (_, None) => "Sin fecha".into(),
        };
        ui.set_nombre_dia(nombre.into());
    }

    fn tu_dia(
        &self,
        ui: &DatosHome,
        dias: &Dias,
        datos: &Datos,
        almacen: &Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        let lugar = ui.get_dia() as usize;
        let es_hoy = se_ve_hoy(lugar);
        let mirado = fecha_de(lugar, datos.hoy)
            .filter(|_| !es_hoy)
            .unwrap_or(datos.hoy);
        let tareas = dias.todas(if es_hoy { 0 } else { lugar });
        let mut citas: Vec<Cita> = tareas
            .iter()
            .filter_map(|t| Some((t.id, t.titulo.clone(), t.hora?)))
            .chain(
                datos
                    .rutinas
                    .iter()
                    .filter(|r| r.toca(mirado) && !(es_hoy && r.hecha(mirado)))
                    .filter_map(|r| Some((r.id, r.nombre.clone(), r.hora?))),
            )
            .map(|(id, nombre, hora)| Cita {
                minuto: franja::minuto(hora),
                nombre,
                elegida: es_hoy && datos.elegida == Some(id),
            })
            .collect();
        citas.sort_by_key(|cita| cita.minuto);

        let minuto = es_hoy.then(|| franja::minuto(ahora.hora));
        let tramos = if es_hoy {
            almacen.tramos_del_dia(datos.hoy, ahora)?
        } else {
            Vec::new()
        };
        let resumen: Vec<String> = citas
            .iter()
            .filter(|cita| cita.minuto >= minuto.unwrap_or(0))
            .map(|cita| format!("{} a las {}", cita.nombre, franja::reloj(cita.minuto)))
            .collect();
        ui.set_resumen(format!("{}. {}", formato::largo(mirado), resumen.join(", ")).into());

        let franja = Franja::nueva(minuto, &tramos, citas);
        ui.set_hoy_se_ve(es_hoy);
        ui.set_ahora(franja::minuto(ahora.hora));
        ui.set_filas(franja.filas);
        let total = if franja.total > 0 {
            format!("{} en pomodoro", franja::dura(franja.total))
        } else {
            String::new()
        };
        ui.set_total(total.into());
        ui.set_manana(formato::corto(mirado + Days::new(1)).into());
        igualar(
            &self.0.bloques,
            franja.bloques.iter().map(|b| NombreDia {
                nombre: b.nombres[0].as_str().into(),
                mas: match b.nombres.len() {
                    1 => SharedString::default(),
                    varios => format!("+{}", varios - 1).into(),
                },
                fila: 0,
                x: b.x,
                ancho: b.ancho,
                minuto: b.desde,
            }),
        );
        igualar(
            &self.0.citas,
            franja.etiquetas.iter().map(|e| NombreDia {
                nombre: e.nombre.as_str().into(),
                mas: SharedString::default(),
                fila: e.fila,
                x: e.x,
                ancho: e.ancho,
                minuto: e.minuto,
            }),
        );
        if *self.0.franja.borrow() != franja {
            self.0.franja.replace(franja);
            ui.set_version(ui.get_version().wrapping_add(1));
        }
        Ok(())
    }

    fn listas(&self, ui: &DatosHome, dias: &Dias, datos: &Datos) {
        let (h, hoy) = (&self.0, datos.hoy);
        let hecha = |id: &str| {
            id.parse().is_ok_and(|id| {
                let tarea = datos.tarea(id);
                tarea.is_some_and(|t| t.estado == Estado::Hecha)
                    || datos.rutina(id).is_some_and(|r| r.hecha(hoy))
            })
        };
        let lugar = ui.get_dia() as usize;
        let por_friccion = h.por_friccion.get();
        let filas: Vec<_> = dias
            .por_hacer(lugar, hoy, por_friccion)
            .into_iter()
            .map(|t| por_hacer(t, hoy, por_friccion))
            .collect();
        ui.set_cuantas(filas.len() as i32);
        ui.set_por_friccion(por_friccion);
        h.por_hacer.poner(lugar, filas, hecha);

        let rutinas = fecha_de(lugar, hoy).filter(|_| lugar > 0).map(|dia| {
            let suyas = datos.rutinas.iter().filter(move |r| r.toca(dia));
            suyas.map(|r| RutinaHome {
                nombre: r.nombre.as_str().into(),
                hora: r.hora.map(formato::hora).unwrap_or_default().into(),
            })
        });
        igualar(&h.rutinas, rutinas.into_iter().flatten());

        let filas: Vec<_> = datos
            .en_proceso
            .iter()
            .filter_map(|una| en_proceso(una.id, datos))
            .collect();
        let elegida = filas.iter().position(|fila| fila.elegida);
        ui.set_ocupadas(filas.len() as i32);
        ui.set_lugar_elegida(elegida.map_or(-1, |i| i as i32));
        let cual = elegida.map(|i| filas[i].id.clone());
        ui.set_elegida(cual.unwrap_or_default());
        h.en_proceso.poner(0, filas, hecha);

        let filas: Vec<_> = dias.hechas.iter().map(|t| fila(t.id, &t.titulo)).collect();
        ui.set_cuantas_hechas(filas.len() as i32);
        h.hechas.poner(0, filas, |_| false);
    }

    /// El recuadro con la nota de la elegida.
    fn la_elegida(&self, ui: &DatosHome, datos: &Datos) {
        let Some(id) = datos.elegida else {
            igualar(&self.0.subtareas, []);
            return;
        };
        let (papel, de_donde, proyecto, hijas) = if let Some(tarea) = datos.tarea(id) {
            let nombre = |id| datos.proyectos.iter().find(|p| p.id == id);
            let proyecto = tarea.proyecto.and_then(nombre).map(|p| p.nombre.as_str());
            let madre = tarea.padre.and_then(|id| datos.tarea(id));
            let de_donde = match (madre, proyecto) {
                (Some(madre), _) => format!("de {}", madre.titulo),
                (None, Some(_)) => String::new(),
                (None, None) => "Nota".into(),
            };
            let familia = reglas::Familia::de(&datos.elementos);
            let papel = de_tarea(tarea, familia.nivel(tarea));
            (papel, de_donde, proyecto, ramas(&datos.elementos, id))
        } else if let Some(rutina) = datos.rutina(id) {
            (de_rutina(rutina), "Nota".into(), None, Vec::new())
        } else {
            return;
        };
        self.0.papeles.poner(papeles::HOME, papel);
        ui.set_de_donde(de_donde.into());
        ui.set_proyecto(proyecto.unwrap_or_default().into());

        // Las casillas de una tarea ya están entre sus subtareas.
        let sueltas = if papel.sin_casillas {
            Vec::new()
        } else {
            casillas(papel.texto)
        };
        let con_texto = sueltas.iter().filter(|c| !c.titulo.is_empty());
        let (total, hechas) = con_texto
            .map(|c| c.hecha)
            .chain(hijas.iter().map(|r| r.tarea.estado == Estado::Hecha))
            .fold((0, 0), |(n, si), hecha| (n + 1, si + i32::from(hecha)));
        ui.set_pasos(total);
        ui.set_pasos_hechos(hechas);
        igualar(
            &self.0.subtareas,
            hijas.iter().map(|rama| SubtareaHome {
                id: rama.tarea.id.to_string().into(),
                nombre: nombre(&rama.tarea.titulo),
                subtitulo: rama.empieza.into(),
                hecha: rama.tarea.estado == Estado::Hecha,
                nivel: rama.nivel as i32,
            }),
        );
    }

    fn sin_nada_en_proceso(&self, ui: &DatosHome, dias: &Dias, hoy: NaiveDate) {
        let hay_hechas = !dias.hechas.is_empty();
        let todas = dias.todas(0);
        let de_hoy: Vec<_> = todas
            .iter()
            .copied()
            .filter(|t| t.estado != Estado::Proceso && t.para_hoy(hoy))
            .collect();
        let (pregunta, de, sugeridas) = if de_hoy.is_empty() {
            let pregunta = if hay_hechas {
                "Por hoy, todo listo"
            } else {
                "¿Qué quieres hacer hoy?"
            };
            (pregunta, "Sin fecha", dias.todas(SIN_FECHA).to_vec())
        } else if hay_hechas {
            ("¿Con cuál sigues?", "Para hoy", de_hoy)
        } else {
            ("¿Con cuál empiezas?", "Para hoy", de_hoy)
        };
        ui.set_pregunta(pregunta.into());
        ui.set_de_sugerencias(de.into());
        igualar(
            &self.0.sugerencias,
            sugeridas.iter().take(3).map(|t| SugerenciaHome {
                id: t.id.to_string().into(),
                nombre: nombre(&t.titulo),
            }),
        );
    }

    fn pomodoros(&self, ui: &DatosHome, almacen: &Almacen, hoy: NaiveDate) -> Resultado<()> {
        let primero = hoy - Days::new(6);
        let por_dia = almacen.pomodoros_por_dia(primero, hoy)?;
        let cuantos = |dia: NaiveDate| por_dia.get(&dia).copied().unwrap_or(0) as i32;
        let semana = || primero.iter_days().take(7);
        igualar(&self.0.pomodoros, semana().map(|dia| cuantos(dia).min(8)));
        igualar(
            &self.0.letras,
            semana().map(|dia| {
                formato::corto(dia)
                    .chars()
                    .take(1)
                    .collect::<String>()
                    .into()
            }),
        );
        ui.set_pomodoros_hoy(cuantos(hoy));
        Ok(())
    }
}

/// Con «Sin fecha» también se ve el día de hoy.
fn se_ve_hoy(lugar: usize) -> bool {
    lugar == 0 || lugar == SIN_FECHA
}

/// El día de ese lugar de la tira. Nada si es «Sin fecha».
fn fecha_de(lugar: usize, hoy: NaiveDate) -> Option<NaiveDate> {
    (lugar < SIN_FECHA).then(|| hoy + Days::new(lugar as u64))
}

fn nombre(titulo: &str) -> SharedString {
    if titulo.is_empty() {
        "Sin título"
    } else {
        titulo
    }
    .into()
}

fn fila(id: Id, titulo: &str) -> FilaHome {
    FilaHome {
        id: id.to_string().into(),
        nombre: nombre(titulo),
        ..FilaHome::default()
    }
}

fn por_hacer(tarea: &Elemento, hoy: NaiveDate, por_friccion: bool) -> FilaHome {
    let ayer = tarea.vencida(hoy);
    let (lado, tenue) = match (ayer, tarea.hora) {
        (true, _) => ("ayer".into(), false),
        (_, Some(hora)) => (formato::hora(hora), false),
        _ if por_friccion => {
            let friccion = match tarea.friccion {
                Some(Friccion::Facil) => "fácil",
                Some(Friccion::Normal) | None => "normal",
                Some(Friccion::Dificil) => "difícil",
            };
            (friccion.into(), true)
        }
        _ => (String::new(), false),
    };
    FilaHome {
        ayer,
        lado: lado.into(),
        tenue,
        ..fila(tarea.id, &tarea.titulo)
    }
}

fn en_proceso(id: Id, datos: &Datos) -> Option<FilaHome> {
    let elegida = datos.elegida == Some(id);
    if let Some(rutina) = datos.rutina(id) {
        return Some(FilaHome {
            elegida,
            lado: al_lado(rutina, datos.hoy).into(),
            ..fila(id, &rutina.nombre)
        });
    }
    let tarea = datos.tarea(id)?;
    let ayer = tarea.vencida(datos.hoy);
    let lado = match tarea.hora {
        _ if ayer => "ayer".into(),
        Some(hora) => formato::hora(hora),
        None if elegida => String::new(),
        None => cuenta_de(&datos.elementos, id),
    };
    Some(FilaHome {
        elegida,
        ayer,
        lado: lado.into(),
        ..fila(id, &tarea.titulo)
    })
}

/// En el último nivel las casillas no son subtareas, así que se ven en la nota.
fn de_tarea(tarea: &Elemento, nivel: usize) -> Papel<'_> {
    Papel {
        id: tarea.id,
        es_rutina: false,
        texto: &tarea.texto,
        sin_casillas: nivel + 1 < NIVELES,
        tamano: 14.0,
    }
}

fn de_rutina(rutina: &Rutina) -> Papel<'_> {
    Papel {
        id: rutina.id,
        es_rutina: true,
        texto: &rutina.texto,
        sin_casillas: false,
        tamano: 14.0,
    }
}
