mod atencion;

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
    time::Duration,
};

use nucleo::{
    Almacen, Columna, DetallesTarea, Id, Momento, Tarea,
    tareas::{
        enfoque::{Fase, Pomodoro},
        reglas,
    },
};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel, Weak};

use super::notas::lectura;
use crate::{
    DatosHoy, DatosNotas, FaseHoy, PanelHoy, Seccion, TareaVista, VentanaPrincipal,
    contexto::Contexto,
};

/// En el orden en que se ven.
const COLUMNAS: [Columna; 4] = [
    Columna::Bandeja,
    Columna::Hoy,
    Columna::Curso,
    Columna::Hecho,
];
/// Cada cuánto se mira el reloj con un pomodoro en marcha.
const LATIDO: Duration = Duration::from_millis(500);
/// Más puntos que estos no se distinguirían.
const MAXIMO_PUNTOS: u32 = 400;

/// Lo que la pantalla recuerda mientras la app está abierta.
#[derive(Default)]
struct Estado {
    // Los modelos se conservan y se actualizan por filas: cambiarlos enteros
    // quitaría el foco y lo que se esté escribiendo en una tarjeta.
    columnas: [Rc<VecModel<TareaVista>>; 4],
    pendientes: Rc<VecModel<TareaVista>>,
    pomodoro: RefCell<Option<Pomodoro>>,
    borrada: Cell<Option<Id>>,
    /// Sugerencias de primer paso rechazadas, hasta que se posponga otra vez.
    descartadas: RefCell<HashSet<(Id, u32)>>,
    pospuestas_de_siguiente: Cell<u32>,
    ultimo: Cell<Option<Momento>>,
    latido: Timer,
}

impl Estado {
    /// Columna y puesto de una tarea en el tablero.
    fn lugar(&self, id: &str) -> Option<(usize, usize)> {
        self.columnas.iter().enumerate().find_map(|(c, filas)| {
            let puesto = filas.iter().position(|t| t.id == id)?;
            Some((c, puesto))
        })
    }

    fn id_en(&self, columna: usize, puesto: usize) -> Option<slint::SharedString> {
        Some(self.columnas.get(columna)?.row_data(puesto)?.id)
    }
}

#[derive(Clone)]
struct Hoy {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    estado: Rc<Estado>,
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let hoy = Hoy {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        estado: Rc::default(),
    };
    let datos = ventana.global::<DatosHoy>();
    let [bandeja, del_dia, curso, hecho] = &hoy.estado.columnas;
    datos.set_bandeja(ModelRc::from(bandeja.clone()));
    datos.set_hoy(ModelRc::from(del_dia.clone()));
    datos.set_curso(ModelRc::from(curso.clone()));
    datos.set_hecho(ModelRc::from(hecho.clone()));
    datos.set_pendientes(ModelRc::from(hoy.estado.pendientes.clone()));

    let h = hoy.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| h.refrescar(ventana, almacen, ahora));

    let h = hoy.clone();
    datos.on_crear(move |titulo| h.crear(&titulo));
    let h = hoy.clone();
    datos.on_empezar_edicion(move |id| h.empezar_edicion(&id));
    let h = hoy.clone();
    datos.on_editar(move |id, titulo| h.editar(&id, &titulo));
    let h = hoy.clone();
    datos.on_borrar(move |id| h.borrar(&id));
    let h = hoy.clone();
    datos.on_deshacer(move || h.deshacer());
    let h = hoy.clone();
    datos.on_mover(move |id, columna, puesto| {
        h.mover(&id, columna as usize, usize::try_from(puesto).ok());
    });
    let h = hoy.clone();
    datos.on_mover_un_paso(move |id, dx, dy| h.mover_un_paso(&id, dx, dy));
    let h = hoy.clone();
    datos.on_enfocar_vecina(move |id, dx, dy| h.enfocar_vecina(&id, dx, dy));

    let h = hoy.clone();
    datos.on_empezar(move || h.empezar());
    let h = hoy.clone();
    datos.on_completar(move || h.completar());
    let h = hoy.clone();
    datos.on_elegir_siguiente(move |id| h.elegir_siguiente(&id));
    let h = hoy.clone();
    datos.on_guardar_paso(move |paso| h.guardar_paso(&paso));
    let h = hoy.clone();
    datos.on_descartar_paso(move || h.descartar_paso());
    let h = hoy.clone();
    datos.on_abrir_nota(move || h.abrir_nota());

    let h = hoy.clone();
    datos.on_empezar_enfoque(move || h.empezar_fase(Almacen::empezar_enfoque));
    let h = hoy.clone();
    datos.on_empezar_descanso(move || h.empezar_fase(Almacen::empezar_descanso));
    let h = hoy.clone();
    datos.on_pausar_o_seguir(move || {
        h.ctx.cambiar(Almacen::pausar_o_seguir);
    });
    let h = hoy.clone();
    datos.on_terminar_pomodoro(move || {
        h.terminar_pomodoro();
    });

    let h = hoy.clone();
    datos.on_cambiar_dia(move |id| h.cambiar_dia(&id));
    let h = hoy;
    datos.on_cerrar_dia(move || {
        if h.ctx.cambiar(Almacen::cerrar_dia).is_some() {
            h.con_datos(|d| d.set_panel(PanelHoy::Ninguno));
        }
    });
}

impl Hoy {
    fn con_datos<T: Default>(&self, usar: impl FnOnce(&DatosHoy) -> T) -> T {
        self.ventana
            .upgrade()
            .map(|ventana| usar(&ventana.global::<DatosHoy>()))
            .unwrap_or_default()
    }

    fn siguiente(&self) -> Option<Id> {
        self.con_datos(|d| d.get_siguiente().id.parse().ok())
    }

    /// Quita los avisos de lo anterior cuando la persona ya hizo otra cosa.
    fn olvidar_avisos(&self) {
        self.estado.borrada.set(None);
        self.con_datos(|d| {
            d.set_borrada("".into());
            d.set_aviso("".into());
            d.set_ofrece_descanso(false);
        });
    }

    fn crear(&self, titulo: &str) -> bool {
        let detalles = DetallesTarea::con_titulo(titulo);
        let creada = self
            .ctx
            .cambiar(|almacen, ahora| almacen.crear_tarea(detalles, ahora))
            .is_some();
        if creada {
            self.con_datos(|d| d.set_nueva("".into()));
        }
        creada
    }

    fn empezar_edicion(&self, id: &str) {
        let Some((columna, puesto)) = self.estado.lugar(id) else {
            return;
        };
        if let Some(tarea) = self.estado.columnas[columna].row_data(puesto) {
            self.con_datos(|d| {
                d.set_borrador(tarea.titulo);
                d.set_editando(tarea.id);
            });
        }
    }

    fn editar(&self, id: &str, titulo: &str) -> bool {
        let Ok(id) = id.parse::<Id>() else {
            return false;
        };
        let editada = self
            .ctx
            .cambiar(|almacen, ahora| almacen.renombrar_tarea(id, titulo, ahora));
        if editada.is_some() {
            self.con_datos(|d| d.set_editando("".into()));
        }
        editada.is_some()
    }

    fn borrar(&self, texto: &str) {
        let (Ok(id), Some((columna, puesto))) = (texto.parse::<Id>(), self.estado.lugar(texto))
        else {
            return;
        };
        let filas = &self.estado.columnas[columna];
        let titulo = filas.row_data(puesto).unwrap_or_default().titulo;
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.borrar_tarea(id, ahora))
            .is_none()
        {
            return;
        }
        self.estado.borrada.set(Some(id));
        // El foco pasa a la que ocupa su puesto, o a la última.
        let vecina = self
            .estado
            .id_en(columna, puesto.min(filas.row_count().saturating_sub(1)));
        self.con_datos(|d| {
            d.set_borrada(titulo);
            d.set_foco(vecina.unwrap_or_default());
        });
    }

    fn deshacer(&self) {
        let Some(id) = self.estado.borrada.get() else {
            return;
        };
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.restaurar_tarea(id, ahora))
            .is_some()
        {
            self.estado.borrada.set(None);
            self.con_datos(|d| {
                d.set_borrada("".into());
                d.set_foco(id.to_string().into());
            });
        }
    }

    /// `puesto` es el hueco entre tarjetas donde se suelta; sin él, al final.
    fn mover(&self, texto: &str, columna: usize, puesto: Option<usize>) {
        let (Ok(id), Some((origen, actual)), Some(&destino)) = (
            texto.parse::<Id>(),
            self.estado.lugar(texto),
            COLUMNAS.get(columna),
        ) else {
            return;
        };
        let ordenable = matches!(destino, Columna::Bandeja | Columna::Hoy);
        let puesto = puesto.filter(|_| ordenable).map(|puesto| {
            // Al salir de su puesto, las de abajo suben uno.
            puesto - usize::from(origen == columna && puesto > actual)
        });
        let igual = origen == columna && (!ordenable || puesto == Some(actual));
        if !igual
            && self
                .ctx
                .cambiar(|almacen, ahora| almacen.mover_tarea(id, destino, puesto, ahora))
                .is_some()
        {
            self.olvidar_avisos();
            if COLUMNAS[origen] == Columna::Curso && destino == Columna::Hecho {
                self.con_datos(|d| d.set_ofrece_descanso(true));
            }
        }
        self.con_datos(|d| d.set_foco(texto.into()));
    }

    fn mover_un_paso(&self, id: &str, dx: i32, dy: i32) {
        let Some((columna, puesto)) = self.estado.lugar(id) else {
            return;
        };
        if dx != 0 {
            if let Some(destino) = columna.checked_add_signed(dx as isize) {
                self.mover(id, destino, None);
            }
        } else if dy < 0 && puesto > 0 {
            self.mover(id, columna, Some(puesto - 1));
        } else if dy > 0 && puesto + 1 < self.estado.columnas[columna].row_count() {
            // El hueco que queda después de la siguiente.
            self.mover(id, columna, Some(puesto + 2));
        }
    }

    fn enfocar_vecina(&self, id: &str, dx: i32, dy: i32) {
        let Some((mut columna, puesto)) = self.estado.lugar(id) else {
            return;
        };
        let vecina = if dx == 0 {
            puesto
                .checked_add_signed(dy as isize)
                .and_then(|puesto| self.estado.id_en(columna, puesto))
        } else {
            // Salta las columnas vacías.
            loop {
                let Some(otra) = columna.checked_add_signed(dx as isize) else {
                    return;
                };
                let Some(filas) = self.estado.columnas.get(otra) else {
                    return;
                };
                columna = otra;
                if let Some(ultima) = filas.row_count().checked_sub(1) {
                    break self.estado.id_en(columna, puesto.min(ultima));
                }
            }
        };
        if let Some(vecina) = vecina {
            self.con_datos(|d| d.set_foco(vecina));
        }
    }

    fn empezar(&self) {
        let Some(id) = self.siguiente() else { return };
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.mover_tarea(id, Columna::Curso, None, ahora))
            .is_some()
        {
            self.olvidar_avisos();
            self.con_datos(|d| d.set_panel(PanelHoy::Ninguno));
        }
    }

    fn completar(&self) {
        let Some(id) = self.siguiente() else { return };
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.mover_tarea(id, Columna::Hecho, None, ahora))
            .is_some()
        {
            self.olvidar_avisos();
            self.con_datos(|d| d.set_ofrece_descanso(true));
        }
    }

    fn elegir_siguiente(&self, texto: &str) {
        let Ok(id) = texto.parse::<Id>() else { return };
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.mover_tarea(id, Columna::Hoy, Some(0), ahora))
            .is_some()
        {
            self.con_datos(|d| {
                d.set_panel(PanelHoy::Ninguno);
                d.set_foco(texto.into());
            });
        }
    }

    fn cambiar_dia(&self, texto: &str) {
        let elegida = texto.parse::<Id>().ok();
        if self
            .ctx
            .cambiar(|almacen, ahora| almacen.cambiar_dia(elegida, ahora))
            .is_some()
        {
            self.olvidar_avisos();
            self.con_datos(|d| {
                d.set_panel(PanelHoy::Ninguno);
                d.set_foco(texto.into());
            });
        }
    }

    fn guardar_paso(&self, paso: &str) -> bool {
        let Some(id) = self.siguiente() else {
            return false;
        };
        let guardado = self
            .ctx
            .cambiar(|almacen, ahora| almacen.guardar_primer_paso(id, paso, ahora))
            .is_some();
        if guardado {
            // Dejarlo vacío también es una respuesta: no se insiste.
            self.descartar_paso();
        }
        guardado
    }

    fn descartar_paso(&self) {
        if let Some(id) = self.siguiente() {
            let veces = self.estado.pospuestas_de_siguiente.get();
            self.estado.descartadas.borrow_mut().insert((id, veces));
        }
        self.con_datos(|d| {
            d.set_editando_paso(false);
            d.set_borrador_paso("".into());
        });
        self.ctx.refrescar();
    }

    /// Abre en Notas la nota de la tarea que toca; si no tiene, la crea.
    fn abrir_nota(&self) {
        let (Some(id), Some(ventana)) = (self.siguiente(), self.ventana.upgrade()) else {
            return;
        };
        let nota = self.ctx.cambiar(|almacen, ahora| {
            let tareas = almacen.tareas()?;
            let nota = tareas.iter().find(|t| t.id == id).and_then(|t| t.nota_id);
            match nota {
                // Pudo borrarse la nota y quedar la tarea.
                Some(nota) if almacen.nota(nota).is_ok() => Ok(nota),
                _ => almacen.crear_nota_de_tarea(id, ahora),
            }
        });
        if let Some(nota) = nota {
            ventana.set_seccion(Seccion::Notas);
            ventana
                .global::<DatosNotas>()
                .invoke_abrir(nota.to_string().into());
            ventana.invoke_seccion_cambiada();
        }
    }

    fn empezar_fase(&self, empezar: fn(&mut Almacen, &Momento) -> nucleo::Resultado<()>) {
        if self.ctx.cambiar(empezar).is_some() {
            self.olvidar_avisos();
            self.con_datos(|d| {
                d.set_panel(PanelHoy::Ninguno);
                d.set_viendo_tablero(false);
            });
        }
    }

    /// Termina la fase y devuelve cuál era.
    fn terminar_pomodoro(&self) -> Option<Fase> {
        let fase = self.estado.pomodoro.borrow().as_ref()?.fase;
        self.ctx.cambiar(Almacen::terminar_pomodoro)?;
        self.con_datos(|d| {
            d.set_aviso("".into());
            d.set_ofrece_descanso(matches!(fase, Fase::Enfoque(_)));
        });
        Some(fase)
    }

    /// Compara el pomodoro con el reloj. Aquí no se cuenta nada.
    fn latir(&self) {
        let ahora = Momento::ahora();
        let cumplido = match &*self.estado.pomodoro.borrow() {
            Some(pomodoro) => {
                self.con_datos(|d| mostrar_tiempo(d, pomodoro, &ahora));
                pomodoro.cumplido(ahora.utc)
            }
            None => false,
        };
        if !cumplido {
            return;
        }
        if let Some(fase) = self.terminar_pomodoro() {
            self.con_datos(|d| {
                d.set_aviso(match fase {
                    Fase::Enfoque(_) => "Terminó el enfoque.".into(),
                    Fase::Descanso if d.get_en_curso() => {
                        "Terminó el descanso. Tu tarea sigue aquí.".into()
                    }
                    Fase::Descanso => "Terminó el descanso.".into(),
                });
            });
            atencion::pedir();
        }
    }

    fn refrescar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &mut Almacen,
        ahora: &Momento,
    ) -> nucleo::Resultado<()> {
        let datos = ventana.global::<DatosHoy>();
        // Al empezar un día nuevo, lo que quedó en Hoy pasa a ser su compromiso.
        let registro = almacen.registro_de_hoy(ahora)?;
        let puede_cerrar = almacen.puede_cerrar(ahora)?;
        datos.set_cerrado(registro.cerrado());
        datos.set_puede_cerrar(puede_cerrar);
        if !puede_cerrar && datos.get_panel() == PanelHoy::Cerrar {
            datos.set_panel(PanelHoy::Ninguno);
        }
        let antes = self.estado.ultimo.replace(Some(*ahora));
        if antes.is_some_and(|antes| antes.dia != ahora.dia) {
            self.olvidar_avisos();
            datos.set_panel(PanelHoy::Ninguno);
        }

        let ajustes = almacen.ajustes()?;
        datos.set_minutos_enfoque(puntos(ajustes.minutos_enfoque));
        datos.set_minutos_descanso(puntos(ajustes.minutos_descanso));

        let tareas = almacen.tareas()?;
        self.refrescar_tablero(&datos, &tareas, ahora);
        self.refrescar_siguiente(&datos, &tareas);
        refrescar_nota(&datos, almacen, &tareas)?;
        self.refrescar_pomodoro(&datos, almacen.pomodoro()?, ahora);
        Ok(())
    }

    fn refrescar_tablero(&self, datos: &DatosHoy, tareas: &[Tarea], ahora: &Momento) {
        let en = |columna| tareas.iter().filter(move |t| t.columna == columna);
        let mut hechas: Vec<&Tarea> = tareas
            .iter()
            .filter(|t| reglas::terminada_hoy(t, ahora))
            .collect();
        hechas.sort_by_key(|t| std::cmp::Reverse(t.terminada_en));
        datos.set_hubo_hechas(!hechas.is_empty());

        let [bandeja, hoy, curso, hecho] = &self.estado.columnas;
        sincronizar(bandeja, en(Columna::Bandeja).map(vista).collect());
        sincronizar(hoy, en(Columna::Hoy).map(vista).collect());
        sincronizar(curso, en(Columna::Curso).map(vista).collect());
        sincronizar(hecho, hechas.into_iter().map(vista).collect());
        let pendientes = [Columna::Curso, Columna::Hoy, Columna::Bandeja];
        sincronizar(
            &self.estado.pendientes,
            pendientes.into_iter().flat_map(en).map(vista).collect(),
        );

        let hay_plan = hoy.row_count() + curso.row_count() > 0;
        datos.set_hay_plan(hay_plan);
        if !hay_plan && datos.get_panel() == PanelHoy::CambioDia
            || self.estado.pendientes.row_count() == 0 && datos.get_panel() == PanelHoy::Cambiar
        {
            datos.set_panel(PanelHoy::Ninguno);
        }
        if self.estado.lugar(&datos.get_seleccion()).is_none() {
            datos.set_seleccion("".into());
        }
        if self.estado.lugar(&datos.get_editando()).is_none() {
            datos.set_editando("".into());
        }
    }

    fn refrescar_siguiente(&self, datos: &DatosHoy, tareas: &[Tarea]) {
        let siguiente = reglas::propuesta(tareas);
        let vista = siguiente.map(vista).unwrap_or_default();
        if vista.id != datos.get_siguiente().id {
            datos.set_editando_paso(false);
            datos.set_borrador_paso("".into());
        }
        datos.set_hay_siguiente(siguiente.is_some());
        datos.set_siguiente(vista);
        datos.set_en_curso(siguiente.is_some_and(|t| t.columna == Columna::Curso));
        let paso = siguiente.and_then(|t| t.primer_paso.as_deref());
        datos.set_primer_paso(paso.unwrap_or_default().into());
        let veces = siguiente.map_or(0, |t| t.veces_pospuesta);
        self.estado.pospuestas_de_siguiente.set(veces);
        datos.set_sugiere_paso(siguiente.is_some_and(|t| {
            veces >= reglas::POSPUESTA_MUCHO
                && t.primer_paso.is_none()
                && !self.estado.descartadas.borrow().contains(&(t.id, veces))
        }));
    }

    fn refrescar_pomodoro(&self, datos: &DatosHoy, pomodoro: Option<Pomodoro>, ahora: &Momento) {
        datos.set_fase(match pomodoro.as_ref().map(|p| p.fase) {
            None => FaseHoy::Ninguna,
            Some(Fase::Enfoque(_)) => FaseHoy::Enfoque,
            Some(Fase::Descanso) => FaseHoy::Descanso,
        });
        if let Some(pomodoro) = &pomodoro {
            mostrar_tiempo(datos, pomodoro, ahora);
        }
        let en_marcha = pomodoro.as_ref().is_some_and(|p| !p.en_pausa());
        datos.set_en_pausa(pomodoro.is_some() && !en_marcha);
        *self.estado.pomodoro.borrow_mut() = pomodoro;

        let latido = &self.estado.latido;
        if !en_marcha {
            latido.stop();
        } else if !latido.running() {
            let hoy = self.clone();
            latido.start(TimerMode::Repeated, LATIDO, move || hoy.latir());
        }
    }
}

fn refrescar_nota(datos: &DatosHoy, almacen: &Almacen, tareas: &[Tarea]) -> nucleo::Resultado<()> {
    let en_curso = tareas.iter().find(|t| t.columna == Columna::Curso);
    let nota = match en_curso.and_then(|t| t.nota_id).map(|id| almacen.nota(id)) {
        Some(Err(nucleo::Error::NoExiste)) | None => None,
        Some(nota) => Some(nota?),
    };
    datos.set_con_nota(nota.is_some());
    let (titulo, texto) = nota.map_or_else(Default::default, |nota| {
        (nota.titulo, lectura::resumen(&nota.cuerpo))
    });
    datos.set_nota_titulo(titulo.into());
    datos.set_nota_texto(texto.into());
    Ok(())
}

fn mostrar_tiempo(datos: &DatosHoy, pomodoro: &Pomodoro, ahora: &Momento) {
    let segundos = pomodoro.minutos * 60 - pomodoro.segundos(ahora.utc);
    datos.set_minutos(puntos(pomodoro.minutos));
    datos.set_quedan(puntos(pomodoro.minutos_restantes(ahora.utc)));
    datos.set_tiempo(format!("{}:{:02}", segundos / 60, segundos % 60).into());
}

fn puntos(minutos: u32) -> i32 {
    minutos.min(MAXIMO_PUNTOS) as i32
}

fn vista(tarea: &Tarea) -> TareaVista {
    let hora = tarea.hora.map(|hora| hora.format("%H:%M").to_string());
    let minutos = (tarea.minutos_enfoque > 0).then(|| format!("{} min", tarea.minutos_enfoque));
    let detalle: Vec<String> = hora.into_iter().chain(minutos).collect();
    TareaVista {
        id: tarea.id.to_string().into(),
        titulo: tarea.titulo.as_str().into(),
        detalle: detalle.join(" · ").into(),
    }
}

/// Deja el modelo igual a `filas` tocando solo lo que cambió.
fn sincronizar(modelo: &VecModel<TareaVista>, filas: Vec<TareaVista>) {
    for i in (0..modelo.row_count()).rev() {
        let sigue = |vieja: TareaVista| filas.iter().any(|f| f.id == vieja.id);
        if !modelo.row_data(i).is_some_and(sigue) {
            modelo.remove(i);
        }
    }
    for (i, fila) in filas.into_iter().enumerate() {
        match modelo.iter().position(|vieja| vieja.id == fila.id) {
            Some(j) if j == i => {
                if modelo.row_data(i).as_ref() != Some(&fila) {
                    modelo.set_row_data(i, fila);
                }
            }
            Some(j) => {
                modelo.remove(j);
                modelo.insert(i, fila);
            }
            None => modelo.insert(i, fila),
        }
    }
}

#[cfg(test)]
pub(super) mod pruebas;
