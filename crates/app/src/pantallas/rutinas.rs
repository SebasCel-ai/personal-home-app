//! Rutinas: la tabla de los últimos días, la que se edita y la que se crea.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{Almacen, DiasSemana, Id, Momento, Repeticion, Resultado, Rutina, rutinas::EstadoDia};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};

use super::{
    rutinas_frase::{LETRAS, Leida, anunciar, boton, cada, del_mes, dia_semana, leer, proximos},
    rutinas_repetir::{self as repetir, Elegido, Paso},
    tareas_selector::{HoraEscrita, repetir_toque},
    texto,
};
use crate::{
    DatosRutinas, DiaElegible, DiaRutina, DiaTabla, FilaRutina, Navegacion, PasoRutina, Seccion,
    VentanaPrincipal,
    contexto::{Contexto, Escrito},
    formato,
    modelos::igualar,
    reloj,
};

#[cfg(test)]
#[path = "rutinas_pruebas.rs"]
mod pruebas;

/// Los de la tabla más ancha.
const DIAS: u64 = 14;

#[derive(Clone)]
struct Rutinas(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    /// Sigue siendo la misma después de borrarla: si se deshace, vuelve abierta.
    abierta: Cell<Option<Id>>,
    /// Cómo se llamaba al abrirla.
    original: RefCell<String>,
    /// Cuántos días antes de hoy termina la tabla.
    atras: Cell<u64>,
    /// El último día que se ve. Si pasa la medianoche, lo que se toca sigue siendo
    /// lo que está a la vista.
    ultimo: Cell<NaiveDate>,
    /// La hora mientras se escribe, de la que se edita o de la nueva.
    hora: Cell<Option<HoraEscrita>>,
    /// Cómo se repite la que se está creando.
    nueva: Cell<Option<Repeticion>>,
    /// Los botones del menú de repetir, de la nueva o de la que se edita.
    elegido: Cell<Elegido>,
    /// Ese menú está abierto en la que se edita.
    eligiendo: Cell<bool>,
    pasos: RefCell<Vec<Paso>>,
    /// Las de la última vez que se pintó.
    rutinas: RefCell<Vec<Rutina>>,
    dias: Rc<VecModel<DiaTabla>>,
    filas: Rc<VecModel<FilaRutina>>,
    marcas: Rc<VecModel<DiaRutina>>,
    sus_dias: Rc<VecModel<DiaElegible>>,
    letras: Rc<VecModel<DiaElegible>>,
    lineas: Rc<VecModel<PasoRutina>>,
}

impl Rutinas {
    fn con_datos(&self, accion: impl FnOnce(DatosRutinas)) {
        if let Some(ventana) = self.0.ventana.upgrade() {
            accion(ventana.global::<DatosRutinas>());
        }
    }

    // Lo que se ve

    fn pintar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        if ventana.global::<Navegacion>().get_seccion() != Seccion::Rutinas {
            return Ok(());
        }
        let datos = ventana.global::<DatosRutinas>();
        self.0.rutinas.replace(almacen.rutinas()?);
        self.pintar_tabla(&datos, ahora.dia);
        self.pintar_abierta(&datos);
        self.pintar_nueva(&datos, ahora.dia);
        self.pintar_menu(&datos, ahora.dia);
        Ok(())
    }

    fn pintar_tabla(&self, datos: &DatosRutinas, hoy: NaiveDate) {
        let i = &*self.0;
        let rutinas = i.rutinas.borrow();
        let ultimo = hoy - Days::new(i.atras.get());
        i.ultimo.set(ultimo);
        let primero = ultimo - Days::new(DIAS - 1);
        let dias = || primero.iter_days().take(DIAS as usize);

        igualar(&i.dias, dias().map(|dia| dia_tabla(dia, hoy)));
        datos.set_mes(formato::mes(ultimo).into());
        datos.set_hay_siguientes(ultimo < hoy);
        let empiezan = rutinas.iter().filter_map(|r| r.historial.keys().next());
        let desde = empiezan.min().copied().unwrap_or(hoy);
        datos.set_anteriores((ultimo - desde).num_days() as i32);

        let mut en_orden: Vec<&Rutina> = rutinas.iter().collect();
        en_orden.sort_by_key(|r| (r.hora.is_none(), r.hora));
        let puesto = |id| en_orden.iter().position(|r| r.id == id);
        let editada = i.abierta.get().and_then(puesto);
        datos.set_editada(editada.map_or(-1, |lugar| lugar as i32));

        // Cada rutina conserva su fila en el modelo y solo cambia de lugar: así
        // se desliza en vez de saltar.
        let antes: Vec<_> = i.filas.iter().map(|fila| fila.id).collect();
        let mut filas: Vec<_> = en_orden.iter().zip(0..).collect();
        filas.sort_by_key(|(rutina, _)| {
            let id = texto(Some(rutina.id));
            antes
                .iter()
                .position(|otro| *otro == id)
                .unwrap_or(usize::MAX)
        });
        // Las marcas van antes: una fila nueva ya las busca.
        let marcas = filas
            .iter()
            .flat_map(|(rutina, _)| dias().map(|dia| marca(rutina, dia, hoy)));
        igualar(&i.marcas, marcas.collect::<Vec<_>>());
        igualar(
            &i.filas,
            filas
                .iter()
                .map(|(rutina, lugar)| fila(rutina, *lugar, ultimo)),
        );
    }

    fn pintar_abierta(&self, datos: &DatosRutinas) {
        let i = &*self.0;
        let rutinas = i.rutinas.borrow();
        let abierta = i.abierta.get();
        let abierta = rutinas.iter().find(|r| Some(r.id) == abierta);
        let id = texto(abierta.map(|r| r.id));
        if let Some(rutina) = abierta {
            // Solo al abrirla: después manda lo que se escribe.
            if datos.get_abierta() != id {
                i.original.replace(rutina.nombre.clone());
                datos.set_nombre(rutina.nombre.as_str().into());
            }
            datos.set_como(boton(rutina.repite).into());
            let dias = repetir::letras(rutina.repite);
            igualar(&i.sus_dias, dias.into_iter().flat_map(elegibles));
            self.pintar_hora(datos, rutina.hora.map(|hora| HoraEscrita::de(Some(hora))));
        }
        datos.set_abierta(id);
    }

    fn pintar_nueva(&self, datos: &DatosRutinas, hoy: NaiveDate) {
        let i = &*self.0;
        let nueva = i.nueva.get();
        if let Some(repite) = nueva {
            self.pintar_hora(datos, None);
            let rutinas = i.rutinas.borrow();
            let otras = rutinas.iter().map(|r| r.nombre.as_str());
            let repite = Some(repite).filter(|_| !i.elegido.get().falta());
            let nombre = datos.get_nombre_nuevo();
            let anuncio = anunciar(&nombre, repite, i.hora.get(), otras, hoy);
            datos.set_frase(anuncio.frase.into());
            datos.set_hay_error(anuncio.es_error);
            datos.set_se_puede_crear(anuncio.se_puede);
        }
        datos.set_creando(nueva.is_some());
    }

    /// El de repetir, en la nueva o en la que se edita.
    fn pintar_menu(&self, datos: &DatosRutinas, hoy: NaiveDate) {
        let i = &*self.0;
        let es_nueva = i.nueva.get().is_some();
        let editada = self.suya().filter(|_| i.eligiendo.get());
        let repite = i.nueva.get().or(editada.map(|rutina| rutina.repite));
        if let Some(repite) = repite {
            let elegido = i.elegido.get();
            let empieza = if es_nueva { "Empieza" } else { "Próxima" };
            datos.set_comun(elegido.comun);
            datos.set_otra(elegido.otra);
            datos.set_con_letras(elegido.con_letras());
            let dias = repetir::letras(repite);
            igualar(&i.letras, dias.into_iter().flat_map(elegibles));
            let formas = repetir::formas(repite, hoy);
            let cual = formas.and_then(|dos| dos.iter().position(|una| *una == repite));
            datos.set_forma(cual.map_or(-1, |cual| cual as i32));
            if let Some([fijo, suelto]) = formas {
                datos.set_dia_fijo(del_mes(fijo).into());
                datos.set_dia_suelto(del_mes(suelto).into());
            }
            let pasos = if elegido.falta() {
                Vec::new()
            } else {
                repetir::pasos(repite, elegido, empieza, hoy)
            };
            igualar(&i.lineas, pasos.iter().map(linea));
            i.pasos.replace(pasos);
            if !es_nueva {
                datos.set_frase(proximos(repite, hoy).into());
                datos.set_hay_error(false);
            }
        }
        datos.set_eligiendo(!es_nueva && repite.is_some());
    }

    /// La que se está escribiendo o, si no, la que ya tenía.
    fn pintar_hora(&self, datos: &DatosRutinas, guardada: Option<HoraEscrita>) {
        let hora = self.0.hora.get().or(guardada);
        let escrita = hora.unwrap_or_default();
        let (horas, minutos) = escrita.partes();
        datos.set_con_hora(hora.is_some());
        datos.set_hora(horas.into());
        datos.set_minuto(minutos.into());
        datos.set_en_minuto(escrita.en_minuto);
    }

    // La tabla

    fn llegar(&self, id: Option<Id>) {
        let i = &*self.0;
        i.abierta.set(id);
        i.atras.set(0);
        i.nueva.set(None);
        i.eligiendo.set(false);
        i.filas.clear();
        self.con_datos(|datos| datos.set_abierta(SharedString::default()));
    }

    fn pasar(&self, dias: i32) {
        let atras = self.0.atras.get().saturating_add_signed(dias.into());
        self.0.atras.set(atras);
        self.0.ctx.refrescar();
    }

    fn marcar(&self, id: Id, indice: i32) {
        let c = &self.0.ctx;
        let falta = DIAS as i32 - 1 - indice;
        let dia = self.0.ultimo.get() - Days::new(falta.max(0) as u64);
        let hecho = c.cambiar(|almacen, ahora| {
            let rutinas = almacen.rutinas()?;
            let rutina = rutinas.iter().find(|r| r.id == id);
            let (nombre, hecha) = rutina
                .map(|r| (r.nombre.clone(), !r.hecha(dia)))
                .unwrap_or_default();
            let cambio = almacen.marcar_rutina(id, dia, hecha, ahora)?;
            let dice = format!("{nombre}, {}", dicho(dia, hecha));
            Ok((dice, cambio, dia < ahora.dia))
        });
        // Lo de hoy se ve y se corrige con otro toque; lo de antes se avisa.
        if let Some((dice, cambio, true)) = hecho {
            c.avisar_deshacer(dice, cambio);
        }
    }

    // La que se edita

    fn suya(&self) -> Option<Rutina> {
        let abierta = self.0.abierta.get()?;
        let rutinas = self.0.rutinas.borrow();
        rutinas.iter().find(|r| r.id == abierta).cloned()
    }

    fn abrir(&self, id: Id) {
        let otra = self.suya().is_none_or(|rutina| rutina.id != id);
        self.0.abierta.set(otra.then_some(id));
        self.0.nueva.set(None);
        self.0.eligiendo.set(false);
        self.0.hora.set(None);
        self.0.ctx.refrescar();
    }

    fn titular(&self, nombre: &str) {
        let Some(id) = self.0.abierta.get() else {
            return;
        };
        let original = self.0.original.borrow().clone();
        let guardar = move |almacen: &mut Almacen, nombre: &str, ahora: &Momento| {
            // Vacío no se guarda: vuelve al que tenía.
            let vacio = nombre.trim().is_empty();
            let nombre = if vacio { &original } else { nombre };
            almacen.renombrar_rutina(id, nombre, ahora).map(drop)
        };
        let ctx = &self.0.ctx;
        ctx.escribir(id, Escrito::Titulo, nombre.into(), guardar);
    }

    fn borrar(&self) {
        let Some(id) = self.0.abierta.get() else {
            return;
        };
        self.0.eligiendo.set(false);
        let ctx = &self.0.ctx;
        let cambio = ctx.cambiar(|almacen, ahora| almacen.borrar_rutina(id, ahora));
        if let Some(cambio) = cambio {
            ctx.avisar_deshacer("Se borró la rutina", cambio);
        }
    }

    // Lo que comparten la que se edita y la nueva

    fn alternar_dia(&self, indice: i32) {
        let Some(dia) = dia_semana(indice) else {
            return;
        };
        if let Some(repite) = self.repite()
            && let Some(repite) = repetir::alternar(repite, dia)
        {
            self.repetir(repite);
        }
    }

    /// Cómo se repite la nueva o la que se edita.
    fn repite(&self) -> Option<Repeticion> {
        let editada = || self.suya().map(|rutina| rutina.repite);
        self.0.nueva.get().or_else(editada)
    }

    fn repetir(&self, repite: Repeticion) {
        let i = &*self.0;
        if i.nueva.get().is_some() {
            i.nueva.set(Some(repite));
            i.ctx.refrescar();
        } else if let Some(rutina) = self.suya() {
            i.ctx
                .cambiar(|almacen, ahora| almacen.repetir_rutina(rutina.id, repite, ahora));
        }
    }

    /// Abre el menú de repetir en la que se edita, o lo cierra.
    fn elegir_repeticion(&self) {
        let i = &*self.0;
        if let Some(rutina) = self.suya() {
            i.elegido.set(Elegido::de(rutina.repite));
            i.eligiendo.set(!i.eligiendo.get());
        }
        i.ctx.refrescar();
    }

    /// Se tocó un botón de ese menú. Si no cambia la repetición, solo muestra
    /// más opciones.
    fn elegir(&self, elegido: Elegido, queda: impl FnOnce(Repeticion) -> Option<Repeticion>) {
        let i = &*self.0;
        if i.elegido.replace(elegido) == elegido {
            return;
        }
        match self.repite().and_then(queda) {
            Some(repite) => self.repetir(repite),
            None => i.ctx.refrescar(),
        }
    }

    fn elegir_comun(&self, comun: i32) {
        if self.0.elegido.get().comun == comun {
            return;
        }
        let hoy = reloj::ahora().dia;
        let elegido = Elegido { comun, otra: -1 };
        let es_nueva = self.0.nueva.get().is_some();
        self.elegir(elegido, |antes| repetir::comun(comun, antes, es_nueva, hoy));
    }

    fn elegir_otra(&self, otra: i32) {
        let hoy = reloj::ahora().dia;
        let elegido = Elegido {
            otra,
            ..self.0.elegido.get()
        };
        self.elegir(elegido, |antes| repetir::otra(otra, antes, hoy));
    }

    fn elegir_forma(&self, forma: i32) {
        let hoy = reloj::ahora().dia;
        let formas = self.repite().and_then(|r| repetir::formas(r, hoy));
        if let (Some(formas), Ok(forma)) = (formas, usize::try_from(forma))
            && let Some(repite) = formas.get(forma)
        {
            self.repetir(*repite);
        }
    }

    /// Se tocó el − o el + de una línea.
    fn mover(&self, indice: i32, mas: bool) {
        let paso = usize::try_from(indice)
            .ok()
            .and_then(|indice| self.0.pasos.borrow().get(indice).cloned());
        let queda = paso.and_then(|paso| if mas { paso.mas } else { paso.menos });
        if let Some(repite) = queda {
            self.repetir(repite);
        }
    }

    fn poner_hora(&self) {
        self.0.hora.set(Some(HoraEscrita::default()));
        self.con_datos(|datos| datos.set_pide_hora(true));
        self.0.ctx.refrescar();
    }

    fn quitar_hora(&self) {
        let i = &*self.0;
        i.hora.set(None);
        match self.suya() {
            Some(rutina) if i.nueva.get().is_none() && rutina.hora.is_some() => {
                let ctx = &i.ctx;
                ctx.cambiar(|almacen, ahora| almacen.poner_hora_rutina(rutina.id, None, ahora));
            }
            _ => i.ctx.refrescar(),
        }
    }

    /// Hace algo con la hora que se escribe. Si aún no se tocaba, parte de la
    /// que tiene la rutina.
    fn con_hora<T>(&self, accion: impl FnOnce(&mut HoraEscrita) -> T) -> T {
        let i = &*self.0;
        let guardada = || HoraEscrita::de(self.suya().and_then(|rutina| rutina.hora));
        let mut hora = i.hora.get().unwrap_or_else(guardada);
        let resultado = accion(&mut hora);
        i.hora.set(Some(hora));
        i.ctx.refrescar();
        resultado
    }

    /// Terminó de escribirse la de la que se edita. La nueva la guarda al
    /// crearse.
    fn dejar_hora(&self) {
        let i = &*self.0;
        if i.nueva.get().is_some() {
            return;
        }
        let (Some(hora), Some(rutina)) = (i.hora.take(), self.suya()) else {
            return;
        };
        match leer(hora) {
            Leida::Hora(hora) if rutina.hora != Some(hora) => {
                let ctx = &i.ctx;
                ctx.cambiar(|almacen, ahora| {
                    almacen.poner_hora_rutina(rutina.id, Some(hora), ahora)
                });
            }
            leida => {
                if leida == Leida::Mal {
                    i.ctx.avisar("Esa hora no existe. Prueba con 14:00");
                }
                i.ctx.refrescar();
            }
        }
    }

    // La nueva

    fn nueva(&self) {
        let i = &*self.0;
        i.hora.set(None);
        if i.nueva.take().is_none() {
            let todos = Repeticion::from(DiasSemana::TODOS);
            i.nueva.set(Some(todos));
            i.elegido.set(Elegido::de(todos));
            i.eligiendo.set(false);
            i.abierta.set(None);
            self.con_datos(|datos| datos.set_nombre_nuevo(SharedString::default()));
        }
        i.ctx.refrescar();
    }

    fn cancelar(&self) {
        self.0.nueva.set(None);
        self.0.eligiendo.set(false);
        self.0.hora.set(None);
        self.0.ctx.refrescar();
    }

    fn crear(&self) {
        let i = &*self.0;
        let mut nombre = SharedString::default();
        self.con_datos(|datos| {
            if datos.get_se_puede_crear() {
                nombre = datos.get_nombre_nuevo();
            }
        });
        let Some(repite) = i.nueva.get().filter(|_| !nombre.is_empty()) else {
            return;
        };
        let hora = match i.hora.get().map(leer) {
            Some(Leida::Hora(hora)) => Some(hora),
            _ => None,
        };
        let creada = i
            .ctx
            .cambiar(|almacen, ahora| almacen.crear_rutina(&nombre, repite, hora, ahora));
        if let Some((_, cambio)) = creada {
            i.atras.set(0);
            self.cancelar();
            let dice = format!("{} ya está en tus rutinas", nombre.trim());
            i.ctx.avisar_deshacer(dice, cambio);
        }
    }

    fn escapar(&self) {
        let i = &*self.0;
        // De a una cosa: el menú, la hora a medias y la rutina.
        if i.nueva.take().is_some() {
            i.hora.set(None);
        } else if !i.eligiendo.take() && i.hora.take().is_none() {
            i.abierta.set(None);
        }
        i.ctx.refrescar();
    }
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let rutinas = Rutinas(Rc::new(Interior {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        abierta: Cell::default(),
        original: RefCell::default(),
        atras: Cell::default(),
        ultimo: Cell::default(),
        hora: Cell::default(),
        nueva: Cell::default(),
        elegido: Cell::new(Elegido::de(DiasSemana::TODOS.into())),
        eligiendo: Cell::default(),
        pasos: RefCell::default(),
        rutinas: RefCell::default(),
        dias: Rc::default(),
        filas: Rc::default(),
        marcas: Rc::default(),
        sus_dias: Rc::default(),
        letras: Rc::default(),
        lineas: Rc::default(),
    }));
    let datos = ventana.global::<DatosRutinas>();
    datos.set_dias(ModelRc::from(rutinas.0.dias.clone()));
    datos.set_filas(ModelRc::from(rutinas.0.filas.clone()));
    datos.set_marcas(ModelRc::from(rutinas.0.marcas.clone()));
    datos.set_sus_dias(ModelRc::from(rutinas.0.sus_dias.clone()));
    datos.set_letras(ModelRc::from(rutinas.0.letras.clone()));
    datos.set_pasos(ModelRc::from(rutinas.0.lineas.clone()));

    // Salir con una hora a medias también la guarda, y cerrar la app.
    let r = rutinas.clone();
    ctx.al_cerrar(move || r.dejar_hora());
    for seccion in [
        Seccion::Home,
        Seccion::Tareas,
        Seccion::Proyectos,
        Seccion::Notas,
        Seccion::Rutinas,
        Seccion::Ajustes,
    ] {
        let r = rutinas.clone();
        ctx.al_llegar(seccion, move |_, id| {
            r.dejar_hora();
            r.0.hora.set(None);
            if seccion == Seccion::Rutinas {
                r.llegar(id);
            }
        });
    }
    let r = rutinas.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| r.pintar(ventana, almacen, ahora));

    let r = rutinas.clone();
    datos.on_pasar(move |dias| r.pasar(dias));
    let r = rutinas.clone();
    datos.on_marcar(move |id, dia| {
        if let Ok(id) = id.parse() {
            r.marcar(id, dia);
        }
    });
    let r = rutinas.clone();
    datos.on_abrir(move |id| {
        r.dejar_hora();
        if let Ok(id) = id.parse() {
            r.abrir(id);
        }
    });
    let r = rutinas.clone();
    datos.on_titular(move |nombre| r.titular(&nombre));
    let r = rutinas.clone();
    datos.on_alternar_dia(move |dia| r.alternar_dia(dia));
    let r = rutinas.clone();
    datos.on_borrar(move || r.borrar());
    let r = rutinas.clone();
    datos.on_poner_hora(move || r.poner_hora());
    let r = rutinas.clone();
    datos.on_quitar_hora(move || r.quitar_hora());
    let r = rutinas.clone();
    datos.on_ir_a_parte(move |minuto| r.con_hora(|hora| hora.ir(minuto)));
    let r = rutinas.clone();
    datos.on_tecla_hora(move |tecla| r.con_hora(|hora| hora.tecla(&tecla)));
    let r = rutinas.clone();
    datos.on_dejar_hora(move || r.dejar_hora());
    let r = rutinas.clone();
    datos.on_nueva(move || {
        r.dejar_hora();
        r.nueva();
    });
    let c = ctx.clone();
    datos.on_nombrar(move || c.refrescar());
    let r = rutinas.clone();
    datos.on_elegir_repeticion(move || {
        r.dejar_hora();
        r.elegir_repeticion();
    });
    let r = rutinas.clone();
    datos.on_elegir_comun(move |cual| r.elegir_comun(cual));
    let r = rutinas.clone();
    datos.on_elegir_otra(move |cual| r.elegir_otra(cual));
    let r = rutinas.clone();
    datos.on_elegir_forma(move |cual| r.elegir_forma(cual));
    let r = rutinas.clone();
    datos.on_mover(move |linea, mas| r.mover(linea, mas));
    let r = rutinas.clone();
    datos.on_crear(move || r.crear());
    let r = rutinas.clone();
    datos.on_cancelar(move || r.cancelar());
    let r = rutinas.clone();
    datos.on_tocar_fuera(move |x, y, repetir| {
        if repetir && let Some(ventana) = r.0.ventana.upgrade() {
            r.cancelar();
            repetir_toque(&ventana, x, y);
        } else {
            r.cancelar();
        }
    });
    datos.on_escapar(move || rutinas.escapar());
}

fn dia_tabla(dia: NaiveDate, hoy: NaiveDate) -> DiaTabla {
    DiaTabla {
        letra: LETRAS[dia.weekday().num_days_from_monday() as usize].into(),
        numero: dia.day().to_string().into(),
        hoy: dia == hoy,
    }
}

fn fila(rutina: &Rutina, lugar: i32, ultimo: NaiveDate) -> FilaRutina {
    let hora = rutina.hora.map(formato::hora).unwrap_or_default();
    let lado = format!("{hora} {}", cada(rutina, ultimo));
    let (hechas, tocaban) = rutina.del_mes(ultimo);
    let cuenta = if tocaban == 0 {
        String::new()
    } else {
        format!("{hechas} de {tocaban}")
    };
    FilaRutina {
        id: texto(Some(rutina.id)),
        nombre: rutina.nombre.as_str().into(),
        lado: lado.trim().into(),
        cuenta: cuenta.into(),
        lugar,
    }
}

fn marca(rutina: &Rutina, dia: NaiveDate, hoy: NaiveDate) -> DiaRutina {
    let hecha = rutina.hecha(dia);
    // Lo hecho se ve aunque ya no sea uno de sus días.
    let toca = hecha || rutina.toca(dia);
    let nombre = if toca {
        format!("{}, {}", rutina.nombre, dicho(dia, hecha))
    } else {
        let dia = formato::largo(dia).to_lowercase();
        format!("{}, {dia}: no toca", rutina.nombre)
    };
    DiaRutina {
        toca,
        hecha,
        libre: toca && rutina.estado(dia, hoy) == EstadoDia::NoToca,
        nombre: nombre.into(),
    }
}

/// "jueves 24: hecha"
fn dicho(dia: NaiveDate, hecha: bool) -> String {
    let como = if hecha { "hecha" } else { "sin hacer" };
    format!("{}: {como}", formato::largo(dia).to_lowercase())
}

fn linea(paso: &Paso) -> PasoRutina {
    PasoRutina {
        texto: paso.texto.into(),
        valor: paso.valor.as_str().into(),
        menos: paso.menos.is_some(),
        mas: paso.mas.is_some(),
    }
}

fn elegibles(dias: DiasSemana) -> impl Iterator<Item = DiaElegible> {
    const NOMBRES: [&str; 7] = [
        "Lunes",
        "Martes",
        "Miércoles",
        "Jueves",
        "Viernes",
        "Sábado",
        "Domingo",
    ];
    (0..7).map(move |i: i32| DiaElegible {
        letra: LETRAS[i as usize].into(),
        nombre: NOMBRES[i as usize].into(),
        puesto: dia_semana(i).is_some_and(|dia| dias.incluye(dia)),
    })
}
