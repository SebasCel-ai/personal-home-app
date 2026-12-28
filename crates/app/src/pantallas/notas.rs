//! La pantalla Notas.
//!
//! Mientras se escribe, el texto se guarda como mucho [`GUARDAR`] después de la
//! primera tecla. Las casillas `[ ]` esperan a una pausa ([`PAUSA`]), a salir
//! de la línea, a cambiar de nota o de pantalla, o a cerrar la app.

mod lectura;
mod lista;
mod teclas;

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    path::PathBuf,
    rc::Rc,
    sync::mpsc,
    thread,
    time::Duration,
};

use nucleo::{
    Almacen, Error, Id, Momento, Resultado,
    notas::{
        casillas,
        importar::{self, Importacion, Lectura},
    },
};
use slint::{
    ComponentHandle, Global, SharedString, Timer, TimerMode, Weak,
    platform::{Key, WindowEvent},
};

use super::modelo;
use crate::{
    CambioTexto, DatosNotas, FilaNota, FocoNotas, Seccion, VentanaPrincipal, contexto::Contexto,
};
use lectura::Destino;
use teclas::EnlaceEscrito;

const GUARDAR: Duration = Duration::from_millis(500);
const PAUSA: Duration = Duration::from_millis(1500);
/// Cuánto queda a la vista "Deshacer".
const AVISO: Duration = Duration::from_secs(12);
const SIN_TITULO: &str = "Nota sin título";

struct Pantalla {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    abierta: Cell<Option<Id>>,
    /// Lo que hay en la base para la nota abierta. Si el editor tiene otra
    /// cosa, falta guardar.
    guardado: RefCell<SharedString>,
    titulo_guardado: RefCell<SharedString>,
    /// Hay texto guardado cuyas casillas aún no se han mirado.
    por_sincronizar: Cell<bool>,
    linea: Cell<usize>,
    carpetas_abiertas: RefCell<HashSet<String>>,
    filas: RefCell<Vec<FilaNota>>,
    /// El texto que muestra ahora la vista de lectura.
    leido: RefCell<Option<SharedString>>,
    /// Textos por los que pasa el editor en mitad de un reemplazo.
    a_medias: RefCell<HashSet<String>>,
    borrada: Cell<Option<Id>>,
    guardar: Timer,
    pausa: Timer,
    aviso: Timer,
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let p = Rc::new(Pantalla {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        abierta: Cell::default(),
        guardado: RefCell::default(),
        titulo_guardado: RefCell::default(),
        por_sincronizar: Cell::default(),
        linea: Cell::default(),
        carpetas_abiertas: RefCell::default(),
        filas: RefCell::default(),
        leido: RefCell::default(),
        a_medias: RefCell::default(),
        borrada: Cell::default(),
        guardar: Timer::default(),
        pausa: Timer::default(),
        aviso: Timer::default(),
    });
    let refresco = p.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| refresco.refrescar(ventana, almacen, ahora));

    let datos = ventana.global::<DatosNotas>();
    conectar_lista(&p, &datos);
    conectar_editor(&p, &datos);
    conectar_importar(&p, &datos);

    // Al cerrar la ventana, `run` termina y aún se puede guardar.
    let cierre = p.clone();
    ventana.on_cerrando(move || cierre.guardar_todo());
}

fn conectar_lista(p: &Rc<Pantalla>, datos: &DatosNotas) {
    let q = p.clone();
    datos.on_buscar(move || q.ctx.refrescar());
    let q = p.clone();
    datos.on_abrir(move |id| {
        if let Ok(id) = id.parse() {
            q.abrir(id, FocoNotas::Cuerpo);
        }
    });
    let q = p.clone();
    datos.on_alternar_carpeta(move |ruta| {
        {
            let mut abiertas = q.carpetas_abiertas.borrow_mut();
            if !abiertas.remove(ruta.as_str()) {
                abiertas.insert(ruta.into());
            }
        }
        q.ctx.refrescar();
    });
    let q = p.clone();
    datos.on_nueva(move || q.nueva());
    let q = p.clone();
    datos.on_borrar(move |id| {
        if let Ok(id) = id.parse() {
            q.borrar(id);
        }
    });
    let q = p.clone();
    datos.on_deshacer(move || {
        let Some(id) = q.borrada.take() else { return };
        let vuelta = q.ctx.cambiar(|a, ahora| a.restaurar_nota(id, ahora));
        if vuelta.is_some() {
            q.quitar_aviso();
            q.abrir(id, FocoNotas::Cuerpo);
        }
    });
    let q = p.clone();
    datos.on_cerrar_aviso(move || {
        q.quitar_aviso();
        q.pedir_foco(FocoNotas::Lista);
    });
}

fn conectar_editor(p: &Rc<Pantalla>, datos: &DatosNotas) {
    let q = p.clone();
    datos.on_editado(move || {
        let r = q.clone();
        // No se reinicia con cada tecla: escribir sin parar también guarda.
        if !q.guardar.running() {
            q.guardar.start(TimerMode::SingleShot, GUARDAR, move || {
                r.con_la_nota(|r, a, ahora| r.guardar_texto(a, ahora));
            });
        }
        q.sincronizar_en(PAUSA);
    });
    let q = p.clone();
    datos.on_cursor_movido(move |cursor| {
        let linea = q.datos(|d| {
            let texto = d.get_cuerpo();
            let hasta = (cursor.max(0) as usize).min(texto.len());
            texto.as_bytes()[..hasta]
                .iter()
                .filter(|b| **b == b'\n')
                .count()
        });
        let Some(linea) = linea else { return };
        if q.linea.replace(linea) != linea && (q.por_sincronizar.get() || q.falta_guardar()) {
            // Después de este evento: ahora el editor está a medio cambio.
            q.sincronizar_en(Duration::ZERO);
        }
    });
    let q = p.clone();
    datos.on_titulo_listo(move || {
        if q.titulo_cambiado().is_some() {
            q.con_la_nota(|q, a, ahora| q.guardar_titulo(a, ahora));
        }
        // Un título vacío no se guarda: vuelve el anterior.
        q.datos(|d| d.set_titulo(q.titulo_guardado.borrow().clone()));
    });
    let q = p.clone();
    datos.on_alternar_lectura(move || {
        q.con_la_nota(|q, a, ahora| q.guardar_y_sincronizar(a, ahora).map(drop));
        q.datos(|d| d.set_leyendo(!d.get_leyendo()));
        q.ctx.refrescar();
        q.pedir_foco(FocoNotas::Cuerpo);
    });
    let q = p.clone();
    datos.on_elegir_carpeta(move || {
        q.datos(|d| {
            d.set_carpeta_escrita(SharedString::default());
            d.set_eligiendo_carpeta(!d.get_eligiendo_carpeta());
        });
        q.sugerir_carpetas();
    });
    let q = p.clone();
    datos.on_filtrar_carpetas(move || q.sugerir_carpetas());
    let q = p.clone();
    datos.on_mover(move |carpeta| {
        q.con_la_nota(|q, a, ahora| {
            let Some(id) = q.abierta.get() else {
                return Ok(());
            };
            a.mover_nota(id, &carpeta, ahora)?;
            q.mostrar_carpeta(&a.nota(id)?.carpeta);
            Ok(())
        });
        q.datos(|d| d.set_eligiendo_carpeta(false));
        q.pedir_foco(FocoNotas::Cuerpo);
    });
    let q = p.clone();
    datos.on_marcar(move |linea| {
        q.datos(|d| {
            let mut cuerpo = d.get_cuerpo().to_string();
            let casilla = casillas::casillas(&cuerpo)
                .into_iter()
                .find(|c| c.linea == linea as usize);
            if let Some(casilla) = casilla {
                casillas::marcar(&mut cuerpo, &casilla, !casilla.hecha);
                d.set_cuerpo(cuerpo.into());
            }
        });
        q.con_la_nota(|q, a, ahora| q.guardar_y_sincronizar(a, ahora).map(drop));
    });
    let q = p.clone();
    datos.on_seguir(move |enlace| match lectura::destino(&enlace) {
        Some(Destino::Nota(destino)) => q.seguir_nota(&destino),
        Some(Destino::Web(url)) => q.abrir_pagina(&url),
        None => q
            .ctx
            .mostrar_error("Solo se abren enlaces http, https y otras notas."),
    });

    let q = p.clone();
    datos.on_al_entrar(move |cursor, ancla| {
        q.datos(|d| teclas::al_entrar(&d.get_cuerpo(), cursor as usize, ancla as usize))
            .unwrap_or_default()
    });
    let q = p.clone();
    datos.on_envolver(move |cursor, ancla, signo| {
        let texto = q.datos(|d| d.get_cuerpo()).unwrap_or_default();
        let cambio = teclas::envolver(&texto, cursor as usize, ancla as usize, &signo);
        q.recordar_medio(&texto, &cambio);
        cambio
    });
    let q = p.clone();
    datos.on_accion(move |cursor| q.accion(cursor as usize));
    let q = p.clone();
    datos.on_teclear(move |texto| q.teclear(texto));
    let q = p.clone();
    datos.on_a_medias(move || {
        q.datos(|d| q.a_medias.borrow().contains(d.get_cuerpo().as_str()))
            .unwrap_or(false)
    });
}

/// Lo que devuelve el hilo que importa: nada si se canceló.
type Leido = Option<Result<Lectura, String>>;

fn conectar_importar(p: &Rc<Pantalla>, datos: &DatosNotas) {
    let (envio, recibo) = mpsc::channel::<Leido>();
    let q = p.clone();
    datos.on_importar(move || {
        q.datos(|d| d.set_importando(true));
        let envio = envio.clone();
        let ventana = q.ventana.clone();
        // Elegir y leer puede tardar: la ventana sigue respondiendo.
        thread::spawn(move || {
            let elegida: Option<PathBuf> = rfd::FileDialog::new()
                .set_title("Elige la carpeta de Obsidian")
                .pick_folder();
            let leido = elegida.map(|carpeta| {
                importar::leer_carpeta(&carpeta)
                    .map_err(|error| format!("No se pudo leer la carpeta: {error}"))
            });
            if envio.send(leido).is_ok() {
                // Falla solo si la ventana ya se cerró.
                let _ = ventana.upgrade_in_event_loop(|v| {
                    v.global::<DatosNotas>().invoke_lectura_lista();
                });
            }
        });
    });

    let q = p.clone();
    datos.on_lectura_lista(move || {
        q.datos(|d| d.set_importando(false));
        match recibo.try_recv() {
            Ok(Some(Ok(lectura))) => {
                let hecha = q
                    .ctx
                    .cambiar(|a, ahora| a.guardar_importacion(lectura, ahora));
                if let Some(importacion) = hecha {
                    q.avisar(&resumen(&importacion), false);
                    q.datos(|d| d.set_fallos(modelo(fallos(&importacion))));
                }
            }
            Ok(Some(Err(error))) => q.ctx.mostrar_error(error),
            Ok(None) | Err(_) => {}
        }
    });
}

fn resumen(importacion: &Importacion) -> String {
    let nuevas = match importacion.importadas {
        0 => "No había notas nuevas.".into(),
        1 => "Se importó 1 nota.".into(),
        n => format!("Se importaron {n} notas."),
    };
    let repetidas = match importacion.ya_estaban {
        0 => String::new(),
        1 => " 1 ya estaba.".into(),
        n => format!(" {n} ya estaban."),
    };
    let malas = match importacion.fallos.len() {
        0 => String::new(),
        1 => " 1 falló:".into(),
        n => format!(" {n} fallaron:"),
    };
    nuevas + &repetidas + &malas
}

fn fallos(importacion: &Importacion) -> Vec<SharedString> {
    importacion
        .fallos
        .iter()
        .map(|f| format!("{}: {}", f.archivo, f.motivo).into())
        .collect()
}

impl Pantalla {
    fn datos<T>(&self, usar: impl FnOnce(&DatosNotas) -> T) -> Option<T> {
        let ventana = self.ventana.upgrade()?;
        Some(usar(&DatosNotas::get(&ventana)))
    }

    /// Hace un cambio con la nota abierta. Si falla, el texto sigue en el
    /// editor y se vuelve a intentar con la siguiente tecla o el refresco.
    fn con_la_nota(&self, cambio: impl FnOnce(&Self, &mut Almacen, &Momento) -> Resultado<()>) {
        if self.abierta.get().is_some() {
            self.ctx.cambiar(|a, ahora| cambio(self, a, ahora));
        }
    }

    fn falta_guardar(&self) -> bool {
        self.abierta.get().is_some()
            && self
                .datos(|d| d.get_cuerpo() != *self.guardado.borrow())
                .unwrap_or(false)
    }

    fn guardar_texto(&self, almacen: &mut Almacen, ahora: &Momento) -> Resultado<()> {
        let Some(id) = self.abierta.get() else {
            return Ok(());
        };
        if self.falta_guardar()
            && let Some(cuerpo) = self.datos(|d| d.get_cuerpo())
        {
            almacen.guardar_cuerpo(id, &cuerpo, ahora)?;
            *self.guardado.borrow_mut() = cuerpo;
            self.por_sincronizar.set(true);
        }
        Ok(())
    }

    /// Devuelve si cambió alguna tarea.
    fn guardar_y_sincronizar(&self, almacen: &mut Almacen, ahora: &Momento) -> Resultado<bool> {
        self.guardar_texto(almacen, ahora)?;
        self.pausa.stop();
        let Some(id) = self.abierta.get().filter(|_| self.por_sincronizar.get()) else {
            return Ok(false);
        };
        let hecha = almacen.sincronizar_nota(id, ahora)?;
        self.por_sincronizar.set(false);
        if let Some(cuerpo) = hecha.cuerpo {
            self.poner_cuerpo(cuerpo.into());
        }
        Ok(hecha.tareas)
    }

    fn titulo_cambiado(&self) -> Option<SharedString> {
        let titulo = self.datos(|d| d.get_titulo())?;
        let cambio = !titulo.trim().is_empty() && titulo != *self.titulo_guardado.borrow();
        (cambio && self.abierta.get().is_some()).then_some(titulo)
    }

    fn guardar_titulo(&self, almacen: &mut Almacen, ahora: &Momento) -> Resultado<()> {
        if let (Some(id), Some(titulo)) = (self.abierta.get(), self.titulo_cambiado()) {
            // Renombrar puede cambiar un enlace de la nota a sí misma.
            self.guardar_texto(almacen, ahora)?;
            almacen.renombrar_nota(id, &titulo, ahora)?;
            *self.titulo_guardado.borrow_mut() = titulo.trim().into();
        }
        Ok(())
    }

    fn guardar_nota(&self, almacen: &mut Almacen, ahora: &Momento) -> Resultado<bool> {
        self.guardar_titulo(almacen, ahora)?;
        self.guardar_y_sincronizar(almacen, ahora)
    }

    fn guardar_todo(&self) {
        self.con_la_nota(|p, a, ahora| p.guardar_nota(a, ahora).map(drop));
    }

    fn sincronizar_en(self: &Rc<Self>, espera: Duration) {
        let p = self.clone();
        self.pausa.start(TimerMode::SingleShot, espera, move || {
            p.con_la_nota(|p, a, ahora| p.guardar_y_sincronizar(a, ahora).map(drop));
        });
    }

    fn poner_cuerpo(&self, cuerpo: SharedString) {
        *self.guardado.borrow_mut() = cuerpo.clone();
        self.datos(|d| d.set_cuerpo(cuerpo));
    }

    /// Devuelve si se abrió.
    fn abrir(&self, id: Id, foco: FocoNotas) {
        if self.abierta.get() == Some(id) {
            self.pedir_foco(foco);
            return;
        }
        let abierta = self.ctx.cambiar(|a, ahora| {
            self.guardar_nota(a, ahora)?;
            // Por si la app se cerró antes de mirar sus casillas.
            a.sincronizar_nota(id, ahora)?;
            let nota = a.nota(id)?;
            self.abierta.set(Some(id));
            self.por_sincronizar.set(false);
            self.linea.set(0);
            self.a_medias.borrow_mut().clear();
            *self.titulo_guardado.borrow_mut() = nota.titulo.as_str().into();
            self.datos(|d| {
                d.set_cursor(0);
                d.set_titulo(nota.titulo.as_str().into());
                d.set_abierta(id.to_string().into());
                d.set_eligiendo_carpeta(false);
            });
            self.poner_cuerpo(nota.cuerpo.into());
            self.mostrar_carpeta(&nota.carpeta);
            Ok(())
        });
        if abierta.is_some() {
            self.pedir_foco(foco);
        }
    }

    /// Escribe la carpeta en el editor y la despliega en la lista.
    fn mostrar_carpeta(&self, carpeta: &str) {
        self.datos(|d| d.set_carpeta(carpeta.into()));
        let mut abiertas = self.carpetas_abiertas.borrow_mut();
        for (corte, _) in carpeta.match_indices('/') {
            abiertas.insert(carpeta[..corte].to_owned());
        }
        if !carpeta.is_empty() {
            abiertas.insert(carpeta.to_owned());
        }
    }

    fn cerrar_nota(&self) {
        self.abierta.set(None);
        self.por_sincronizar.set(false);
        self.pausa.stop();
        self.guardar.stop();
        self.datos(|d| d.set_abierta(SharedString::default()));
    }

    /// La nueva queda en la carpeta de la nota abierta.
    fn nueva(&self) {
        let carpeta = match self.abierta.get() {
            Some(_) => self.datos(|d| d.get_carpeta()).unwrap_or_default(),
            None => SharedString::default(),
        };
        self.datos(|d| {
            d.set_busqueda(SharedString::default());
            d.set_leyendo(false);
        });
        let creada = self
            .ctx
            .cambiar(|a, ahora| a.crear_nota(SIN_TITULO, &carpeta, "", ahora));
        if let Some(id) = creada {
            self.abrir(id, FocoNotas::Titulo);
        }
    }

    fn borrar(self: &Rc<Self>, id: Id) {
        let titulo = self.ctx.cambiar(|a, ahora| {
            let es_la_abierta = self.abierta.get() == Some(id);
            if es_la_abierta {
                self.guardar_nota(a, ahora)?;
            }
            let titulo = a.nota(id)?.titulo;
            a.borrar_nota(id, ahora)?;
            if es_la_abierta {
                self.cerrar_nota();
            }
            Ok(titulo)
        });
        if let Some(titulo) = titulo {
            self.avisar(&format!("Se borró “{titulo}”. Sus tareas siguen."), true);
            self.borrada.set(Some(id));
            let p = self.clone();
            self.aviso
                .start(TimerMode::SingleShot, AVISO, move || p.quitar_aviso());
            self.pedir_foco(FocoNotas::Lista);
        }
    }

    fn avisar(&self, texto: &str, se_puede_deshacer: bool) {
        self.quitar_aviso();
        self.datos(|d| {
            d.set_se_puede_deshacer(se_puede_deshacer);
            d.set_aviso(texto.into());
        });
    }

    fn quitar_aviso(&self) {
        self.aviso.stop();
        self.borrada.set(None);
        self.datos(|d| {
            d.set_aviso(SharedString::default());
            d.set_se_puede_deshacer(false);
            d.set_fallos(Default::default());
        });
    }

    fn pedir_foco(&self, foco: FocoNotas) {
        self.datos(|d| {
            d.set_foco(foco);
            d.set_turno_foco(d.get_turno_foco().wrapping_add(1));
        });
    }

    fn sugerir_carpetas(&self) {
        let notas = self.ctx.cambiar(|a, _| a.resumen_notas());
        if let Some(notas) = notas {
            self.datos(|d| {
                let rutas = lista::sugerencias(&notas, &d.get_carpeta_escrita(), &d.get_carpeta());
                d.set_carpetas(modelo(rutas.into_iter().map(Into::into)));
            });
        }
    }

    fn seguir_nota(&self, destino: &str) {
        let carpeta = self.datos(|d| d.get_carpeta()).unwrap_or_default();
        let nota = self.ctx.cambiar(|a, ahora| {
            let nueva = a.nota_enlazada(destino, &carpeta)?.is_none();
            Ok((a.abrir_enlace(destino, &carpeta, ahora)?, nueva))
        });
        if let Some((id, nueva)) = nota {
            if nueva {
                self.datos(|d| d.set_leyendo(false));
            }
            self.abrir(id, FocoNotas::Cuerpo);
        }
    }

    /// `url` ya pasó por [`lectura::destino`].
    fn abrir_pagina(&self, url: &str) {
        if webbrowser::open(url).is_err() {
            self.ctx.mostrar_error("No se pudo abrir el navegador.");
        }
    }

    /// Ctrl+Entrar: abre el enlace del cursor o marca la casilla de su línea.
    fn accion(self: &Rc<Self>, cursor: usize) -> CambioTexto {
        let texto = self.datos(|d| d.get_cuerpo()).unwrap_or_default();
        match teclas::enlace_en(&texto, cursor) {
            Some(enlace) => {
                // Después de esta tecla: el editor cambiará de texto.
                let p = self.clone();
                Timer::single_shot(Duration::ZERO, move || match enlace {
                    EnlaceEscrito::Nota(destino) => p.seguir_nota(&destino),
                    EnlaceEscrito::Web(url) => {
                        if let Some(Destino::Web(url)) = lectura::destino(&url) {
                            p.abrir_pagina(&url);
                        }
                    }
                });
                CambioTexto::default()
            }
            None => {
                let cambio = teclas::marcar_en(&texto, cursor);
                self.recordar_medio(&texto, &cambio);
                if cambio.hay {
                    let p = self.clone();
                    Timer::single_shot(Duration::ZERO, move || p.sincronizar_en(Duration::ZERO));
                }
                cambio
            }
        }
    }

    fn recordar_medio(&self, texto: &str, cambio: &CambioTexto) {
        if cambio.desde < cambio.hasta && !cambio.texto.is_empty() {
            let mut medio = texto.to_owned();
            medio.replace_range(cambio.desde as usize..cambio.hasta as usize, "");
            self.a_medias.borrow_mut().insert(medio);
        }
    }

    /// Escribe en el campo con foco como si fuera el teclado. Así el editor lo
    /// anota en su historial y Ctrl+Z funciona.
    fn teclear(&self, texto: SharedString) {
        let Some(ventana) = self.ventana.upgrade() else {
            return;
        };
        let texto = if texto.is_empty() {
            Key::Backspace.into()
        } else {
            texto
        };
        // Con Ctrl abajo el editor lo tomaría por un atajo.
        let control: SharedString = Key::Control.into();
        let ventana = ventana.window();
        for evento in [
            WindowEvent::KeyReleased {
                text: control.clone(),
            },
            WindowEvent::KeyPressed {
                text: texto.clone(),
            },
            WindowEvent::KeyReleased { text: texto },
        ] {
            if let Err(error) = ventana.dispatch_event_with_result(evento) {
                self.ctx.mostrar_error(error);
            }
        }
    }

    fn refrescar(
        self: &Rc<Self>,
        ventana: &VentanaPrincipal,
        almacen: &mut Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        let datos = ventana.global::<DatosNotas>();
        // Al salir de la pantalla se guarda todo, casillas incluidas.
        let tareas = if ventana.get_seccion() == Seccion::Notas {
            self.guardar_texto(almacen, ahora)?;
            false
        } else {
            self.guardar_nota(almacen, ahora)?
        };
        if tareas {
            // Las otras pantallas ya leyeron: que lo hagan otra vez.
            let ctx = self.ctx.clone();
            Timer::single_shot(Duration::ZERO, move || ctx.refrescar());
        }

        almacen.traer_marcas(ahora)?;
        if let Some(id) = self.abierta.get() {
            match almacen.nota(id) {
                Ok(nota) => {
                    if nota.cuerpo != self.guardado.borrow().as_str() {
                        self.poner_cuerpo(nota.cuerpo.into());
                    }
                }
                Err(Error::NoExiste) => self.cerrar_nota(),
                Err(error) => return Err(error),
            }
        }

        let notas = almacen.resumen_notas()?;
        let busqueda = datos.get_busqueda();
        let filas = if busqueda.trim().is_empty() {
            lista::filas(&notas, &self.carpetas_abiertas.borrow())
        } else {
            lista::resultados(&almacen.buscar_notas(&busqueda)?)
        };
        datos.set_hay_notas(!notas.is_empty());
        // Cambiar el modelo rehace las filas: solo si hace falta.
        if *self.filas.borrow() != filas {
            datos.set_filas(modelo(filas.clone()));
            *self.filas.borrow_mut() = filas;
        }

        let cuerpo = datos.get_leyendo().then(|| datos.get_cuerpo());
        if *self.leido.borrow() != cuerpo {
            if let Some(cuerpo) = &cuerpo {
                datos.set_bloques(modelo(lectura::vistas(cuerpo)));
            }
            *self.leido.borrow_mut() = cuerpo;
        }
        Ok(())
    }
}
