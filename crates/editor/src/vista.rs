//! Junta el texto con su dibujo: qué líneas muestran sus signos, dónde cae un
//! clic, cómo sube y baja el cursor y qué hay que pintar.

use std::{cell::RefCell, ops::Range, rc::Rc, time::Duration};

use crate::{
    analisis::{Linea, Tipo},
    dibujo::{Bloque, Dibujo, EstiloMedido, Medidas, NIVEL, RENGLON},
    documento::{Documento, Punto, Seleccion, Tramo},
    escala::Escala,
    estilo::{Clase, Tono},
    medida::{Fuente, Medidor},
};

const DOBLE_CLIC: Duration = Duration::from_millis(500);

/// Un texto para pintar. `x` e `y` son la esquina de un `Text` de Slint.
#[derive(Debug, Clone, PartialEq)]
pub struct Letras {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub texto: String,
    pub fuente: Fuente,
    pub tono: Tono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figura {
    Resaltado,
    CodigoEnLinea,
    /// El marco de un bloque de código.
    Codigo,
    BarraDeCita,
    Division,
    BordeDeFila,
    BordeDeCabecera,
    Vineta,
    Subrayado,
    SubrayadoEncima,
    Tachado,
    Seleccion,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangulo {
    pub figura: Figura,
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marca {
    pub x: f32,
    pub y: f32,
    pub hecha: bool,
    /// El puntero está encima.
    pub encima: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cursor {
    pub x: f32,
    pub y: f32,
    pub alto: f32,
    pub tamano: f32,
}

/// Todo lo que se ve de la nota, de atrás hacia adelante.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pintura {
    pub fondos: Vec<Rectangulo>,
    pub letras: Vec<Letras>,
    /// Una línea por fila, para poder dibujarla de izquierda a derecha.
    pub tachados: Vec<Rectangulo>,
    pub marcas: Vec<Marca>,
}

/// Qué hay bajo el puntero.
#[derive(Debug, Clone, PartialEq)]
pub enum Bajo {
    Texto,
    /// Una casilla y su línea.
    Marca(usize),
    /// Un enlace y su dirección.
    Enlace(String),
    /// La línea del lenguaje de un código: un clic copia el bloque.
    Copiar(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Izquierda,
    Derecha,
    PalabraIzquierda,
    PalabraDerecha,
    Arriba,
    Abajo,
    PaginaArriba,
    PaginaAbajo,
    Inicio,
    Fin,
    Principio,
    Final,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arrastre {
    Letra,
    Palabra,
    Linea,
}

struct Pulsacion {
    cuando: Duration,
    x: f32,
    y: f32,
    veces: u32,
}

/// Con qué se dibujó una línea: si algo cambia, se dibuja otra vez.
#[derive(Clone, PartialEq, Default)]
struct Hecha {
    tipo: Linea,
    /// Muestra sus signos.
    activa: bool,
    /// Está vacía y mide lo mismo que con texto.
    entera: bool,
}

pub struct Vista {
    doc: Documento,
    medidor: Rc<RefCell<Medidor>>,
    medidas: Medidas,
    /// Lo que le falta al borde de la hoja para caer en un pixel entero. El
    /// navegador lo suma antes de redondear.
    resto: (f32, f32),
    /// Las casillas se ven aparte, como subtareas.
    sin_casillas: bool,
    enfocada: bool,
    tipos: Vec<Hecha>,
    dibujos: Vec<Option<Dibujo>>,
    /// Dónde empieza cada línea. Una más que las líneas: el alto total.
    arriba: Vec<f32>,
    ocultas: Vec<bool>,
    /// La línea del cursor, si se escribió en ella o se eligió con un clic.
    a_escribir: Option<usize>,
    /// El cursor está al final de una fila que sigue abajo.
    fin_de_fila: bool,
    /// La x que se intenta conservar al subir y bajar.
    x_meta: Option<f32>,
    pulsacion: Option<Pulsacion>,
    /// Lo que hay bajo el puntero, con su línea.
    puntero: Option<(Bajo, usize)>,
    /// Qué se va seleccionando con el botón pulsado, y desde dónde.
    arrastre: Option<(Arrastre, Punto, Punto)>,
}

impl Vista {
    pub fn new(medidor: Rc<RefCell<Medidor>>) -> Self {
        let mut vista = Self {
            doc: Documento::default(),
            medidor,
            medidas: Medidas {
                ancho: 0.0,
                tamano: 15.0,
                escala: Escala(1.0),
            },
            resto: (0.0, 0.0),
            sin_casillas: false,
            enfocada: false,
            tipos: Vec::new(),
            dibujos: Vec::new(),
            arriba: vec![0.0],
            ocultas: Vec::new(),
            a_escribir: None,
            fin_de_fila: false,
            x_meta: None,
            pulsacion: None,
            puntero: None,
            arrastre: None,
        };
        vista.abrir("");
        vista
    }

    /// Muestra otra nota, con el cursor al principio.
    pub fn abrir(&mut self, texto: &str) {
        self.doc = Documento::new(texto);
        self.tipos.clear();
        self.dibujos = Vec::new();
        self.a_escribir = None;
        self.arrastre = None;
        self.puntero = None;
        self.movido();
    }

    pub fn doc(&self) -> &Documento {
        &self.doc
    }

    /// Cambia el texto. Después hay que llamar a [`Self::acomodar`].
    pub fn editar(&mut self, accion: impl FnOnce(&mut Documento)) {
        accion(&mut self.doc);
        self.movido();
    }

    fn movido(&mut self) {
        self.fin_de_fila = false;
        self.x_meta = None;
    }

    pub fn sacar_cambiado(&mut self) -> bool {
        self.doc.sacar_cambiado()
    }

    pub fn poner_medidas(&mut self, ancho: f32, tamano: f32, escala: f32, resto: (f32, f32)) {
        let medidas = Medidas {
            ancho,
            tamano,
            escala: Escala(escala),
        };
        if medidas != self.medidas {
            self.medidas = medidas;
            self.dibujos.iter_mut().for_each(|d| *d = None);
        }
        self.resto = resto;
    }

    pub fn poner_sin_casillas(&mut self, sin_casillas: bool) {
        self.sin_casillas = sin_casillas;
    }

    pub fn enfocada(&self) -> bool {
        self.enfocada
    }

    pub fn enfocar(&mut self, enfocada: bool) {
        self.enfocada = enfocada;
        if !enfocada {
            self.arrastre = None;
        }
    }

    /// Las líneas elegidas muestran sus signos. Una tabla o un código con el
    /// cursor los muestra enteros.
    fn activas(&self) -> Vec<bool> {
        let mut activas = vec![false; self.doc.total()];
        if self.enfocada {
            let (a, b) = self.doc.seleccion().extremos();
            activas[a.linea..=b.linea].fill(true);
            let bloque = self.doc.tipo(a.linea).bloque;
            if bloque > 0 {
                for (i, linea) in self.doc.tipos().iter().enumerate() {
                    activas[i] |= linea.bloque == bloque;
                }
            }
        }
        activas
    }

    /// Una línea vacía es más baja que una con texto. La del cursor no, para que
    /// él quede donde irá la letra y no salte al escribirla. Pasar con las flechas
    /// por una entre otras líneas no la agranda: movería todo lo de abajo a cada paso.
    fn entera(&self, i: usize, activa: bool) -> bool {
        if !self.doc.linea(i).is_empty() {
            return false;
        }
        let ultima = || self.ocultas[i + 1..].iter().all(|oculta| *oculta);
        let sola = self.doc.seleccion().vacia();
        self.doc.total() == 1 || activa && sola && (self.a_escribir == Some(i) || ultima())
    }

    /// Vuelve a medir lo que cambió y coloca todas las líneas.
    pub fn acomodar(&mut self) {
        let total = self.doc.total();
        let cursor = self.doc.seleccion().cursor.linea;
        self.a_escribir = self.a_escribir.filter(|linea| *linea == cursor);
        for tocada in self.doc.sacar_tocadas() {
            if (tocada.inicio..tocada.inicio + tocada.puestas).contains(&cursor) {
                self.a_escribir = Some(cursor);
            }
            let donde = tocada.inicio..tocada.inicio + tocada.quitadas;
            if donde.end > self.dibujos.len() {
                continue;
            }
            self.dibujos
                .splice(donde.clone(), (0..tocada.puestas).map(|_| None));
            let vacias = (0..tocada.puestas).map(|_| Default::default());
            self.tipos.splice(donde, vacias);
        }
        self.dibujos.resize_with(total, || None);
        self.tipos.resize_with(total, Default::default);
        self.ocultas = if self.sin_casillas {
            self.doc.ocultas()
        } else {
            vec![false; total]
        };
        self.arriba.clear();
        if self.medidas.ancho <= 0.0 {
            self.arriba.resize(total + 1, 0.0);
            return;
        }
        let activas = self.activas();
        let mut medidor = self.medidor.borrow_mut();
        let mut y = 0.0f32;
        let mut margen = 0.0f32;
        for (i, activa) in activas.into_iter().enumerate() {
            // El número de bloque cambia al agregar otro antes y no se ve.
            let tipo = Linea {
                bloque: 0,
                ..self.doc.tipo(i).clone()
            };
            let actual = Hecha {
                tipo,
                activa,
                entera: self.entera(i, activa),
            };
            let entera = actual.entera;
            if self.tipos[i] != actual {
                self.tipos[i] = actual;
                self.dibujos[i] = None;
            }
            self.ocultas[i] = (self.ocultas[i] && !activa)
                || (!activa && matches!(self.doc.tipo(i).tipo, Tipo::Tabla { separa: true, .. }));
            let dibujo = self.dibujos[i].get_or_insert_with(|| {
                Dibujo::new(
                    self.doc.linea(i),
                    self.doc.tipo(i),
                    (activa, entera),
                    self.medidas,
                    &mut medidor,
                )
            });
            if self.ocultas[i] {
                self.arriba.push(y);
                continue;
            }
            // Los márgenes vecinos se juntan: vale el mayor.
            let titulo = matches!(self.doc.tipo(i).tipo, Tipo::Titulo(_));
            if i > 0 || !titulo {
                y += margen.max(dibujo.margen_arriba);
            }
            self.arriba.push(y);
            y += dibujo.alto;
            margen = dibujo.margen_abajo;
        }
        self.arriba.push(y + margen);
    }

    pub fn alto(&self) -> f32 {
        let alto = self.arriba.last().copied().unwrap_or(0.0);
        if self.sin_casillas {
            alto.max(RENGLON * self.medidas.tamano)
        } else {
            alto
        }
    }

    /// No hay nada que leer: se muestra la pista.
    pub fn vacia(&self) -> bool {
        if self.sin_casillas {
            (0..self.doc.total()).all(|i| self.ocultas[i] || self.doc.linea(i).trim().is_empty())
        } else {
            self.doc.total() == 1 && self.doc.linea(0).is_empty()
        }
    }

    /// Dónde empieza una línea y cuánto mide.
    pub fn lugar(&self, linea: usize) -> (f32, f32) {
        let linea = linea.min(self.doc.total() - 1);
        let alto = match &self.dibujos[linea] {
            Some(dibujo) if !self.ocultas[linea] => dibujo.alto,
            _ => 0.0,
        };
        (self.arriba[linea], alto)
    }

    fn linea_en(&self, y: f32) -> usize {
        let total = self.doc.total();
        let mut linea = self.arriba[..total]
            .partition_point(|arriba| *arriba <= y)
            .saturating_sub(1);
        while self.ocultas[linea] && linea > 0 {
            linea -= 1;
        }
        while self.ocultas[linea] && linea + 1 < total {
            linea += 1;
        }
        linea
    }

    fn punto_en(&self, x: f32, y: f32) -> (Punto, bool) {
        let linea = self.linea_en(y);
        self.punto_en_linea(linea, x, y - self.arriba[linea])
    }

    fn punto_en_linea(&self, linea: usize, x: f32, y: f32) -> (Punto, bool) {
        let bloque = self.dibujos[linea].as_ref().and_then(|d| d.bloque_en(x, y));
        let Some(bloque) = bloque else {
            return (Punto::new(linea, 0), false);
        };
        let (byte, fin) = bloque.byte_en(bloque.fila_en(y), x);
        (Punto::new(linea, byte), fin)
    }

    // --- cursor

    pub fn mover(&mut self, paso: Paso, extiende: bool, pagina: f32) {
        let seleccion = self.doc.seleccion();
        let (a, b) = seleccion.extremos();
        let desde = seleccion.cursor;
        let suelta = !extiende && !seleccion.vacia();
        let mut fin_de_fila = false;
        let mut x_meta = None;
        let destino = match paso {
            Paso::Izquierda if suelta => a,
            Paso::Derecha if suelta => b,
            Paso::Izquierda | Paso::PalabraIzquierda => {
                let tramo = if paso == Paso::Izquierda {
                    Tramo::Letra
                } else {
                    Tramo::Palabra
                };
                let destino = self.doc.a_la_izquierda(desde, tramo, extiende);
                self.saltar_ocultas(desde, destino, false)
            }
            Paso::Derecha | Paso::PalabraDerecha => {
                let tramo = if paso == Paso::Derecha {
                    Tramo::Letra
                } else {
                    Tramo::Palabra
                };
                let destino = self.doc.a_la_derecha(desde, tramo);
                self.saltar_ocultas(desde, destino, true)
            }
            Paso::Arriba | Paso::Abajo | Paso::PaginaArriba | Paso::PaginaAbajo => {
                let cursor = self.cursor();
                let x = self.x_meta.unwrap_or(cursor.x);
                x_meta = Some(x);
                let (punto, fin) = match paso {
                    Paso::Arriba => self.fila_vecina(desde, x, false),
                    Paso::Abajo => self.fila_vecina(desde, x, true),
                    Paso::PaginaArriba => self.punto_en(x, (cursor.y - pagina).max(0.0)),
                    _ => self.punto_en(x, (cursor.y + pagina).min(self.alto() - 1.0)),
                };
                fin_de_fila = fin;
                punto
            }
            Paso::Inicio | Paso::Fin => {
                let hacia = if paso == Paso::Inicio { -1.0e6 } else { 1.0e6 };
                let (punto, fin) = self.en_su_fila(desde, hacia);
                fin_de_fila = fin;
                punto
            }
            Paso::Principio => Punto::default(),
            Paso::Final => self.doc.final_del_texto(),
        };
        self.doc.seleccionar(Seleccion {
            ancla: if extiende { seleccion.ancla } else { destino },
            cursor: destino,
        });
        self.fin_de_fila = fin_de_fila;
        self.x_meta = x_meta;
    }

    fn saltar_ocultas(&self, desde: Punto, destino: Punto, adelante: bool) -> Punto {
        if destino.linea == desde.linea || !self.ocultas[destino.linea] {
            return destino;
        }
        let mut lineas: Box<dyn Iterator<Item = usize>> = if adelante {
            Box::new(destino.linea..self.doc.total())
        } else {
            Box::new((0..=destino.linea).rev())
        };
        match lineas.find(|i| !self.ocultas[*i]) {
            Some(i) if adelante => Punto::new(i, self.doc.tipo(i).inicio),
            Some(i) => Punto::new(i, self.doc.linea(i).len()),
            None => desde,
        }
    }

    fn en_su_fila(&self, desde: Punto, x: f32) -> (Punto, bool) {
        let bloque = self.dibujos[desde.linea]
            .as_ref()
            .and_then(|d| d.bloque_de(desde.byte));
        let Some(bloque) = bloque else {
            return (desde, false);
        };
        let (fila, ..) = bloque.cursor(desde.byte, self.fin_de_fila);
        let (byte, fin) = bloque.byte_en(fila, x);
        (Punto::new(desde.linea, byte), fin)
    }

    /// La posición más cercana a `x` en la fila de arriba o de abajo.
    fn fila_vecina(&self, desde: Punto, x: f32, abajo: bool) -> (Punto, bool) {
        let dibujo = self.dibujos[desde.linea].as_ref();
        if let Some(bloque) = dibujo.and_then(|d| d.bloque_de(desde.byte)) {
            let (fila, ..) = bloque.cursor(desde.byte, self.fin_de_fila);
            let vecina = if abajo {
                fila + 1
            } else {
                fila.wrapping_sub(1)
            };
            if vecina < bloque.filas.len() {
                let (byte, fin) = bloque.byte_en(vecina, x);
                return (Punto::new(desde.linea, byte), fin);
            }
        }
        let visible = |i: &usize| !self.ocultas[*i];
        let otra = if abajo {
            (desde.linea + 1..self.doc.total()).find(visible)
        } else {
            (0..desde.linea).rev().find(visible)
        };
        match otra {
            Some(linea) => {
                let y = if abajo { 0.0 } else { self.lugar(linea).1 };
                self.punto_en_linea(linea, x, y)
            }
            None if abajo => (Punto::new(desde.linea, usize::MAX), false),
            None => (Punto::new(desde.linea, 0), false),
        }
    }

    pub fn cursor(&self) -> Cursor {
        let Punto { linea, byte } = self.doc.seleccion().cursor;
        let Some(dibujo) = &self.dibujos[linea] else {
            return Cursor::default();
        };
        let Some(bloque) = dibujo.bloque_de(byte) else {
            return Cursor::default();
        };
        let (fila, x, estilo) = bloque.cursor(byte, self.fin_de_fila);
        let base = self.en_y(self.arriba[linea] + bloque.filas[fila].base);
        Cursor {
            x,
            y: base - estilo.sube,
            alto: estilo.sube + estilo.baja,
            tamano: estilo.fuente.tamano,
        }
    }

    fn borde(&self, grueso: f32) -> f32 {
        self.medidas.escala.borde(grueso)
    }

    fn en_x(&self, x: f32) -> f32 {
        self.medidas.escala.redondo(x + self.resto.0) - self.resto.0
    }

    fn en_y(&self, y: f32) -> f32 {
        self.medidas.escala.redondo(y + self.resto.1) - self.resto.1
    }

    /// Un fondo con sus cuatro lados en pixeles enteros.
    fn caja(&self, figura: Figura, x: f32, y: f32, ancho: f32, alto: f32) -> Rectangulo {
        let (x0, y0) = (self.en_x(x), self.en_y(y));
        Rectangulo {
            figura,
            x: x0,
            y: y0,
            ancho: self.en_x(x + ancho) - x0,
            alto: self.en_y(y + alto) - y0,
        }
    }

    // --- ratón

    pub fn bajo(&self, x: f32, y: f32) -> Bajo {
        let linea = self.linea_en(y);
        let y = y - self.arriba[linea];
        let Some(dibujo) = &self.dibujos[linea] else {
            return Bajo::Texto;
        };
        let tipo = self.doc.tipo(linea);
        if matches!(tipo.tipo, Tipo::Casilla { .. }) {
            let marca = self.marca(linea);
            if marca.is_some_and(|m| {
                let m_y = m.y - self.arriba[linea];
                (m.x..m.x + 16.0).contains(&x) && (m_y..m_y + 16.0).contains(&y)
            }) {
                return Bajo::Marca(linea);
            }
        }
        let activa = self.tipos[linea].activa;
        if matches!(tipo.tipo, Tipo::Codigo { abre: true, .. })
            && !activa
            && (0.0..dibujo.alto).contains(&y)
        {
            return Bajo::Copiar(linea);
        }
        for bloque in &dibujo.bloques {
            for pieza in bloque.piezas.iter().filter(|p| p.clase == Clase::Enlace) {
                let dentro = bloque.franjas(&pieza.rango).iter().any(|(fila, x0, x1)| {
                    (*x0..*x1).contains(&x) && (fila.y..fila.y + fila.alto).contains(&y)
                });
                if dentro {
                    let destino = &self.doc.linea(linea)[pieza.destino.clone()];
                    return Bajo::Enlace(destino.to_owned());
                }
            }
        }
        Bajo::Texto
    }

    /// Guarda qué hay bajo el puntero. Dice si cambió.
    pub fn poner_puntero(&mut self, donde: Option<(f32, f32)>) -> bool {
        let nuevo = donde.map(|(x, y)| (self.bajo(x, y), self.linea_en(y)));
        let cambia = nuevo != self.puntero;
        self.puntero = nuevo;
        cambia
    }

    /// Lo que hay bajo el puntero se puede pulsar.
    pub fn mano(&self) -> bool {
        match &self.puntero {
            Some((Bajo::Marca(_) | Bajo::Copiar(_), _)) => true,
            Some((Bajo::Enlace(_), linea)) => !self.tipos.get(*linea).is_some_and(|t| t.activa),
            _ => false,
        }
    }

    /// El texto de un bloque de código, sin sus tres acentos.
    pub fn codigo_desde(&self, linea: usize) -> String {
        let dentro: Vec<&str> = (linea + 1..self.doc.total())
            .take_while(|i| !matches!(self.doc.tipo(*i).tipo, Tipo::Codigo { cierra: true, .. }))
            .map(|i| self.doc.linea(i))
            .collect();
        dentro.join("\n")
    }

    /// Clic en el texto: uno pone el cursor, dos eligen la palabra y tres la
    /// línea. Con mayúsculas extiende la selección.
    pub fn pulsar(&mut self, x: f32, y: f32, extiende: bool, ahora: Duration) {
        let veces = match &self.pulsacion {
            Some(p)
                if ahora.saturating_sub(p.cuando) < DOBLE_CLIC
                    && (p.x - x).abs() < 4.0
                    && (p.y - y).abs() < 4.0 =>
            {
                p.veces % 3 + 1
            }
            _ => 1,
        };
        self.pulsacion = Some(Pulsacion {
            cuando: ahora,
            x,
            y,
            veces,
        });
        let (punto, fin) = self.punto_en(x, y);
        self.x_meta = None;
        self.fin_de_fila = fin && veces == 1;
        let clase = match veces {
            1 => Arrastre::Letra,
            2 => Arrastre::Palabra,
            _ => Arrastre::Linea,
        };
        if extiende {
            let ancla = self.doc.seleccion().ancla;
            self.arrastre = Some((clase, ancla, ancla));
            self.doc.seleccionar(Seleccion {
                ancla,
                cursor: punto,
            });
            return;
        }
        self.a_escribir = Some(punto.linea);
        let rango = self.unidad(clase, punto);
        let (a, b) = (
            Punto::new(punto.linea, rango.start),
            Punto::new(punto.linea, rango.end),
        );
        self.arrastre = Some((clase, a, b));
        self.doc.seleccionar(Seleccion {
            ancla: a,
            cursor: b,
        });
    }

    fn unidad(&self, clase: Arrastre, punto: Punto) -> Range<usize> {
        match clase {
            Arrastre::Letra => punto.byte..punto.byte,
            Arrastre::Palabra => self.doc.palabra_en(punto),
            Arrastre::Linea => self.doc.tipo(punto.linea).inicio..self.doc.linea(punto.linea).len(),
        }
    }

    /// El puntero se movió con el botón pulsado. Dice si cambió algo.
    pub fn arrastrar(&mut self, x: f32, y: f32) -> bool {
        let Some((clase, a, b)) = self.arrastre else {
            return false;
        };
        // Al hacer clic aparecen los signos y el texto se corre: un temblor de
        // la mano no debe seleccionar.
        if let Some(p) = &self.pulsacion
            && (p.x - x).abs() < 3.0
            && (p.y - y).abs() < 3.0
        {
            return false;
        }
        let (punto, fin) = self.punto_en(x, y);
        let rango = self.unidad(clase, punto);
        let nueva = if punto < a {
            Seleccion {
                ancla: b,
                cursor: Punto::new(punto.linea, rango.start),
            }
        } else {
            Seleccion {
                ancla: a,
                cursor: b.max(Punto::new(punto.linea, rango.end)),
            }
        };
        self.fin_de_fila = fin;
        let antes = self.doc.seleccion();
        self.doc.seleccionar(nueva);
        antes != self.doc.seleccion()
    }

    pub fn soltar(&mut self) {
        self.arrastre = None;
    }

    pub fn arrastrando(&self) -> bool {
        self.arrastre.is_some()
    }

    // --- pintura

    fn marca(&self, linea: usize) -> Option<Marca> {
        let tipo = self.doc.tipo(linea);
        let Tipo::Casilla { hecha } = tipo.tipo else {
            return None;
        };
        let base = self.base(linea)?;
        Some(Marca {
            x: self.en_x(NIVEL * tipo.nivel as f32),
            y: self.en_y(base + 2.0 - 16.0),
            hecha,
            encima: matches!(self.puntero, Some((Bajo::Marca(i), _)) if i == linea),
        })
    }

    /// La línea base de la primera fila, sin redondear.
    fn base(&self, linea: usize) -> Option<f32> {
        let bloque = self.dibujos[linea].as_ref()?.bloques.first()?;
        Some(self.arriba[linea] + bloque.filas[0].base)
    }

    /// Las líneas que se ven entre dos alturas, y `de_mas` a cada lado.
    pub fn lineas_entre(&self, desde: f32, hasta: f32, de_mas: f32) -> Range<usize> {
        let total = self.doc.total();
        let inicio = self.arriba[..total]
            .partition_point(|y| *y <= desde - de_mas)
            .saturating_sub(1);
        let fin = self.arriba[..total].partition_point(|y| *y < hasta + de_mas);
        inicio..fin.max(inicio)
    }

    pub fn pintar(&self, lineas: Range<usize>) -> Pintura {
        let mut pintura = Pintura::default();
        if self.medidas.ancho <= 0.0 {
            return pintura;
        }
        self.marcos_de_codigo(&lineas, &mut pintura);
        for i in lineas.clone().filter(|i| !self.ocultas[*i]) {
            self.pintar_linea(i, &mut pintura);
        }
        self.pintar_seleccion(lineas, &mut pintura);
        pintura
    }

    fn marcos_de_codigo(&self, lineas: &Range<usize>, pintura: &mut Pintura) {
        let mut visto = 0;
        for i in lineas.clone() {
            let tipo = self.doc.tipo(i);
            if !tipo.es_codigo() || tipo.bloque == visto {
                continue;
            }
            visto = tipo.bloque;
            let del_bloque = |i: &usize| self.doc.tipo(*i).bloque == visto;
            let primera = (0..=i).rev().take_while(del_bloque).last().unwrap_or(i);
            let ultima = (i..self.doc.total())
                .take_while(del_bloque)
                .last()
                .unwrap_or(i);
            let (fin, alto) = self.lugar(ultima);
            let y = self.arriba[primera];
            pintura.fondos.push(self.caja(
                Figura::Codigo,
                0.0,
                y,
                self.medidas.ancho,
                fin + alto - y,
            ));
        }
    }

    fn pintar_linea(&self, i: usize, pintura: &mut Pintura) {
        let Some(dibujo) = &self.dibujos[i] else {
            return;
        };
        let Hecha {
            tipo: linea,
            activa,
            ..
        } = &self.tipos[i];
        let y = self.arriba[i];
        match linea.tipo {
            Tipo::Cita => {
                pintura.fondos.push(self.caja(
                    Figura::BarraDeCita,
                    0.0,
                    y,
                    self.borde(2.0),
                    dibujo.alto,
                ));
            }
            Tipo::Division if !activa => {
                let medio = y + dibujo.alto / 2.0;
                pintura.fondos.push(self.caja(
                    Figura::Division,
                    0.0,
                    medio,
                    self.medidas.ancho,
                    1.0,
                ));
                return;
            }
            Tipo::Tabla { cabecera, .. } if !activa => {
                let figura = if cabecera {
                    Figura::BordeDeCabecera
                } else {
                    Figura::BordeDeFila
                };
                let borde = self.borde(1.0);
                let abajo = y + dibujo.alto - borde;
                pintura
                    .fondos
                    .push(self.caja(figura, 0.0, abajo, self.medidas.ancho, borde));
            }
            Tipo::Codigo { abre: true, .. } if !activa => {
                let lenguaje = match &*linea.lenguaje {
                    "" => "código",
                    lenguaje => lenguaje,
                };
                let (letrero, tono) = match self.puntero {
                    Some((Bajo::Copiar(linea), _)) if linea == i => ("Copiar", Tono::Encima),
                    _ => (lenguaje, Tono::Lenguaje),
                };
                let borde = self.borde(1.0);
                let (x, y) = (borde + 16.0, y + borde + 7.0);
                self.suelto(pintura, letrero, x, y, 11.0, 1.65, tono);
            }
            Tipo::Casilla { .. } => pintura.marcas.extend(self.marca(i)),
            Tipo::Vineta | Tipo::Numero => self.pintar_signo(i, pintura),
            _ => {}
        }
        // Una línea de tres acentos sin cursor no muestra su texto.
        for bloque in &dibujo.bloques {
            self.pintar_bloque(i, bloque, pintura);
        }
    }

    fn pintar_signo(&self, i: usize, pintura: &mut Pintura) {
        let Hecha {
            tipo: linea,
            activa,
            ..
        } = &self.tipos[i];
        let Some(base) = self.base(i) else {
            return;
        };
        let x = NIVEL * linea.nivel as f32;
        let texto = self.doc.linea(i);
        let signo = texto[..linea.inicio].trim();
        match linea.tipo {
            Tipo::Numero => self.suelto(pintura, signo, x, base - 11.0, 13.0, 1.0, Tono::Lista),
            _ if *activa => {
                self.suelto(pintura, signo, x + 3.0, base - 14.0, 15.0, 1.0, Tono::Lista);
            }
            _ => pintura
                .fondos
                .push(self.caja(Figura::Vineta, x + 6.0, base - 9.0, 5.0, 5.0)),
        }
    }

    /// Un texto corto que no es de la nota, con la letra de código. `y` es el
    /// borde de arriba de su renglón.
    #[expect(clippy::too_many_arguments)]
    fn suelto(
        &self,
        pintura: &mut Pintura,
        texto: &str,
        x: f32,
        y: f32,
        tamano: f32,
        renglon: f32,
        tono: Tono,
    ) {
        let fuente = Fuente {
            codigo: true,
            tamano,
            peso: 400,
            cursiva: false,
            espaciado: 0.0,
        };
        let escala = self.medidas.escala;
        let mut medidor = self.medidor.borrow_mut();
        let m = medidor.metricas(&fuente, escala);
        let ancho = medidor
            .medir(texto, &[(0..texto.len(), fuente)])
            .iter()
            .map(|g| g.ancho)
            .sum();
        let aire = escala.hacia_abajo((renglon * tamano - m.sube - m.baja) / 2.0);
        pintura.letras.push(Letras {
            x,
            y: self.en_y(y + aire + m.sube) - m.base_en_slint,
            ancho,
            alto: m.alto_en_slint,
            texto: texto.to_owned(),
            fuente,
            tono,
        });
    }

    fn pintar_bloque(&self, linea: usize, bloque: &Bloque, pintura: &mut Pintura) {
        let y = self.arriba[linea];
        // El código solo se apaga: con la línea no se podría leer.
        let tipo = &self.tipos[linea].tipo;
        let entera = tipo.tachada && !tipo.es_codigo();
        for pieza in &bloque.piezas {
            let borde = match pieza.clase {
                Clase::Resaltado => 3.0,
                Clase::Codigo => 5.0,
                Clase::Enlace => 0.0,
            };
            for (fila, x0, x1) in bloque.franjas(&pieza.rango) {
                let base = y + fila.base;
                let interior = pieza.rango.start..pieza.rango.start + 1;
                let atomo = bloque.atomos_de(&interior).start;
                let estilo = bloque
                    .atomos
                    .get(atomo.min(bloque.atomos.len().saturating_sub(1)))
                    .map_or(&bloque.estilos[0], |a| &bloque.estilos[a.estilo()]);
                let (figura, arriba, alto) = match pieza.clase {
                    Clase::Resaltado => (
                        Figura::Resaltado,
                        base - estilo.sube - 1.0,
                        estilo.sube + estilo.baja + 2.0,
                    ),
                    Clase::Codigo => (
                        Figura::CodigoEnLinea,
                        base - estilo.sube - 2.0,
                        estilo.sube + estilo.baja + 4.0,
                    ),
                    Clase::Enlace => {
                        let destino = &self.doc.linea(linea)[pieza.destino.clone()];
                        let figura = match &self.puntero {
                            Some((Bajo::Enlace(enlace), en))
                                if *en == linea && enlace == destino =>
                            {
                                Figura::SubrayadoEncima
                            }
                            _ => Figura::Subrayado,
                        };
                        (figura, base + 3.0, self.borde(1.0))
                    }
                };
                pintura.fondos.push(self.caja(
                    figura,
                    x0 - borde,
                    arriba,
                    x1 - x0 + 2.0 * borde,
                    alto,
                ));
            }
        }
        let mut medidor = self.medidor.borrow_mut();
        for fila in &bloque.filas {
            let base = self.en_y(y + fila.base);
            let tachar = |x, ancho, estilo: &EstiloMedido| Rectangulo {
                figura: Figura::Tachado,
                x,
                y: self.en_y(base - estilo.sube / 3.0),
                ancho,
                alto: self.borde(estilo.fuente.tamano / 10.0),
            };
            if entera && let Some((x, ancho)) = bloque.escrito(fila) {
                let estilo = &bloque.estilos[0];
                pintura.tachados.push(tachar(x, ancho, estilo));
            }
            for trozo in bloque.trozos(fila) {
                let estilo = trozo.estilo;
                if estilo.estilo.tachado && !entera {
                    let suyo = tachar(trozo.x, trozo.ancho, estilo);
                    pintura.tachados.push(suyo);
                }
                if trozo.texto.trim().is_empty() {
                    continue;
                }
                let m = medidor.metricas(&estilo.fuente, self.medidas.escala);
                pintura.letras.push(Letras {
                    x: trozo.x,
                    y: base - m.base_en_slint,
                    ancho: trozo.ancho,
                    alto: m.alto_en_slint,
                    texto: trozo.texto.to_owned(),
                    fuente: estilo.fuente,
                    tono: estilo.estilo.tono,
                });
            }
        }
    }

    fn pintar_seleccion(&self, lineas: Range<usize>, pintura: &mut Pintura) {
        let seleccion = self.doc.seleccion();
        if seleccion.vacia() || !self.enfocada {
            return;
        }
        let (a, b) = seleccion.extremos();
        let desde = a.linea.max(lineas.start);
        let hasta = (b.linea + 1).min(lineas.end);
        for i in (desde..hasta).filter(|i| !self.ocultas[*i]) {
            let Some(dibujo) = &self.dibujos[i] else {
                continue;
            };
            let inicio = if i == a.linea { a.byte } else { 0 };
            let fin = if i == b.linea { b.byte } else { usize::MAX };
            let mut agregar = |x: f32, y: f32, ancho: f32, alto: f32| {
                // En pixeles enteros, las franjas vecinas se tocan sin rayas.
                let y = self.arriba[i] + y;
                pintura
                    .fondos
                    .push(self.caja(Figura::Seleccion, x, y, ancho, alto));
            };
            for bloque in &dibujo.bloques {
                for (x, y, ancho, alto) in bloque.elegido(&(inicio..fin), i < b.linea) {
                    agregar(x, y, ancho, alto);
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "vista_pruebas.rs"]
mod pruebas;
