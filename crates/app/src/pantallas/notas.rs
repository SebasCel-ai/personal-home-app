//! Notas: la lista de carpetas y notas, y la nota que se lee.

use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
    time::Duration,
};

use chrono::{Datelike, Local};
use nucleo::{
    Almacen, Detalles, Elemento, Id, Momento, Proyecto, Resultado, carpetas::Carpeta,
    elementos::reglas,
};
use slint::{
    ComponentHandle, DataTransfer, Model, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak,
};

use super::{
    notas_lista::{Lista, Nombrando, donde_sale, nombre_de},
    notas_subtareas::{self, corto},
    tareas_selector::{self, Cambio, Campo, Selectores, nombre_proyecto, piezas},
    tareas_tarjeta::{alternar, cuenta_de},
    texto,
};
use crate::{
    DatosNotas, FilaNotas, HalladaNotas, Navegacion, OpcionMenu, PideNotas, PiezaNotas, Seccion,
    SubtareaNotas, TituloNotas, VentanaPrincipal,
    contexto::{Contexto, Escrito},
    formato,
    modelos::igualar,
    papeles::{self, Papel, Papeles},
    reloj,
};

/// Con menos títulos, el índice no ayuda.
const TITULOS: usize = 3;

/// Cuánto se espera después de la última tecla para buscar: con miles de notas,
/// buscar en cada letra trabaría la escritura.
const ESPERA_BUSCAR: Duration = Duration::from_millis(120);

/// Lo que viaja al arrastrar una nota.
struct Llevada(SharedString);

/// Un punto del texto que no depende de su ancho.
#[derive(Clone, Copy)]
struct Renglon {
    linea: usize,
    /// Qué parte de la línea quedó arriba, de 0 a 1.
    parte: f32,
}

/// Lo que hay antes de la primera línea al desplazar, como en `notas_hoja.slint`.
const SOBRE_EL_TEXTO: f32 = 8.0;

/// Dónde se suelta.
enum Destino {
    Carpeta(Id),
    Proyecto(Id),
    /// Donde no hay nada: sale de donde esté.
    Afuera,
}

#[derive(Clone)]
struct Notas(Rc<Interior>);

struct Interior {
    ctx: Contexto,
    ventana: Weak<VentanaPrincipal>,
    selectores: Selectores,
    papeles: Papeles,
    abierta: Cell<Option<Id>>,
    /// Las carpetas y los proyectos que muestran lo de adentro. Nada antes de la
    /// primera visita.
    carpetas: RefCell<Option<HashSet<Id>>>,
    /// Qué se veía arriba al ampliar la nota o al volver.
    renglon: Cell<Option<Renglon>>,
    /// Al ampliar: cuánto estaba desplazada y cuánto quedó.
    antes_de_ampliar: Cell<Option<(f32, f32)>>,
    /// Las notas con el pie de subtareas abierto.
    pies: RefCell<HashSet<Id>>,
    nombrando: Cell<Option<Nombrando>>,
    /// El título que se mostró, para no pisar lo que se está escribiendo.
    titulo: RefCell<Option<(Id, String)>>,
    escribiendo: Cell<bool>,
    /// Lo elegido en la ventanita de volver tarea, si está abierta.
    volviendo: Cell<Option<Detalles>>,
    /// Corre mientras lo escrito está sin buscar.
    por_buscar: Timer,
    modelos: Modelos,
}

#[derive(Default)]
struct Modelos {
    arbol: Rc<VecModel<FilaNotas>>,
    sueltas: Rc<VecModel<FilaNotas>>,
    halladas: Rc<VecModel<HalladaNotas>>,
    carpetas: Rc<VecModel<OpcionMenu>>,
    piezas: Rc<VecModel<PiezaNotas>>,
    piezas_tarea: Rc<VecModel<PiezaNotas>>,
    subtareas: Rc<VecModel<SubtareaNotas>>,
    indice: Rc<VecModel<TituloNotas>>,
}

impl Notas {
    fn con_datos(&self, accion: impl FnOnce(DatosNotas)) {
        if let Some(ventana) = self.0.ventana.upgrade() {
            accion(ventana.global::<DatosNotas>());
        }
    }

    fn con(&self, accion: impl FnOnce(&Contexto, Id)) {
        if let Some(id) = self.0.abierta.get() {
            accion(&self.0.ctx, id);
        }
    }

    fn pedir(&self, pide: PideNotas) {
        self.con_datos(|datos| datos.set_pide(pide));
    }

    /// Hay que refrescar después.
    fn cerrar_menus(&self) {
        self.0.selectores.cerrar();
        self.0.volviendo.take();
        self.con_datos(|datos| datos.set_menu_carpeta(false));
    }

    /// Cambia la nota que se lee. Hay que refrescar después.
    fn poner(&self, id: Option<Id>) {
        self.cerrar_menus();
        self.0.titulo.take();
        self.0.escribiendo.set(false);
        if self.0.abierta.replace(id) != id {
            self.0.antes_de_ampliar.take();
            self.con_datos(|datos| {
                datos.set_subtarea_nueva(SharedString::default());
                datos.set_desplazo(0.0);
                if id.is_none() {
                    datos.set_ampliada(false);
                }
            });
        }
    }

    // Solo la nota

    /// Muestra u oculta la lista. La nota sigue en el mismo renglón, con su
    /// cursor y lo elegido.
    fn alternar_ampliada(&self) {
        let i = &*self.0;
        self.con_datos(|datos| {
            let desplazo = datos.get_desplazo();
            i.renglon
                .set(Some(self.renglon_en(-desplazo - SOBRE_EL_TEXTO)));
            let ampliada = !datos.get_ampliada();
            if ampliada {
                i.antes_de_ampliar.set(Some((desplazo, desplazo)));
            }
            datos.set_ampliada(ampliada);
        });
    }

    fn renglon_en(&self, y: f32) -> Renglon {
        let hojas = self.0.papeles.hojas();
        let total = hojas.texto(papeles::FICHA).split('\n').count();
        let mut linea = 0;
        let (mut desde, mut alto) = hojas.lugar(papeles::FICHA, 0);
        while linea + 1 < total && desde + alto <= y {
            linea += 1;
            (desde, alto) = hojas.lugar(papeles::FICHA, linea);
        }
        Renglon {
            linea,
            parte: (y - desde) / alto.max(1.0),
        }
    }

    /// Cuánto desplazar la nota con sus renglones ya cortados en otra parte.
    fn acomodar(&self, visible: f32, total: f32) -> f32 {
        let i = &*self.0;
        let mut quedo = 0.0;
        self.con_datos(|datos| {
            quedo = datos.get_desplazo();
            let Some(renglon) = i.renglon.take() else {
                return;
            };
            let ampliada = datos.get_ampliada();
            let vuelve = i.antes_de_ampliar.get().filter(|_| !ampliada);
            quedo = match vuelve {
                // No se movió: vuelve justo a donde estaba.
                Some((antes, puesto)) if puesto == quedo => antes,
                _ => {
                    let (desde, alto) = i.papeles.hojas().lugar(papeles::FICHA, renglon.linea);
                    let y = desde + renglon.parte * alto + SOBRE_EL_TEXTO;
                    if quedo == 0.0 { 0.0 } else { -y }
                }
            };
            quedo = quedo.max(visible - total).min(0.0);
            let antes = i.antes_de_ampliar.get().filter(|_| ampliada);
            i.antes_de_ampliar
                .set(antes.map(|(antes, _)| (antes, quedo)));
        });
        quedo
    }

    // Lo que se ve

    fn pintar(
        &self,
        ventana: &VentanaPrincipal,
        almacen: &Almacen,
        ahora: &Momento,
    ) -> Resultado<()> {
        // La hoja es la misma de la ficha: solo se toca con la pantalla a la vista.
        if ventana.global::<Navegacion>().get_seccion() != Seccion::Notas {
            return Ok(());
        }
        let elementos = almacen.elementos()?;
        let carpetas = almacen.carpetas()?;
        let proyectos = almacen.proyectos()?;
        let datos = ventana.global::<DatosNotas>();
        let nota = self.0.abierta.get();
        let nota = nota.and_then(|id| elementos.iter().find(|e| e.id == id));
        if nota.is_none() && self.0.abierta.get().is_some() {
            // Se borró en otra parte.
            self.poner(None);
        }
        self.pintar_lista(&datos, &elementos, &carpetas, &proyectos);
        self.pintar_halladas(&datos, almacen)?;
        if let Some(nota) = nota {
            self.pintar_nota(&datos, nota, &carpetas, &proyectos, ahora);
            self.pintar_subtareas(&datos, nota, &elementos, &proyectos, ahora);
        }
        datos.set_volviendo(self.0.volviendo.get().is_some());
        datos.set_abierta(texto(nota.map(|n| n.id)));
        Ok(())
    }

    fn pintar_lista(
        &self,
        datos: &DatosNotas,
        elementos: &[Elemento],
        carpetas: &[Carpeta],
        proyectos: &[Proyecto],
    ) {
        let elegida = self.0.abierta.get();
        // La que se lee sale siempre, aunque solo sea una tarea.
        let sale = |e: &&Elemento| e.es_nota || e.en_notas || Some(e.id) == elegida;
        let abiertas = self.0.carpetas.borrow();
        let ninguna = HashSet::new();
        let (arbol, sueltas) = Lista {
            carpetas,
            proyectos,
            notas: elementos.iter().filter(sale).collect(),
            abiertas: abiertas.as_ref().unwrap_or(&ninguna),
            nombrando: self.0.nombrando.get(),
            elegida,
        }
        .filas();
        igualar(&self.0.modelos.arbol, arbol.filas);
        igualar(&self.0.modelos.sueltas, sueltas.filas);
        datos.set_alto_arbol(arbol.alto);
        datos.set_alto_sueltas(sueltas.alto);
    }

    fn pintar_halladas(&self, datos: &DatosNotas, almacen: &Almacen) -> Resultado<()> {
        self.0.por_buscar.stop();
        let busca = datos.get_busca();
        let halladas = almacen.buscar_notas(&busca)?;
        let halladas = halladas.into_iter().map(|hallada| HalladaNotas {
            id: texto(Some(hallada.id)),
            nombre: nombre_de(&hallada.titulo).into(),
            fragmento: hallada.fragmento.into(),
        });
        igualar(&self.0.modelos.halladas, halladas);
        datos.set_buscando(!busca.trim().is_empty());
        Ok(())
    }

    fn pintar_nota(
        &self,
        datos: &DatosNotas,
        nota: &Elemento,
        carpetas: &[Carpeta],
        proyectos: &[Proyecto],
        ahora: &Momento,
    ) {
        let i = &*self.0;
        // Lo que se acaba de escribir ya está en el campo. Al guardarlo pueden
        // cambiar los espacios, y ponerlo de nuevo movería el cursor.
        if i.ctx.sin_guardar(nota.id, Escrito::Titulo).is_none() {
            let visto = Some((nota.id, nota.titulo.clone()));
            let cambio = i.titulo.replace(visto.clone()) != visto;
            if cambio && !i.escribiendo.take() {
                datos.set_titulo(nota.titulo.as_str().into());
            }
        }
        let carpeta = carpetas.iter().find(|c| Some(c.id) == nota.carpeta);
        let nombre = carpeta.map(|c| c.nombre.as_str()).unwrap_or_default();
        datos.set_carpeta(nombre.into());
        datos.set_carpeta_corta(corto(nombre).into());
        let opcion = |id: Option<Id>, nombre: &str| OpcionMenu {
            id: texto(id),
            nombre: nombre.into(),
            elegida: id == carpeta.map(|c| c.id),
            ..OpcionMenu::default()
        };
        let opciones = carpetas.iter().map(|c| opcion(Some(c.id), &c.nombre));
        igualar(
            &i.modelos.carpetas,
            opciones.chain([opcion(None, "Sin carpeta")]),
        );
        datos.set_es_tarea(!nota.es_nota);
        datos.set_es_subtarea(nota.padre.is_some());
        let dia = nota.creada_en.with_timezone(&Local).date_naive();
        let mes = formato::mes(dia).to_lowercase();
        datos.set_fecha(format!("{} {}", dia.day(), &mes[..3]).into());

        let ver = |campos: &[Campo], detalles: &Detalles| {
            let piezas = piezas(campos, detalles, proyectos, ahora.dia);
            piezas.into_iter().map(|pieza| PiezaNotas {
                texto: if pieza.campo == "proyecto" {
                    corto(&pieza.texto).into()
                } else {
                    pieza.texto
                },
                campo: pieza.campo,
                nombre: pieza.nombre,
                vacia: pieza.vacia,
                puntos: pieza.puntos,
            })
        };
        igualar(&i.modelos.piezas, ver(&[Campo::Proyecto], &detalles(nota)));
        if let Some(elegidos) = i.volviendo.get() {
            let campos = [Campo::Proyecto, Campo::Friccion, Campo::Fecha];
            igualar(&i.modelos.piezas_tarea, ver(&campos, &elegidos));
        }

        i.papeles.poner(
            papeles::FICHA,
            Papel {
                id: nota.id,
                es_rutina: false,
                texto: &nota.texto,
                sin_casillas: false,
                tamano: 15.0,
            },
        );
        let titulos = i.papeles.hojas().titulos(papeles::FICHA);
        let titulos = if titulos.len() < TITULOS {
            Vec::new()
        } else {
            titulos
        };
        let titulos = titulos.into_iter().map(|titulo| TituloNotas {
            nombre: sin_signos(&titulo.texto).into(),
            linea: titulo.linea as i32,
            grande: titulo.nivel < 3,
        });
        igualar(&i.modelos.indice, titulos);
    }

    fn pintar_subtareas(
        &self,
        datos: &DatosNotas,
        nota: &Elemento,
        elementos: &[Elemento],
        proyectos: &[Proyecto],
        ahora: &Momento,
    ) {
        let madre = elementos.iter().find(|e| Some(e.id) == nota.padre);
        let madre = madre.map(|m| nombre_de(&m.titulo)).unwrap_or_default();
        datos.set_madre(madre.into());
        datos.set_madre_corta(corto(madre).into());
        let lleva = notas_subtareas::lleva(nota, elementos);
        let (filas, cuenta) = if lleva {
            let filas = notas_subtareas::filas(nota, elementos, proyectos, ahora.dia);
            (filas, cuenta_de(elementos, nota.id))
        } else {
            Default::default()
        };
        datos.set_alto_subtareas(notas_subtareas::alto(&filas));
        datos.set_pie_abierto(self.0.pies.borrow().contains(&nota.id));
        igualar(&self.0.modelos.subtareas, filas);
        datos.set_cuenta(cuenta.into());
        datos.set_lleva_subtareas(lleva);
    }

    // Notas

    fn llegar(&self, id: Option<Id>) {
        let i = &*self.0;
        self.agregar_subtarea();
        i.nombrando.take();
        let actual = i.abierta.get();
        let leido = i.ctx.leer(|almacen, _| {
            let elementos = almacen.elementos()?;
            let existe = |id: &Id| elementos.iter().any(|e| e.id == *id);
            let primera = || reglas::notas(&elementos).find(|e| e.es_nota).map(|e| e.id);
            let abre = id.or(actual.filter(existe)).or_else(primera);
            let nota = elementos.iter().find(|e| Some(e.id) == abre);
            let carpetas = almacen.carpetas()?;
            let camino = nota.map(|nota| donde_sale(&carpetas, nota));
            Ok((abre, camino.unwrap_or_default()))
        });
        let Some((abre, camino)) = leido else { return };
        // Si se llega a una nota, que se vea en la lista. Al volver, se
        // recuerda lo que estaba abierto.
        if id.is_some() || i.carpetas.borrow().is_none() {
            self.abrir_carpetas(camino);
        }
        self.poner(abre);
        if id.is_some() {
            self.con_datos(|datos| {
                datos.set_viendo_lista(false);
                datos.set_busca(SharedString::default());
            });
        }
    }

    fn abrir(&self, id: Id) {
        self.terminar_nombre();
        self.agregar_subtarea();
        self.poner(Some(id));
        self.con_datos(|datos| {
            datos.set_viendo_lista(false);
            datos.set_busca(SharedString::default());
            datos.set_pide(PideNotas::Pantalla);
        });
        self.0.ctx.refrescar();
    }

    fn nueva(&self, carpeta: Option<Id>, proyecto: Option<Id>) {
        self.terminar_nombre();
        self.agregar_subtarea();
        let creada = self.0.ctx.cambiar(|almacen, ahora| {
            // Las que quedaron vacías no se conservan.
            almacen.borrar_vacias(None, ahora)?;
            Ok(almacen.crear_nota("", carpeta, proyecto, ahora)?.0)
        });
        if let Some(id) = creada {
            self.abrir_carpetas(carpeta.or(proyecto));
            self.abrir(id);
            self.pedir(PideNotas::Titulo);
        }
    }

    fn titular(&self, nuevo: &str) {
        self.con(|ctx, id| {
            // Una subtarea no puede quedar sin título: guarda el último.
            let mut es_subtarea = false;
            self.con_datos(|datos| es_subtarea = datos.get_es_subtarea());
            if es_subtarea && nuevo.trim().is_empty() {
                return;
            }
            self.0.escribiendo.set(true);
            let renombrar = move |almacen: &mut Almacen, titulo: &str, ahora: &Momento| {
                almacen.renombrar(id, titulo, ahora).map(drop)
            };
            ctx.escribir(id, Escrito::Titulo, nuevo.into(), renombrar);
            // La lista lo muestra ya, sin esperar a que se guarde.
            let id = texto(Some(id));
            for modelo in [&self.0.modelos.arbol, &self.0.modelos.sueltas] {
                let lugar = modelo.iter().position(|fila| fila.id == id);
                if let Some(mut fila) = lugar.and_then(|lugar| modelo.row_data(lugar)) {
                    fila.nombre = nombre_de(nuevo.trim()).into();
                    modelo.set_row_data(lugar.unwrap_or_default(), fila);
                }
            }
        });
    }

    fn borrar(&self) {
        self.con(|ctx, id| {
            let cambio = ctx.cambiar(|almacen, ahora| almacen.borrar(id, ahora));
            if let Some(cambio) = cambio {
                self.pedir(PideNotas::Pantalla);
                ctx.avisar_deshacer("Se borró", cambio);
            }
        });
    }

    fn mover(&self, id: Id, destino: Destino) {
        let ctx = &self.0.ctx;
        let cambio = ctx.cambiar(|almacen, ahora| {
            let nota = almacen.elemento(id)?;
            let carpetas = almacen.carpetas()?;
            let proyectos = almacen.proyectos()?;
            let carpeta = |id| carpetas.iter().find(|c| Some(c.id) == id);
            let proyecto = |id| proyectos.iter().find(|p| Some(p.id) == id);
            let en_carpeta = carpeta(nota.carpeta).is_some();
            // Sin carpeta sale en su proyecto.
            let suyo = proyecto(nota.proyecto);
            Ok(match destino {
                Destino::Carpeta(a) if nota.carpeta != Some(a) => {
                    let nombre = carpeta(Some(a)).map(|c| c.nombre.as_str());
                    let dice = format!("Quedó en {}", nombre.unwrap_or_default());
                    Some((dice, almacen.poner_carpeta(id, Some(a), ahora)?))
                }
                Destino::Proyecto(a) if en_carpeta || nota.proyecto != Some(a) => {
                    let nombre = proyecto(Some(a)).map(nombre_proyecto);
                    let cambio = almacen.poner_carpeta(id, None, ahora)?;
                    let cambio = cambio.y(almacen.poner_proyecto(id, Some(a), ahora)?);
                    Some((format!("Quedó en {}", nombre.unwrap_or_default()), cambio))
                }
                Destino::Afuera if en_carpeta => {
                    let dice = match suyo {
                        Some(proyecto) => format!("Quedó en {}", nombre_proyecto(proyecto)),
                        None => "Quedó fuera de la carpeta".into(),
                    };
                    self.abrir_carpetas(suyo.map(|p| p.id));
                    Some((dice, almacen.poner_carpeta(id, None, ahora)?))
                }
                Destino::Afuera => match suyo {
                    Some(proyecto) => Some((
                        format!("Quedó fuera de {}", nombre_proyecto(proyecto)),
                        almacen.poner_proyecto(id, None, ahora)?,
                    )),
                    None => None,
                },
                _ => None,
            })
        });
        if let Some((dice, cambio)) = cambio.flatten() {
            ctx.avisar_deshacer(dice, cambio);
        }
    }

    // Una tarea o solo una nota

    fn prender(&self) {
        self.con(|ctx, id| {
            let nota = ctx.leer(|almacen, _| almacen.elemento(id));
            let Some(nota) = nota else { return };
            let ya = self.0.volviendo.get().is_some();
            self.cerrar_menus();
            self.agregar_subtarea();
            if nota.es_nota {
                self.0.volviendo.set((!ya).then(|| detalles(&nota)));
                ctx.refrescar();
                return;
            }
            let cambio = ctx.cambiar(|almacen, ahora| almacen.volver_nota(id, ahora));
            if let Some(cambio) = cambio {
                ctx.avisar_deshacer("Ahora es solo una nota", cambio);
            }
        });
    }

    fn volver_tarea(&self) {
        self.con(|ctx, id| {
            let Some(detalles) = self.0.volviendo.get() else {
                return;
            };
            let dicho = ctx.cambiar(|almacen, ahora| {
                almacen.volver_tarea(id, detalles, ahora)?;
                let cuando = formato::dicho(almacen.elemento(id)?.fecha, ahora.dia);
                Ok(match reglas::arbol(&almacen.elementos()?, id).len() {
                    0 => format!("Ya es una tarea, {cuando}"),
                    n => {
                        let suyas = notas_subtareas::cuantas(n);
                        format!("Ya es una tarea con {suyas}, {cuando}")
                    }
                })
            });
            if let Some(dicho) = dicho {
                self.cerrar_menus();
                self.que_se_vea(id);
                let c = ctx.clone();
                ctx.avisar_ver(dicho, move || {
                    c.ir(Seccion::Tareas, Some(id));
                });
            }
        });
    }

    // Subtareas

    /// Agrega la que se estaba escribiendo, si tiene algo.
    fn agregar_subtarea(&self) {
        let mut titulo = SharedString::default();
        self.con_datos(|datos| {
            titulo = datos.get_subtarea_nueva();
            datos.set_subtarea_nueva(SharedString::default());
        });
        if titulo.trim().is_empty() {
            return;
        }
        self.con(|ctx, id| {
            let creada = ctx.cambiar(|almacen, ahora| almacen.crear_subtarea(id, &titulo, ahora));
            if creada.is_none() {
                self.con_datos(|datos| datos.set_subtarea_nueva(titulo));
            }
        });
    }

    /// Muestra u oculta la lista del pie de esta nota.
    fn alternar_pie(&self) {
        self.agregar_subtarea();
        self.con(|ctx, id| {
            {
                let mut pies = self.0.pies.borrow_mut();
                if !pies.remove(&id) {
                    pies.insert(id);
                }
            }
            ctx.refrescar();
        });
    }

    /// Abre la nota de una subtarea.
    fn abrir_nota_de(&self, id: Id) {
        let listo = self
            .0
            .ctx
            .cambiar(|almacen, ahora| almacen.abrir_nota(id, ahora));
        if listo.is_some() {
            self.abrir(id);
            self.que_se_vea(id);
        }
    }

    fn abrir_madre(&self) {
        self.con(|ctx, id| {
            let madre = ctx.leer(|almacen, _| Ok(almacen.elemento(id)?.padre));
            if let Some(madre) = madre.flatten() {
                self.abrir(madre);
                self.que_se_vea(madre);
            }
        });
    }

    // Carpetas y proyectos

    /// Muestra lo de adentro. Hay que refrescar después.
    fn abrir_carpetas(&self, ids: impl IntoIterator<Item = Id>) {
        let mut abiertas = self.0.carpetas.borrow_mut();
        abiertas.get_or_insert_default().extend(ids);
    }

    /// Abre lo que haga falta para ver una nota en la lista, y refresca.
    fn que_se_vea(&self, id: Id) {
        let ctx = &self.0.ctx;
        let camino =
            ctx.leer(|almacen, _| Ok(donde_sale(&almacen.carpetas()?, &almacen.elemento(id)?)));
        self.abrir_carpetas(camino.into_iter().flatten());
        ctx.refrescar();
    }

    fn alternar_carpeta(&self, id: Id) {
        self.terminar_nombre();
        {
            let mut abiertas = self.0.carpetas.borrow_mut();
            let abiertas = abiertas.get_or_insert_default();
            if !abiertas.remove(&id) {
                abiertas.insert(id);
            }
        }
        self.0.ctx.refrescar();
    }

    fn nombrar(&self, cual: Nombrando) {
        self.terminar_nombre();
        let nombre = match cual {
            Nombrando::Nueva(en) => {
                self.abrir_carpetas(en);
                Some(String::new())
            }
            Nombrando::Cambia(id) => self.0.ctx.leer(|almacen, _| {
                let carpetas = almacen.carpetas()?;
                let suya = carpetas.into_iter().find(|c| c.id == id);
                Ok(suya.map(|c| c.nombre).unwrap_or_default())
            }),
        };
        let Some(nombre) = nombre else { return };
        self.0.nombrando.set(Some(cual));
        self.con_datos(|datos| {
            datos.set_nombre(nombre.into());
            datos.set_busca(SharedString::default());
            datos.set_viendo_lista(true);
            datos.set_turno_nombre(datos.get_turno_nombre() + 1);
        });
        self.0.ctx.refrescar();
    }

    /// Guarda el nombre que se escribía. Vacío, no hace nada.
    fn terminar_nombre(&self) {
        let Some(nombrando) = self.0.nombrando.take() else {
            return;
        };
        let mut nombre = SharedString::default();
        self.con_datos(|datos| nombre = datos.get_nombre());
        let ctx = &self.0.ctx;
        if !nombre.trim().is_empty() {
            match nombrando {
                Nombrando::Nueva(en) => {
                    let creada =
                        ctx.cambiar(|almacen, ahora| almacen.crear_carpeta(&nombre, en, ahora));
                    self.abrir_carpetas(creada.map(|(id, _)| id));
                }
                Nombrando::Cambia(id) => {
                    ctx.cambiar(|almacen, ahora| almacen.renombrar_carpeta(id, &nombre, ahora));
                }
            }
        }
        ctx.refrescar();
    }

    fn cancelar_nombre(&self) {
        self.0.nombrando.take();
        self.pedir(PideNotas::Pantalla);
        self.0.ctx.refrescar();
    }

    fn borrar_carpeta(&self, id: Id) {
        self.terminar_nombre();
        let ctx = &self.0.ctx;
        let cambio = ctx.cambiar(|almacen, ahora| almacen.borrar_carpeta(id, ahora));
        if let Some(cambio) = cambio {
            ctx.avisar_deshacer("Se borró la carpeta. Sus notas siguen aquí", cambio);
        }
    }

    fn elegir_carpeta(&self, carpeta: Option<Id>) {
        self.cerrar_menus();
        self.con(|ctx, id| {
            ctx.cambiar(|almacen, ahora| almacen.poner_carpeta(id, carpeta, ahora));
            self.que_se_vea(id);
        });
    }

    /// Si ya hay una con ese nombre, usa esa.
    fn crear_y_elegir(&self, nombre: &str) {
        let busca = nucleo::plegar(nombre.trim());
        if busca.is_empty() {
            return;
        }
        let id = self.0.ctx.cambiar(|almacen, ahora| {
            let ya = almacen.carpetas()?;
            let misma = |c: &&Carpeta| c.padre.is_none() && nucleo::plegar(&c.nombre) == busca;
            match ya.iter().find(misma) {
                Some(carpeta) => Ok(carpeta.id),
                None => Ok(almacen.crear_carpeta(nombre, None, ahora)?.0),
            }
        });
        if id.is_some() {
            self.elegir_carpeta(id);
        }
    }

    // Teclado y toques

    fn buscar_pronto(&self) {
        let mut vacio = false;
        self.con_datos(|datos| vacio = datos.get_busca().trim().is_empty());
        if vacio {
            return self.buscar();
        }
        let n = self.clone();
        let espera = &self.0.por_buscar;
        espera.start(TimerMode::SingleShot, ESPERA_BUSCAR, move || n.buscar());
    }

    fn buscar(&self) {
        self.con_datos(|datos| {
            self.0
                .ctx
                .leer(|almacen, _| self.pintar_halladas(&datos, almacen));
        });
    }

    fn escapar(&self) {
        let mut con_menu = self.0.selectores.esta_abierto();
        self.0.selectores.cerrar();
        self.con_datos(|datos| {
            con_menu |= datos.get_menu_carpeta();
            datos.set_menu_carpeta(false);
        });
        let mut ampliada = false;
        self.con_datos(|datos| ampliada = datos.get_ampliada());
        if !con_menu && self.0.volviendo.take().is_none() && ampliada {
            self.alternar_ampliada();
        }
        self.0.ctx.refrescar();
    }

    fn tocar_fuera(&self, x: f32, y: f32, repetir: bool) {
        self.cerrar_menus();
        self.0.ctx.refrescar();
        if let Some(ventana) = self.0.ventana.upgrade()
            && repetir
        {
            tareas_selector::repetir_toque(&ventana, x, y);
        }
    }
}

pub fn conectar(
    ctx: &Contexto,
    ventana: &VentanaPrincipal,
    papeles: &Papeles,
    selectores: &Selectores,
) {
    let notas = Notas(Rc::new(Interior {
        ctx: ctx.clone(),
        ventana: ventana.as_weak(),
        selectores: selectores.clone(),
        papeles: papeles.clone(),
        abierta: Cell::default(),
        carpetas: RefCell::default(),
        renglon: Cell::default(),
        antes_de_ampliar: Cell::default(),
        pies: RefCell::default(),
        nombrando: Cell::default(),
        titulo: RefCell::default(),
        escribiendo: Cell::default(),
        volviendo: Cell::default(),
        por_buscar: Timer::default(),
        modelos: Modelos::default(),
    }));
    let datos = ventana.global::<DatosNotas>();
    let modelos = &notas.0.modelos;
    datos.set_arbol(ModelRc::from(modelos.arbol.clone()));
    datos.set_sueltas(ModelRc::from(modelos.sueltas.clone()));
    datos.set_halladas(ModelRc::from(modelos.halladas.clone()));
    datos.set_carpetas(ModelRc::from(modelos.carpetas.clone()));
    datos.set_piezas(ModelRc::from(modelos.piezas.clone()));
    datos.set_piezas_tarea(ModelRc::from(modelos.piezas_tarea.clone()));
    datos.set_subtareas(ModelRc::from(modelos.subtareas.clone()));
    datos.set_indice(ModelRc::from(modelos.indice.clone()));

    let n = notas.clone();
    ctx.al_llegar(Seccion::Notas, move |_, id| n.llegar(id));
    // Salir con una subtarea a medias también la agrega, y cerrar la app.
    for seccion in [
        Seccion::Home,
        Seccion::Tareas,
        Seccion::Proyectos,
        Seccion::Rutinas,
        Seccion::Ajustes,
    ] {
        let n = notas.clone();
        ctx.al_llegar(seccion, move |_, _| {
            n.agregar_subtarea();
            n.con_datos(|datos| datos.set_ampliada(false));
        });
    }
    let n = notas.clone();
    ctx.al_cerrar(move || {
        n.terminar_nombre();
        n.agregar_subtarea();
    });
    let n = notas.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| n.pintar(ventana, almacen, ahora));
    conectar_selectores(&notas);

    datos.on_empacar(|id| {
        let mut paquete = DataTransfer::default();
        paquete.set_user_data(Rc::new(Llevada(id)));
        paquete
    });
    datos.on_desempacar(|paquete| {
        let nota = paquete.user_data();
        let nota = nota.and_then(|dato| dato.downcast::<Llevada>().ok());
        nota.map(|nota| nota.0.clone()).unwrap_or_default()
    });

    /// Conecta lo que recibe un id. Vacío es ninguno.
    macro_rules! con_id {
        ($conecta:ident, |$n:ident, $id:ident| $accion:expr) => {
            let $n = notas.clone();
            datos.$conecta(move |id| {
                let $id: Option<Id> = id.parse().ok();
                $accion;
            });
        };
    }
    con_id!(on_nueva_nota, |n, id| n.nueva(id, None));
    con_id!(on_nueva_nota_en_proyecto, |n, id| n.nueva(None, id));
    con_id!(on_marcar_subtarea, |n, id| if let Some(id) = id {
        alternar(&n.0.ctx, id)
    });
    con_id!(on_abrir_nota_de, |n, id| if let Some(id) = id {
        n.abrir_nota_de(id)
    });
    con_id!(on_nueva_carpeta, |n, id| n.nombrar(Nombrando::Nueva(id)));
    con_id!(on_elegir_carpeta, |n, id| n.elegir_carpeta(id));
    con_id!(on_abrir, |n, id| if let Some(id) = id {
        n.abrir(id)
    });
    con_id!(on_alternar_carpeta, |n, id| if let Some(id) = id {
        n.alternar_carpeta(id)
    });
    con_id!(on_renombrar_carpeta, |n, id| if let Some(id) = id {
        n.nombrar(Nombrando::Cambia(id))
    });
    con_id!(on_borrar_carpeta, |n, id| if let Some(id) = id {
        n.borrar_carpeta(id)
    });
    let n = notas.clone();
    datos.on_mover(move |id, carpeta| {
        if let Ok(id) = id.parse() {
            let carpeta = carpeta.parse().ok();
            n.mover(id, carpeta.map_or(Destino::Afuera, Destino::Carpeta));
        }
    });
    let n = notas.clone();
    datos.on_mover_a_proyecto(move |id, proyecto| {
        if let (Ok(id), Ok(proyecto)) = (id.parse(), proyecto.parse()) {
            n.mover(id, Destino::Proyecto(proyecto));
        }
    });
    let n = notas.clone();
    datos.on_abrir_primera(move || {
        if n.0.por_buscar.running() {
            n.buscar();
        }
        if let Some(primera) = n.0.modelos.halladas.row_data(0)
            && let Ok(id) = primera.id.parse()
        {
            n.abrir(id);
        }
    });
    let n = notas.clone();
    datos.on_acomodar(move |visible, total| n.acomodar(visible, total));
    let n = notas.clone();
    datos.on_titular(move |titulo| n.titular(&titulo));
    let n = notas.clone();
    datos.on_crear_y_elegir_carpeta(move |nombre| n.crear_y_elegir(&nombre));
    let n = notas.clone();
    datos.on_tocar_fuera(move |x, y, repetir| n.tocar_fuera(x, y, repetir));
    let hojas = papeles.hojas().clone();
    datos.on_lugar(move |linea| hojas.lugar(papeles::FICHA, linea as usize).0);
    let hojas = papeles.hojas().clone();
    datos.on_al_texto(move || hojas.seleccionar(papeles::FICHA, (0, 0), (0, 0)));

    /// Conecta lo que no recibe nada.
    macro_rules! sin_nada {
        ($($conecta:ident => $accion:ident),* $(,)?) => {$(
            let n = notas.clone();
            datos.$conecta(move || n.$accion());
        )*};
    }
    sin_nada!(
        on_terminar_nombre => terminar_nombre,
        on_cancelar_nombre => cancelar_nombre,
        on_buscar => buscar_pronto,
        on_borrar => borrar,
        on_prender => prender,
        on_volver_tarea => volver_tarea,
        on_escapar => escapar,
        on_abrir_madre => abrir_madre,
        on_agregar_subtarea => agregar_subtarea,
        on_alternar_pie => alternar_pie,
        on_alternar_ampliada => alternar_ampliada,
    );
}

fn conectar_selectores(notas: &Notas) {
    let selectores = &notas.0.selectores;
    let (n, m) = (notas.clone(), notas.clone());
    selectores.registrar(
        "notas",
        move |almacen| {
            let nota = n.0.abierta.get().map(|id| almacen.elemento(id));
            Ok(nota.transpose()?.as_ref().map(detalles))
        },
        move |cambio| {
            m.con(|ctx, id| {
                if let Cambio::Proyecto(proyecto) = cambio {
                    ctx.cambiar(|almacen, ahora| almacen.poner_proyecto(id, proyecto, ahora));
                    m.que_se_vea(id);
                }
            });
        },
    );
    let (n, m) = (notas.clone(), notas.clone());
    selectores.registrar(
        "volver",
        move |_| Ok(n.0.volviendo.get()),
        move |cambio| {
            if let Some(mut detalles) = m.0.volviendo.get() {
                cambio.en(&mut detalles, reloj::ahora().dia);
                m.0.volviendo.set(Some(detalles));
            }
        },
    );
}

fn detalles(nota: &Elemento) -> Detalles {
    Detalles {
        estado: nota.estado,
        proyecto: nota.proyecto,
        friccion: nota.friccion,
        fecha: nota.fecha,
        hora: nota.hora,
    }
}

/// Un título como se lee, sin los signos de Markdown.
fn sin_signos(titulo: &str) -> String {
    titulo
        .replace("**", "")
        .replace("==", "")
        .replace(['`', '*'], "")
}
