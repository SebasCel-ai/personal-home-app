//! El pomodoro. El tiempo sale del reloj, así que suspender el equipo no lo
//! daña: aquí solo se mira cuánto falta.

#[path = "pomodoro_luna.rs"]
mod luna;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use editor::analisis::{Tipo, analizar};
use nucleo::{
    Almacen, Elemento, Estado, Id, Momento, Pomodoro, Resultado, Rutina,
    elementos::{
        casillas::{casillas, pelar},
        reglas,
    },
    pomodoro::Fase,
};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use super::{home, texto};
use crate::{
    DatosPomodoro, FasePomodoro, PasoPomodoro, TareaPomodoro, VentanaPrincipal, contexto::Contexto,
    modelos::igualar, reloj, residente,
};

/// Cada cuánto se mira el reloj: así ningún segundo se salta.
const TIC: Duration = Duration::from_millis(250);
const PASO: i32 = 5;

#[derive(Clone)]
struct Pantalla(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    /// El que está en marcha, como quedó en el último refresco.
    actual: RefCell<Option<Pomodoro>>,
    /// Lo elegido para el próximo.
    minutos: Cell<u32>,
    incluidas: RefCell<Vec<Id>>,
    desplegada: Cell<Option<Id>>,
    /// Lo último que se dibujó de la luna.
    llenos: Cell<Option<u32>>,
    ya_abrio: Cell<bool>,
    tareas: Rc<VecModel<TareaPomodoro>>,
    pasos: Rc<VecModel<PasoPomodoro>>,
    tic: Timer,
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let pantalla = Pantalla(Rc::new(Interior {
        ctx: ctx.clone(),
        actual: RefCell::default(),
        minutos: Cell::new(25),
        incluidas: RefCell::default(),
        desplegada: Cell::default(),
        llenos: Cell::default(),
        ya_abrio: Cell::default(),
        tareas: Rc::default(),
        pasos: Rc::default(),
        tic: Timer::default(),
    }));
    let ui = ventana.global::<DatosPomodoro>();
    ui.set_tareas(ModelRc::from(pantalla.0.tareas.clone()));
    ui.set_pasos(ModelRc::from(pantalla.0.pasos.clone()));
    ui.set_llena(luna::dibujo(0.0));
    ui.set_ondas(ModelRc::new(VecModel::from(luna::ondas())));

    let p = pantalla.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        p.refrescar(&ventana.global::<DatosPomodoro>(), almacen, ahora)
    });
    let (p, v) = (pantalla.clone(), ventana.as_weak());
    pantalla.0.tic.start(TimerMode::Repeated, TIC, move || {
        // Que pasó a otro escritorio no llega como evento.
        p.0.ctx.mirar_ventana();
        if let Some(ventana) = v.upgrade() {
            p.mirar_el_reloj(&ventana.global::<DatosPomodoro>());
        }
    });
    acciones(&pantalla, ventana, &ui);
}

fn acciones(pantalla: &Pantalla, ventana: &VentanaPrincipal, ui: &DatosPomodoro) {
    let (p, v) = (pantalla.clone(), ventana.as_weak());
    ui.on_abrir(move |x, y| {
        let Some(ventana) = v.upgrade() else { return };
        let ui = ventana.global::<DatosPomodoro>();
        if p.0.actual.borrow().is_none() {
            p.preparar();
        }
        ui.set_desde_x(x);
        ui.set_desde_y(y);
        ui.set_abierto(true);
        p.0.ctx.refrescar();
    });
    let (p, v) = (pantalla.clone(), ventana.as_weak());
    ui.on_cerrar(move || {
        // Mientras corre, solo sale quien pausa.
        if let Some(ventana) = v.upgrade()
            && p.fase() != FasePomodoro::Corre
        {
            ventana.global::<DatosPomodoro>().set_abierto(false);
        }
    });
    let p = pantalla.clone();
    ui.on_empezar(move || {
        let (minutos, tareas) = (p.0.minutos.get(), p.0.incluidas.borrow().clone());
        p.0.desplegada.set(tareas.first().copied());
        p.0.ctx
            .cambiar(|almacen, ahora| almacen.empezar_pomodoro(minutos, &tareas, ahora));
    });
    let p = pantalla.clone();
    ui.on_pausar(move || {
        p.0.ctx.cambiar(Almacen::pausar_pomodoro);
    });
    let p = pantalla.clone();
    ui.on_seguir(move || {
        let tareas = p.0.actual.borrow().as_ref().map(|a| a.tareas.clone());
        let tareas = tareas.unwrap_or_default();
        if !p.0.desplegada.get().is_some_and(|id| tareas.contains(&id)) {
            p.0.desplegada.set(tareas.first().copied());
        }
        p.0.ctx.cambiar(Almacen::seguir_pomodoro);
    });
    let p = pantalla.clone();
    ui.on_terminar(move || {
        p.0.ctx.cambiar(Almacen::terminar_pomodoro);
        p.preparar();
        p.0.ctx.refrescar();
    });
    let p = pantalla.clone();
    ui.on_cambiar_minutos(move |cuantos| {
        let minutos = p.0.minutos.get() as i32 + cuantos.signum() * PASO;
        p.0.minutos.set(minutos.clamp(10, 90) as u32);
        p.0.ctx.refrescar();
    });
    let p = pantalla.clone();
    ui.on_alternar(move |id| {
        let Ok(id) = id.parse::<Id>() else { return };
        let dentro = p.0.incluidas.borrow().contains(&id);
        if dentro {
            p.0.incluidas.borrow_mut().retain(|otra| *otra != id);
        } else {
            p.0.incluidas.borrow_mut().push(id);
        }
        p.0.ctx.refrescar();
    });
    let p = pantalla.clone();
    ui.on_desplegar(move |id| {
        let id = id.parse::<Id>().ok();
        let otra = id.filter(|id| p.0.desplegada.get() != Some(*id));
        p.0.desplegada.set(otra);
        p.0.ctx.refrescar();
    });
    let c = pantalla.0.ctx.clone();
    ui.on_marcar(move |id, hecha| {
        let Ok(id) = id.parse() else { return };
        if hecha {
            home::terminar(&c, id);
        } else {
            c.tomar(id);
        }
    });
    let c = pantalla.0.ctx.clone();
    ui.on_marcar_paso(move |id, casilla, hecho| {
        let Ok(id) = id.parse::<Id>() else { return };
        c.cambiar(|almacen, ahora| {
            let Ok(casilla) = usize::try_from(casilla) else {
                let estado = if hecho {
                    Estado::Hecha
                } else {
                    Estado::Pendiente
                };
                almacen.cambiar_estado(id, estado, ahora)?;
                return Ok(());
            };
            let rutina = almacen.rutinas()?.into_iter().find(|r| r.id == id);
            if let Some(rutina) = rutina {
                let texto = con_casilla(&rutina.texto, casilla, hecho);
                almacen.guardar_texto_rutina(id, &texto, ahora)
            } else {
                let texto = con_casilla(&almacen.elemento(id)?.texto, casilla, hecho);
                almacen.guardar_texto(id, &texto, ahora)
            }
        });
    });
}

impl Pantalla {
    fn fase(&self) -> FasePomodoro {
        match &*self.0.actual.borrow() {
            None => FasePomodoro::Quieto,
            Some(p) if p.fase == Fase::Descanso => FasePomodoro::Descanso,
            Some(p) if p.en_pausa() => FasePomodoro::Pausa,
            Some(_) => FasePomodoro::Corre,
        }
    }

    /// Deja listo el próximo: con todo lo que está en proceso y lo que dure
    /// según Ajustes.
    fn preparar(&self) {
        let listo = self.0.ctx.leer(|almacen, ahora| {
            let ids = almacen
                .en_proceso(ahora)?
                .iter()
                .map(|una| una.id)
                .collect();
            Ok((ids, almacen.ajustes()?.trabajo))
        });
        if let Some((ids, minutos)) = listo {
            self.0.incluidas.replace(ids);
            self.0.minutos.set(minutos);
            self.0.desplegada.set(None);
        }
    }

    /// Cambia el tiempo que se ve y, si se acabó, pasa a lo que sigue.
    fn mirar_el_reloj(&self, ui: &DatosPomodoro) {
        if !matches!(self.fase(), FasePomodoro::Corre | FasePomodoro::Descanso) {
            return;
        }
        if self.0.ctx.se_ve() {
            self.mostrar_tiempo(ui, &reloj::ahora());
        }
        let restan = self.0.actual.borrow().as_ref().map(|p| {
            let ahora = reloj::ahora();
            p.segundos_restantes(ahora.utc)
        });
        if restan != Some(0) {
            return;
        }
        let escondida = !self.0.ctx.se_ve();
        let Some(avance) = self.0.ctx.cambiar(Almacen::avanzar_pomodoro) else {
            return;
        };
        // Con el equipo suspendido pueden terminar los dos a la vez.
        if escondida && avance.termino_descanso {
            residente::avisar(
                "Se acabó el descanso",
                "Abre Moon para empezar otro pomodoro",
            );
        } else if escondida && avance.termino_trabajo {
            residente::avisar("Terminaste. Descansa", "Se acabó el pomodoro");
        }
        if avance.termino_descanso {
            self.preparar();
            self.0.ctx.refrescar();
            if !ui.get_abierto() {
                self.0.ctx.avisar("Se acabó el descanso");
            }
        }
    }

    fn mostrar_tiempo(&self, ui: &DatosPomodoro, ahora: &Momento) {
        let actual = self.0.actual.borrow();
        let (quedan, avance) = match &*actual {
            None => (self.0.minutos.get() * 60, 0.0),
            Some(p) => {
                let quedan = p.segundos_restantes(ahora.utc);
                let falta = quedan as f32 / (p.minutos * 60) as f32;
                // En el descanso se vacía.
                let avance = match p.fase {
                    Fase::Trabajo => 1.0 - falta,
                    Fase::Descanso => falta,
                };
                (quedan, avance)
            }
        };
        let [minutos, segundos] = [quedan / 60, quedan % 60].map(|n| format!("{n:02}"));
        ui.set_quedan(format!("{minutos}:{segundos}").into());
        ui.set_minutos(minutos.into());
        ui.set_segundos(segundos.into());
        ui.set_por_ciento((avance * 100.0).round() as i32);
        // La luna tiene menos cuadros que esto: solo se rehace si cambia.
        let paso = (avance * 10_000.0) as u32;
        if self.0.llenos.replace(Some(paso)) != Some(paso) {
            ui.set_luna(luna::dibujo(avance));
        }
    }

    fn refrescar(
        &self,
        ui: &DatosPomodoro,
        almacen: &mut Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        self.0.actual.replace(almacen.pomodoro()?);
        // Al abrir la app con uno corriendo, sigue bloqueada.
        if !self.0.ya_abrio.replace(true) {
            self.0.minutos.set(almacen.ajustes()?.trabajo);
            if self.fase() == FasePomodoro::Corre {
                let actual = self.0.actual.borrow();
                let primera = actual.as_ref().and_then(|p| p.tareas.first().copied());
                self.0.desplegada.set(primera);
                ui.set_abierto(true);
            }
        }
        let fase = self.fase();
        ui.set_fase(fase);
        self.mostrar_tiempo(ui, ahora);

        let elementos = almacen.elementos()?;
        let rutinas = almacen.rutinas()?;
        let ids: Vec<Id> = match &*self.0.actual.borrow() {
            Some(p) => p.tareas.clone(),
            None => almacen
                .en_proceso(ahora)?
                .iter()
                .map(|una| una.id)
                .collect(),
        };
        // Lo que se terminó ya no entra en el próximo.
        if fase == FasePomodoro::Quieto {
            self.0.incluidas.borrow_mut().retain(|id| ids.contains(id));
            // Van en el orden en que se tomaron.
            let mut incluidas = self.0.incluidas.borrow_mut();
            incluidas.sort_by_key(|id| ids.iter().position(|otro| otro == id));
        }
        let incluidas = self.0.incluidas.borrow();
        let tareas = ids.iter().filter_map(|id| {
            let tarea = elementos.iter().find(|t| t.id == *id);
            let rutina = rutinas.iter().find(|r| r.id == *id);
            let (nombre, hecha) = match (tarea, rutina) {
                (Some(tarea), _) => (&tarea.titulo, tarea.estado == Estado::Hecha),
                (None, Some(rutina)) => (&rutina.nombre, rutina.hecha(ahora.dia)),
                (None, None) => return None,
            };
            Some(TareaPomodoro {
                id: id.to_string().into(),
                nombre: nombre.as_str().into(),
                hecha,
                incluida: fase != FasePomodoro::Quieto || incluidas.contains(id),
            })
        });
        igualar(&self.0.tareas, tareas);

        let desplegada = self.0.desplegada.get();
        let desplegada = desplegada.filter(|id| fase != FasePomodoro::Quieto && ids.contains(id));
        ui.set_desplegada(texto(desplegada));
        let tarea = elementos.iter().find(|t| Some(t.id) == desplegada);
        let rutina = rutinas.iter().find(|r| Some(r.id) == desplegada);
        let (nota, pasos) = match (tarea, rutina) {
            (Some(tarea), _) => (tarea.texto.as_str(), de_tarea(tarea, &elementos)),
            (None, Some(rutina)) => (rutina.texto.as_str(), de_rutina(rutina)),
            (None, None) => ("", Vec::new()),
        };
        ui.set_texto(prosa(nota).into());
        igualar(&self.0.pasos, pasos);
        Ok(())
    }
}

fn de_tarea(tarea: &Elemento, elementos: &[Elemento]) -> Vec<PasoPomodoro> {
    if tarea.padre.is_some() {
        return de_casillas(tarea.id, &tarea.texto);
    }
    let mut anterior = "";
    let hijas = reglas::subtareas(elementos, tarea.id);
    let paso = |t: &&'_ Elemento| PasoPomodoro {
        id: t.id.to_string().into(),
        casilla: -1,
        nombre: t.titulo.as_str().into(),
        subtitulo: t.subtitulo.as_str().into(),
        hecho: t.estado == Estado::Hecha,
    };
    let mut pasos: Vec<_> = hijas.iter().map(paso).collect();
    for (fila, hija) in pasos.iter_mut().zip(&hijas) {
        if hija.subtitulo == anterior {
            fila.subtitulo = Default::default();
        }
        anterior = &hija.subtitulo;
    }
    pasos
}

fn de_rutina(rutina: &Rutina) -> Vec<PasoPomodoro> {
    de_casillas(rutina.id, &rutina.texto)
}

fn de_casillas(id: Id, texto: &str) -> Vec<PasoPomodoro> {
    let con_texto =
        |(_, casilla): &(usize, nucleo::elementos::casillas::Casilla)| !casilla.titulo.is_empty();
    casillas(texto)
        .into_iter()
        .enumerate()
        .filter(con_texto)
        .map(|(i, casilla)| PasoPomodoro {
            id: id.to_string().into(),
            casilla: i as i32,
            nombre: casilla.titulo.into(),
            subtitulo: Default::default(),
            hecho: casilla.hecha,
        })
        .collect()
}

/// El texto con esa casilla marcada o sin marcar.
fn con_casilla(texto: &str, cual: usize, hecha: bool) -> String {
    let Some(casilla) = casillas(texto).into_iter().nth(cual) else {
        return texto.to_owned();
    };
    let mut lineas: Vec<String> = texto.split('\n').map(str::to_owned).collect();
    let marca = casilla.marca..casilla.marca + 1;
    lineas[casilla.linea].replace_range(marca, if hecha { "x" } else { " " });
    lineas.join("\n")
}

/// Los párrafos, títulos y citas, seguidos y sin signos.
fn prosa(texto: &str) -> String {
    let lineas: Vec<&str> = texto.split('\n').collect();
    let suyas = analizar(&lineas).into_iter().zip(&lineas);
    let limpias: Vec<String> = suyas
        .filter(|(linea, _)| matches!(linea.tipo, Tipo::Parrafo | Tipo::Titulo(_) | Tipo::Cita))
        .map(|(_, linea)| pelar(linea.trim_start_matches('>')))
        .filter(|linea| !linea.is_empty())
        .collect();
    limpias.join(" ")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_prosa_deja_fuera_listas_y_codigo() {
        let texto =
            "## Qué es\nUna **nota** corta.\n\n- uno\n- [ ] dos\n> Una cita\n```\nlet x;\n```";
        assert_eq!(prosa(texto), "Qué es Una nota corta. Una cita");
    }

    #[test]
    fn marcar_un_paso_solo_cambia_su_casilla() {
        let texto = "Hola\n- [ ] uno\n- [x] dós\n";
        assert_eq!(con_casilla(texto, 1, false), "Hola\n- [ ] uno\n- [ ] dós\n");
        assert_eq!(con_casilla(texto, 0, true), "Hola\n- [x] uno\n- [x] dós\n");
        assert_eq!(con_casilla(texto, 9, true), texto);
    }
}
