//! Las hojas abiertas: reciben lo que pasa en la ventana y responden con lo que
//! hay que pintar. La macro [`crate::puente`] las une con los tipos de Slint.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

use slint::{Model, VecModel, fontique_012::shared_collection, platform::Key};

use crate::{
    analisis::{Casilla, Tipo},
    documento::{Punto, Seleccion, Tramo},
    medida::Medidor,
    vista::{Bajo, Cursor, Paso, Pintura, Vista},
};

/// Lo que cambia en la ventana después de cada acción.
#[derive(Debug, Clone, Default)]
pub struct Estado {
    pub alto: f32,
    pub vacia: bool,
    pub mano: bool,
    pub arrastrando: bool,
    /// Hay texto elegido: el cursor no se ve.
    pub eligiendo: bool,
    pub cursor: Cursor,
    pub linea: String,
    /// Cambia si hay que mostrar `mostrar`: la línea del cursor.
    pub turno: i32,
    pub mostrar: (f32, f32),
}

/// La ventana, vista desde aquí. La escribe [`crate::puente`].
pub trait Ventana {
    fn escala(&self) -> f32;
    /// `pintura` es nada si lo pintado sigue igual.
    fn poner(&self, cual: usize, estado: Estado, pintura: Option<Pintura>);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    /// La tecla no es del editor.
    Ninguna,
    Hecha,
    Copiar,
    Cortar,
    Pegar,
}

#[derive(Debug, Clone, Default)]
pub struct Clic {
    pub enfocar: bool,
    pub copiar: Option<String>,
}

/// Un título de la nota, para el índice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Titulo {
    pub nivel: u8,
    pub texto: String,
    pub linea: usize,
}

struct Hoja {
    vista: Vista,
    tamano: f32,
    ancho: f32,
    /// Ver `Editor.resto-x` en `editor.slint`.
    resto: (f32, f32),
    /// La escala con la que se pintó.
    escala: f32,
    /// Desde dónde y hasta dónde se ve.
    visible: (f32, f32),
    pintadas: Range<usize>,
    turno: i32,
}

type Aviso<T> = RefCell<Option<Rc<dyn Fn(usize, T)>>>;

struct Interior {
    hojas: Vec<RefCell<Hoja>>,
    ventana: Box<dyn Ventana>,
    inicio: Instant,
    /// El reloj de las pruebas. Con él, el de verdad no cuenta.
    detenido: Cell<Option<Duration>>,
    al_cambiar: Aviso<()>,
    al_abrir_enlace: Aviso<String>,
    al_copiar_codigo: Aviso<()>,
}

/// Se puede clonar: todas las copias son las mismas hojas.
#[derive(Clone)]
pub struct Hojas(Rc<Interior>);

impl Hojas {
    /// Hay que llamarla con la ventana ya creada, cuando Slint conoce las
    /// fuentes de los `.slint`.
    pub fn new(cuantas: usize, letra: &str, codigo: &str, ventana: Box<dyn Ventana>) -> Self {
        let medidor = Medidor::new(shared_collection(), letra, codigo);
        let medidor = Rc::new(RefCell::new(medidor));
        let hojas = (0..cuantas)
            .map(|_| {
                RefCell::new(Hoja {
                    vista: Vista::new(medidor.clone()),
                    tamano: 15.0,
                    ancho: 0.0,
                    resto: (0.0, 0.0),
                    escala: 1.0,
                    visible: (0.0, 0.0),
                    pintadas: 0..0,
                    turno: 0,
                })
            })
            .collect();
        Self(Rc::new(Interior {
            hojas,
            ventana,
            inicio: Instant::now(),
            detenido: Cell::default(),
            al_cambiar: Aviso::default(),
            al_abrir_enlace: Aviso::default(),
            al_copiar_codigo: Aviso::default(),
        }))
    }

    // --- para la app

    /// Muestra otra nota, con el cursor al principio y sin nada que deshacer.
    pub fn abrir(&self, cual: usize, texto: &str) {
        self.con(cual, true, |hoja| hoja.vista.abrir(texto));
    }

    /// El texto de la nota abierta cambió fuera del editor, por ejemplo al
    /// marcar una subtarea. Conserva el cursor y se puede deshacer.
    pub fn reemplazar(&self, cual: usize, texto: &str) {
        self.con(cual, false, |hoja| {
            hoja.vista.editar(|doc| doc.reemplazar(texto));
            // Quien lo cambió ya lo sabe.
            hoja.vista.sacar_cambiado();
        });
    }

    pub fn texto(&self, cual: usize) -> String {
        self.0.hojas[cual].borrow().vista.doc().texto()
    }

    /// Las casillas con su texto, su estado, su línea y su subtítulo.
    pub fn casillas(&self, cual: usize) -> Vec<Casilla> {
        self.0.hojas[cual].borrow().vista.doc().casillas()
    }

    pub fn titulos(&self, cual: usize) -> Vec<Titulo> {
        let hoja = self.0.hojas[cual].borrow();
        let doc = hoja.vista.doc();
        (0..doc.total())
            .filter_map(|linea| match doc.tipo(linea).tipo {
                Tipo::Titulo(nivel) => Some(Titulo {
                    nivel,
                    texto: doc.linea(linea)[nivel as usize + 1..].to_owned(),
                    linea,
                }),
                _ => None,
            })
            .collect()
    }

    /// Pone el cursor al final de una línea.
    pub fn ir_a(&self, cual: usize, linea: usize) {
        self.con(cual, true, |hoja| {
            let punto = Punto::new(linea, usize::MAX);
            hoja.vista
                .editar(|doc| doc.seleccionar(Seleccion::en(punto)));
        });
    }

    /// Selecciona entre dos posiciones, cada una con su línea y su byte.
    pub fn seleccionar(&self, cual: usize, desde: (usize, usize), hasta: (usize, usize)) {
        self.con(cual, true, |hoja| {
            let seleccion = Seleccion {
                ancla: Punto::new(desde.0, desde.1),
                cursor: Punto::new(hasta.0, hasta.1),
            };
            hoja.vista.editar(|doc| doc.seleccionar(seleccion));
        });
    }

    /// Dónde empieza una línea y cuánto mide, para desplazarse hasta ella.
    pub fn lugar(&self, cual: usize, linea: usize) -> (f32, f32) {
        self.0.hojas[cual].borrow().vista.lugar(linea)
    }

    /// `sin_casillas` oculta las líneas que ya se ven como subtareas.
    pub fn configurar(&self, cual: usize, tamano: f32, sin_casillas: bool) {
        self.con(cual, false, |hoja| {
            hoja.tamano = tamano;
            hoja.vista.poner_sin_casillas(sin_casillas);
        });
    }

    /// La persona cambió el texto de una hoja.
    pub fn al_cambiar(&self, aviso: impl Fn(usize) + 'static) {
        *self.0.al_cambiar.borrow_mut() = Some(Rc::new(move |cual, ()| aviso(cual)));
    }

    /// Ctrl+clic en un enlace. La dirección es siempre `http` o `https`.
    pub fn al_abrir_enlace(&self, aviso: impl Fn(&str) + 'static) {
        *self.0.al_abrir_enlace.borrow_mut() =
            Some(Rc::new(move |_, enlace: String| aviso(&enlace)));
    }

    pub fn al_copiar_codigo(&self, aviso: impl Fn() + 'static) {
        *self.0.al_copiar_codigo.borrow_mut() = Some(Rc::new(move |_, ()| aviso()));
    }

    // --- para la ventana

    /// `resto` es dónde empieza la hoja dentro de su pixel, y `visible`, desde
    /// dónde y cuánto se ve.
    pub fn medidas(
        &self,
        cual: usize,
        enfocada: bool,
        ancho: f32,
        resto: (f32, f32),
        (desde, alto): (f32, f32),
    ) {
        let Some(celda) = self.0.hojas.get(cual) else {
            return;
        };
        let hoja = celda.borrow();
        let igual = (hoja.ancho, hoja.resto) == (ancho, resto)
            && hoja.escala == self.0.ventana.escala()
            && hoja.vista.enfocada() == enfocada;
        let basta = igual && {
            let cerca = hoja.vista.lineas_entre(desde, desde + alto, 200.0);
            hoja.pintadas.start <= cerca.start && cerca.end <= hoja.pintadas.end
        };
        drop(hoja);
        if basta {
            celda.borrow_mut().visible = (desde, desde + alto);
            return;
        }
        self.con(cual, false, |hoja| {
            hoja.vista.enfocar(enfocada);
            hoja.ancho = ancho;
            hoja.resto = resto;
            hoja.visible = (desde, desde + alto);
        });
    }

    pub fn foco(&self, cual: usize, enfocada: bool) {
        self.con(cual, false, |hoja| hoja.vista.enfocar(enfocada));
    }

    pub fn recibir(&self, cual: usize, texto: &str) {
        self.con(cual, true, |hoja| hoja.vista.editar(|doc| doc.pegar(texto)));
    }

    pub fn seleccionado(&self, cual: usize) -> String {
        self.0.hojas[cual].borrow().vista.doc().seleccionado()
    }

    pub fn borrar_seleccion(&self, cual: usize) {
        self.con(cual, true, |hoja| {
            hoja.vista.editar(|doc| doc.borrar_seleccion());
        });
    }

    pub fn tecla(
        &self,
        cual: usize,
        texto: &str,
        control: bool,
        mayus: bool,
        alt: bool,
        pagina: f32,
    ) -> Accion {
        let ahora = self.ahora();
        let sin_seleccion = self.0.hojas[cual].borrow().vista.doc().seleccion().vacia();
        let Some(orden) = Orden::de(texto, control, mayus, alt) else {
            return Accion::Ninguna;
        };
        match orden {
            Orden::Copiar if sin_seleccion => return Accion::Hecha,
            Orden::Cortar if sin_seleccion => return Accion::Hecha,
            Orden::Copiar => return Accion::Copiar,
            Orden::Cortar => return Accion::Cortar,
            Orden::Pegar => return Accion::Pegar,
            _ => {}
        }
        let mut accion = Accion::Hecha;
        self.con(cual, true, |hoja| {
            let vista = &mut hoja.vista;
            if let Orden::Mover(paso) = orden {
                vista.mover(paso, mayus, pagina);
                return;
            }
            vista.editar(|doc| {
                doc.ahora = ahora;
                match orden {
                    Orden::Escribir => doc.escribir(texto),
                    Orden::Partir => doc.partir(),
                    Orden::Marcar => {
                        let linea = doc.seleccion().extremos().0.linea;
                        if matches!(doc.tipo(linea).tipo, Tipo::Casilla { .. }) {
                            doc.marcar(linea);
                        } else {
                            doc.partir();
                        }
                    }
                    Orden::BorrarAtras(tramo) => doc.borrar_atras(tramo),
                    Orden::BorrarAdelante(tramo) => doc.borrar_adelante(tramo),
                    Orden::Sangrar | Orden::QuitarSangria => {
                        let hecho = if orden == Orden::Sangrar {
                            doc.sangrar()
                        } else {
                            doc.quitar_sangria()
                        };
                        if !hecho {
                            accion = Accion::Ninguna;
                        }
                    }
                    Orden::Casillas => doc.alternar_casillas(),
                    Orden::Envolver(signo) => doc.envolver(signo),
                    Orden::Deshacer => doc.deshacer(),
                    Orden::Rehacer => doc.rehacer(),
                    Orden::Todo => doc.seleccionar_todo(),
                    Orden::Copiar | Orden::Cortar | Orden::Pegar | Orden::Mover(_) => {}
                }
            });
        });
        accion
    }

    pub fn pulsar(&self, cual: usize, x: f32, y: f32, control: bool, mayus: bool) -> Clic {
        let bajo = self.0.hojas[cual].borrow().vista.bajo(x, y);
        match bajo {
            Bajo::Marca(linea) => {
                self.con(cual, false, |hoja| {
                    hoja.vista.editar(|doc| doc.marcar(linea));
                });
                Clic::default()
            }
            Bajo::Copiar(linea) => {
                let codigo = self.0.hojas[cual].borrow().vista.codigo_desde(linea);
                avisar(&self.0.al_copiar_codigo, cual, ());
                Clic {
                    enfocar: false,
                    copiar: Some(codigo),
                }
            }
            Bajo::Enlace(enlace) if control => {
                if es_web(&enlace) {
                    avisar(&self.0.al_abrir_enlace, cual, enlace);
                }
                Clic::default()
            }
            _ => {
                let ahora = self.ahora();
                self.con(cual, true, |hoja| {
                    hoja.vista.enfocar(true);
                    hoja.vista.pulsar(x, y, mayus, ahora);
                });
                Clic {
                    enfocar: true,
                    copiar: None,
                }
            }
        }
    }

    pub fn mover(&self, cual: usize, x: f32, y: f32) {
        let cambia = {
            let mut hoja = self.0.hojas[cual].borrow_mut();
            if hoja.vista.arrastrando() {
                // Fuera de lo visible basta con acercarse a la línea vecina.
                let (desde, hasta) = hoja.visible;
                let y = y.clamp(desde - 30.0, (hasta + 30.0).max(desde - 30.0));
                Some(hoja.vista.arrastrar(x, y))
            } else {
                None
            }
        };
        match cambia {
            Some(true) => self.con(cual, true, |_| {}),
            Some(false) => {}
            None => self.puntero(cual, Some((x, y))),
        }
    }

    pub fn soltar(&self, cual: usize) {
        self.con(cual, false, |hoja| hoja.vista.soltar());
    }

    pub fn salir(&self, cual: usize) {
        self.puntero(cual, None);
    }

    fn puntero(&self, cual: usize, donde: Option<(f32, f32)>) {
        let cambia = self.0.hojas[cual].borrow_mut().vista.poner_puntero(donde);
        if cambia {
            self.con(cual, false, |_| {});
        }
    }

    fn ahora(&self) -> Duration {
        let detenido = self.0.detenido.get();
        detenido.unwrap_or_else(|| self.0.inicio.elapsed())
    }

    /// Para las pruebas: pasa ese tiempo y el reloj queda detenido, para que
    /// un equipo ocupado no separe un doble clic.
    pub fn adelantar(&self, tiempo: Duration) {
        self.0.detenido.set(Some(self.ahora() + tiempo));
    }

    /// Hace un cambio, pinta y avisa. `muestra` pide que se vea el cursor.
    fn con(&self, cual: usize, muestra: bool, accion: impl FnOnce(&mut Hoja)) {
        let Some(celda) = self.0.hojas.get(cual) else {
            return;
        };
        let (estado, pintura, cambiado) = {
            let hoja = &mut *celda.borrow_mut();
            accion(hoja);
            hoja.escala = self.0.ventana.escala();
            hoja.vista
                .poner_medidas(hoja.ancho, hoja.tamano, hoja.escala, hoja.resto);
            hoja.vista.acomodar();
            if muestra {
                hoja.turno = hoja.turno.wrapping_add(1);
            }
            let (desde, hasta) = hoja.visible;
            hoja.pintadas = hoja.vista.lineas_entre(desde, hasta, 600.0);
            let pintura = hoja.vista.pintar(hoja.pintadas.clone());
            (hoja.estado(), pintura, hoja.vista.sacar_cambiado())
        };
        self.0.ventana.poner(cual, estado, Some(pintura));
        if cambiado {
            avisar(&self.0.al_cambiar, cual, ());
        }
    }
}

impl Hoja {
    fn estado(&self) -> Estado {
        let cursor = self.vista.cursor();
        let linea = self.vista.doc().seleccion().cursor.linea;
        let (y, alto) = self.vista.lugar(linea);
        let cabe = alto < self.visible.1 - self.visible.0 - 60.0;
        Estado {
            alto: self.vista.alto(),
            vacia: self.vista.vacia(),
            mano: self.vista.mano(),
            arrastrando: self.vista.arrastrando(),
            eligiendo: !self.vista.doc().seleccion().vacia(),
            cursor,
            linea: self.vista.doc().linea(linea).to_owned(),
            turno: self.turno,
            mostrar: if cabe {
                (y, alto)
            } else {
                (cursor.y, cursor.alto)
            },
        }
    }
}

/// Suelta el aviso antes de llamarlo: puede volver a entrar aquí.
fn avisar<T>(aviso: &Aviso<T>, cual: usize, dato: T) {
    let aviso = aviso.borrow().clone();
    if let Some(aviso) = aviso {
        aviso(cual, dato);
    }
}

fn es_web(enlace: &str) -> bool {
    let enlace = enlace.to_ascii_lowercase();
    enlace.starts_with("https://") || enlace.starts_with("http://")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orden {
    Escribir,
    Partir,
    Marcar,
    BorrarAtras(Tramo),
    BorrarAdelante(Tramo),
    Sangrar,
    QuitarSangria,
    Casillas,
    Envolver(&'static str),
    Deshacer,
    Rehacer,
    Todo,
    Copiar,
    Cortar,
    Pegar,
    Mover(Paso),
}

impl Orden {
    fn de(texto: &str, control: bool, mayus: bool, alt: bool) -> Option<Self> {
        let letra = texto.chars().next()?;
        let es = |tecla: Key| letra == char::from(tecla);
        let tramo = if control {
            Tramo::Palabra
        } else {
            Tramo::Letra
        };
        let elegir =
            |normal, con_control| Some(Self::Mover(if control { con_control } else { normal }));
        if es(Key::Return) {
            return Some(if control { Self::Marcar } else { Self::Partir });
        }
        if es(Key::Backspace) {
            return Some(Self::BorrarAtras(tramo));
        }
        if es(Key::Delete) {
            return Some(if mayus && !control {
                Self::Cortar
            } else {
                Self::BorrarAdelante(tramo)
            });
        }
        if es(Key::Insert) {
            return match (control, mayus) {
                (true, false) => Some(Self::Copiar),
                (false, true) => Some(Self::Pegar),
                _ => None,
            };
        }
        if es(Key::Tab) || es(Key::Backtab) {
            return match (control || alt, mayus || es(Key::Backtab)) {
                (true, _) => None,
                (_, true) => Some(Self::QuitarSangria),
                _ => Some(Self::Sangrar),
            };
        }
        if alt {
            return None;
        }
        if es(Key::LeftArrow) {
            return elegir(Paso::Izquierda, Paso::PalabraIzquierda);
        }
        if es(Key::RightArrow) {
            return elegir(Paso::Derecha, Paso::PalabraDerecha);
        }
        if es(Key::UpArrow) {
            return Some(Self::Mover(Paso::Arriba));
        }
        if es(Key::DownArrow) {
            return Some(Self::Mover(Paso::Abajo));
        }
        if es(Key::PageUp) {
            return Some(Self::Mover(Paso::PaginaArriba));
        }
        if es(Key::PageDown) {
            return Some(Self::Mover(Paso::PaginaAbajo));
        }
        if es(Key::Home) {
            return elegir(Paso::Inicio, Paso::Principio);
        }
        if es(Key::End) {
            return elegir(Paso::Fin, Paso::Final);
        }
        if control {
            return Some(match (texto.to_lowercase().as_str(), mayus) {
                ("l", false) => Self::Casillas,
                ("z", false) => Self::Deshacer,
                ("z", true) | ("y", _) => Self::Rehacer,
                ("b", _) => Self::Envolver("**"),
                ("i", _) => Self::Envolver("*"),
                ("e", _) => Self::Envolver("`"),
                ("h", true) => Self::Envolver("=="),
                ("a", false) => Self::Todo,
                ("c", false) => Self::Copiar,
                ("x", false) => Self::Cortar,
                ("v", _) => Self::Pegar,
                _ => return None,
            });
        }
        // Slint manda las teclas sin letra (F1, Mayús…) como estos caracteres.
        let especial = |c: char| c.is_control() || ('\u{f700}'..='\u{f7ff}').contains(&c);
        (!texto.contains(especial)).then_some(Self::Escribir)
    }
}

/// Deja `modelo` igual a `nuevos` tocando lo menos posible, para que Slint
/// conserve los elementos que solo cambian de sitio.
pub fn igualar<T: Clone + PartialEq + 'static>(
    modelo: &VecModel<T>,
    nuevos: Vec<T>,
    es_el_mismo: impl Fn(&T, &T) -> bool,
) {
    let antes = modelo.row_count();
    let igual = |i: usize, j: usize| {
        modelo
            .row_data(i)
            .is_some_and(|fila| es_el_mismo(&fila, &nuevos[j]))
    };
    let menor = antes.min(nuevos.len());
    let inicio = (0..menor).take_while(|i| igual(*i, *i)).count();
    let final_ = (0..menor - inicio)
        .take_while(|n| igual(antes - 1 - n, nuevos.len() - 1 - n))
        .count();
    let (viejos, puestos) = (antes - inicio - final_, nuevos.len() - inicio - final_);
    let comunes = viejos.min(puestos);
    if viejos + puestos > 400 {
        modelo.set_vec(nuevos);
        return;
    }
    for _ in comunes..viejos {
        modelo.remove(inicio + comunes);
    }
    for (i, fila) in nuevos.into_iter().enumerate() {
        if (inicio + comunes..inicio + puestos).contains(&i) {
            modelo.insert(i, fila);
        } else if modelo.row_data(i).as_ref() != Some(&fila) {
            modelo.set_row_data(i, fila);
        }
    }
}
