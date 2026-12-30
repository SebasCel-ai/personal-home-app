//! El texto de la nota, el cursor y las teclas que lo cambian. Sin interfaz.
//!
//! El texto se guarda por líneas y solo cambian las que la persona toca: al
//! volver a unirlas sale el mismo Markdown, con sus mismos fines de línea.

use std::{ops::Range, time::Duration};

use unicode_segmentation::UnicodeSegmentation;

use crate::{
    analisis::{self, Casilla, Linea, Tipo, analizar, valla},
    estilo::es_de_palabra,
};

/// Lo escrito con menos pausa que esta se deshace junto.
const PAUSA: Duration = Duration::from_millis(900);
const DESHACER_MAXIMO: usize = 200;

/// Una posición: línea y byte dentro de la línea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Punto {
    pub linea: usize,
    pub byte: usize,
}

impl Punto {
    pub fn new(linea: usize, byte: usize) -> Self {
        Self { linea, byte }
    }
}

/// `ancla` se queda quieta y `cursor` se mueve; pueden ir en cualquier orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seleccion {
    pub ancla: Punto,
    pub cursor: Punto,
}

impl Seleccion {
    pub fn en(punto: Punto) -> Self {
        Self {
            ancla: punto,
            cursor: punto,
        }
    }

    pub fn vacia(&self) -> bool {
        self.ancla == self.cursor
    }

    pub fn extremos(&self) -> (Punto, Punto) {
        (self.ancla.min(self.cursor), self.ancla.max(self.cursor))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Renglon {
    pub texto: String,
    /// La línea termina en `\r\n`.
    pub retorno: bool,
}

impl AsRef<str> for Renglon {
    fn as_ref(&self) -> &str {
        &self.texto
    }
}

/// Unas líneas que reemplazaron a otras desde `inicio`.
#[derive(Debug, Clone)]
struct Cambio {
    inicio: usize,
    antes: Vec<Renglon>,
    despues: Vec<Renglon>,
}

#[derive(Debug, Clone)]
struct Paso {
    cambios: Vec<Cambio>,
    seleccion: Seleccion,
}

/// Qué líneas cambiaron, para volver a dibujar solo esas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tocadas {
    pub inicio: usize,
    pub quitadas: usize,
    pub puestas: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tramo {
    Letra,
    Palabra,
}

#[derive(Debug)]
pub struct Documento {
    lineas: Vec<Renglon>,
    tipos: Vec<Linea>,
    seleccion: Seleccion,
    atras: Vec<Paso>,
    adelante: Vec<Paso>,
    /// Cuándo se escribió la última letra que puede juntarse con la próxima.
    escrito: Option<Duration>,
    tocadas: Vec<Tocadas>,
    cambiado: bool,
    /// La hora de la tecla, desde cualquier origen fijo.
    pub ahora: Duration,
}

impl Default for Documento {
    fn default() -> Self {
        Self::new("")
    }
}

impl Documento {
    pub fn new(texto: &str) -> Self {
        let lineas = renglones(texto);
        Self {
            tipos: analizar(&lineas),
            lineas,
            seleccion: Seleccion::default(),
            atras: Vec::new(),
            adelante: Vec::new(),
            escrito: None,
            tocadas: Vec::new(),
            cambiado: false,
            ahora: Duration::ZERO,
        }
    }

    pub fn texto(&self) -> String {
        let largo = self.lineas.iter().map(|l| l.texto.len() + 2).sum();
        let mut texto = String::with_capacity(largo);
        for (i, linea) in self.lineas.iter().enumerate() {
            if i > 0 {
                texto.push('\n');
            }
            texto.push_str(&linea.texto);
            if linea.retorno {
                texto.push('\r');
            }
        }
        texto
    }

    /// Cambia el texto desde fuera. El cursor sigue en su línea y se puede
    /// deshacer como cualquier otro cambio.
    pub fn reemplazar(&mut self, texto: &str) {
        let nuevas = renglones(texto);
        let menor = nuevas.len().min(self.lineas.len());
        let inicio = (0..menor)
            .take_while(|i| self.lineas[*i] == nuevas[*i])
            .count();
        let finales = (1..=menor - inicio)
            .take_while(|n| self.lineas[self.lineas.len() - n] == nuevas[nuevas.len() - n])
            .count();
        let fin = self.lineas.len() - finales;
        let fin_nuevo = nuevas.len() - finales;
        if inicio == fin && inicio == fin_nuevo {
            return;
        }
        let Seleccion { ancla, cursor } = self.seleccion;
        self.guardar_paso(false);
        self.poner_lineas(inicio..fin, nuevas[inicio..fin_nuevo].to_vec());
        let mover = |punto: Punto| {
            let linea = if punto.linea >= fin {
                punto.linea + fin_nuevo - fin
            } else {
                punto.linea
            };
            self.ajustar(Punto::new(linea, punto.byte))
        };
        self.seleccion = Seleccion {
            ancla: mover(ancla),
            cursor: mover(cursor),
        };
    }

    pub fn total(&self) -> usize {
        self.lineas.len()
    }

    pub fn linea(&self, i: usize) -> &str {
        &self.lineas[i].texto
    }

    pub fn tipo(&self, i: usize) -> &Linea {
        &self.tipos[i]
    }

    pub fn tipos(&self) -> &[Linea] {
        &self.tipos
    }

    pub fn casillas(&self) -> Vec<Casilla> {
        analisis::casillas_de(&self.lineas, &self.tipos)
    }

    pub(crate) fn ocultas(&self) -> Vec<bool> {
        analisis::ocultas(&self.lineas, &self.tipos)
    }

    pub fn seleccion(&self) -> Seleccion {
        self.seleccion
    }

    pub(crate) fn sacar_tocadas(&mut self) -> Vec<Tocadas> {
        std::mem::take(&mut self.tocadas)
    }

    /// Si el texto cambió desde la última vez que se preguntó.
    pub(crate) fn sacar_cambiado(&mut self) -> bool {
        std::mem::take(&mut self.cambiado)
    }

    /// Mueve el cursor. Sin selección, nunca queda antes del texto de una lista.
    pub fn seleccionar(&mut self, seleccion: Seleccion) {
        let mut nueva = Seleccion {
            ancla: self.ajustar(seleccion.ancla),
            cursor: self.ajustar(seleccion.cursor),
        };
        if nueva.vacia() {
            nueva = Seleccion::en(self.fuera_del_signo(nueva.cursor));
        }
        if nueva != self.seleccion {
            self.escrito = None;
            self.seleccion = nueva;
        }
    }

    pub fn seleccionar_todo(&mut self) {
        self.seleccionar(Seleccion {
            ancla: Punto::default(),
            cursor: self.final_del_texto(),
        });
    }

    pub fn final_del_texto(&self) -> Punto {
        let linea = self.lineas.len() - 1;
        Punto::new(linea, self.lineas[linea].texto.len())
    }

    fn ajustar(&self, punto: Punto) -> Punto {
        let linea = punto.linea.min(self.lineas.len() - 1);
        let texto = &self.lineas[linea].texto;
        Punto::new(linea, texto.floor_char_boundary(punto.byte))
    }

    fn fuera_del_signo(&self, punto: Punto) -> Punto {
        let inicio = self.tipos[punto.linea].inicio;
        Punto::new(punto.linea, punto.byte.max(inicio))
    }

    pub fn seleccionado(&self) -> String {
        let (a, b) = self.seleccion.extremos();
        self.trozo(a, b)
    }

    fn trozo(&self, a: Punto, b: Punto) -> String {
        if a.linea == b.linea {
            return self.linea(a.linea)[a.byte..b.byte].to_owned();
        }
        let mut texto = self.linea(a.linea)[a.byte..].to_owned();
        for i in a.linea + 1..b.linea {
            texto.push('\n');
            texto.push_str(self.linea(i));
        }
        texto.push('\n');
        texto.push_str(&self.linea(b.linea)[..b.byte]);
        texto
    }

    // --- cambios

    /// Pone `texto` en lugar de lo que hay entre `a` y `b`. El cursor queda en
    /// `cursor`, o al final de lo puesto. Con `junta` se deshace con lo anterior.
    fn cambiar(&mut self, a: Punto, b: Punto, texto: &str, cursor: Option<Punto>, junta: bool) {
        let (mut a, mut b) = (a, b);
        let inicio = self.tipos[a.linea].inicio;
        if a == b && a.byte < inicio && !texto.is_empty() {
            a.byte = inicio;
            b = a;
        }
        let primera = &self.linea(a.linea)[..a.byte];
        let ultima = &self.linea(b.linea)[b.byte..];
        let unido = [primera, texto, ultima].concat();
        // Las líneas nuevas terminan como la que se partió.
        let retorno_nuevo = self.lineas[a.linea].retorno
            || (self.lineas.len() > 1 && self.lineas[a.linea.saturating_sub(1)].retorno);
        let retorno_final = self.lineas[b.linea].retorno;
        let mut despues: Vec<Renglon> = unido
            .split('\n')
            .map(|linea| Renglon {
                texto: linea.to_owned(),
                retorno: retorno_nuevo,
            })
            .collect();
        if let Some(ultima) = despues.last_mut() {
            ultima.retorno = retorno_final;
        }
        let saltos = texto.matches('\n').count();
        let cursor = cursor.unwrap_or_else(|| match texto.rfind('\n') {
            Some(i) => Punto::new(a.linea + saltos, texto.len() - i - 1),
            None => Punto::new(a.linea, a.byte + texto.len()),
        });
        self.guardar_paso(junta);
        self.poner_lineas(a.linea..b.linea + 1, despues);
        self.seleccion = Seleccion::en(self.fuera_del_signo(self.ajustar(cursor)));
    }

    /// Prepara el paso de deshacer donde entrará el próximo cambio.
    fn guardar_paso(&mut self, junta: bool) {
        let seguido = junta
            && !self.atras.is_empty()
            && self
                .escrito
                .is_some_and(|antes| self.ahora.saturating_sub(antes) < PAUSA);
        if !seguido {
            self.atras.push(Paso {
                cambios: Vec::new(),
                seleccion: self.seleccion,
            });
            if self.atras.len() > DESHACER_MAXIMO {
                self.atras.remove(0);
            }
        }
        self.escrito = junta.then_some(self.ahora);
        self.adelante.clear();
    }

    fn poner_lineas(&mut self, donde: Range<usize>, despues: Vec<Renglon>) {
        let inicio = donde.start;
        let antes = self.cambiar_lineas(donde, despues.clone());
        let Some(paso) = self.atras.last_mut() else {
            return;
        };
        // Escribir seguido en una línea es un solo cambio.
        match paso.cambios.last_mut() {
            Some(ultimo)
                if ultimo.inicio == inicio && ultimo.despues.len() == 1 && antes.len() == 1 =>
            {
                ultimo.despues = despues;
            }
            _ => paso.cambios.push(Cambio {
                inicio,
                antes,
                despues,
            }),
        }
    }

    fn cambiar_lineas(&mut self, donde: Range<usize>, nuevas: Vec<Renglon>) -> Vec<Renglon> {
        self.tocadas.push(Tocadas {
            inicio: donde.start,
            quitadas: donde.len(),
            puestas: nuevas.len(),
        });
        self.cambiado = true;
        let antes = self.lineas.splice(donde, nuevas).collect();
        self.tipos = analizar(&self.lineas);
        antes
    }

    pub fn deshacer(&mut self) {
        let Some(mut paso) = self.atras.pop() else {
            return;
        };
        for cambio in paso.cambios.iter().rev() {
            let donde = cambio.inicio..cambio.inicio + cambio.despues.len();
            self.cambiar_lineas(donde, cambio.antes.clone());
        }
        self.terminar_viaje(&mut paso);
        self.adelante.push(paso);
    }

    pub fn rehacer(&mut self) {
        let Some(mut paso) = self.adelante.pop() else {
            return;
        };
        for cambio in &paso.cambios {
            let donde = cambio.inicio..cambio.inicio + cambio.antes.len();
            self.cambiar_lineas(donde, cambio.despues.clone());
        }
        self.terminar_viaje(&mut paso);
        self.atras.push(paso);
    }

    fn terminar_viaje(&mut self, paso: &mut Paso) {
        self.escrito = None;
        let antes = std::mem::replace(&mut paso.seleccion, self.seleccion);
        self.seleccion = Seleccion {
            ancla: self.ajustar(antes.ancla),
            cursor: self.ajustar(antes.cursor),
        };
    }

    /// Reescribe una línea entera y deja el cursor en `byte`.
    fn reescribir(&mut self, linea: usize, texto: &str, byte: usize) {
        let largo = self.linea(linea).len();
        self.cambiar(
            Punto::new(linea, 0),
            Punto::new(linea, largo),
            texto,
            Some(Punto::new(linea, byte.min(texto.len()))),
            false,
        );
    }

    // --- teclas

    /// Una letra del teclado, ya con su tilde.
    pub fn escribir(&mut self, texto: &str) {
        let (a, b) = self.seleccion.extremos();
        let solo = a == b;
        if !solo && matches!(texto, "*" | "_" | "=" | "~" | "`") {
            let signo = match texto {
                "=" => "==",
                "~" => "~~",
                otro => otro,
            };
            self.envolver(signo);
            return;
        }
        if solo && texto == " " && self.tipos[a.linea].tipo == Tipo::Parrafo {
            let antes = &self.linea(a.linea)[..a.byte];
            let signo = antes.trim_start();
            if matches!(signo, "[]" | "[ ]" | "[x]" | "[X]") {
                let marca = if signo.contains(['x', 'X']) { 'x' } else { ' ' };
                let sangria = &antes[..antes.len() - signo.len()];
                let nuevo = format!("{sangria}- [{marca}] ");
                self.cambiar(Punto::new(a.linea, 0), a, &nuevo, None, false);
                return;
            }
        }
        let junta = solo && texto != " " && texto.graphemes(true).count() == 1;
        self.cambiar(a, b, texto, None, junta);
    }

    pub fn pegar(&mut self, texto: &str) {
        if texto.is_empty() {
            return;
        }
        let (a, b) = self.seleccion.extremos();
        let texto = texto.replace("\r\n", "\n").replace('\r', "\n");
        self.cambiar(a, b, &texto, None, false);
    }

    pub fn borrar_seleccion(&mut self) {
        let (a, b) = self.seleccion.extremos();
        if a != b {
            self.cambiar(a, b, "", None, false);
        }
    }

    /// Retroceso: letra, palabra, o el signo de la lista si está justo después.
    pub fn borrar_atras(&mut self, tramo: Tramo) {
        if !self.seleccion.vacia() {
            return self.borrar_seleccion();
        }
        let a = self.seleccion.cursor;
        let texto = self.linea(a.linea);
        let inicio = self.tipos[a.linea].inicio;
        if inicio > 0 && a.byte <= inicio {
            let quita = primeros_espacios(texto);
            let (nuevo, byte) = if quita > 0 {
                (texto[quita..].to_owned(), inicio - quita)
            } else {
                (texto[inicio..].to_owned(), 0)
            };
            return self.reescribir(a.linea, &nuevo, byte);
        }
        if a.byte == 0 {
            if a.linea > 0 {
                let previa = Punto::new(a.linea - 1, self.linea(a.linea - 1).len());
                self.cambiar(previa, a, "", None, false);
            }
            return;
        }
        let desde = match tramo {
            Tramo::Letra => letra_atras(texto, a.byte),
            Tramo::Palabra => palabra_atras(texto, a.byte),
        };
        let junta = tramo == Tramo::Letra;
        self.cambiar(Punto::new(a.linea, desde), a, "", None, junta);
    }

    /// Suprimir.
    pub fn borrar_adelante(&mut self, tramo: Tramo) {
        if !self.seleccion.vacia() {
            return self.borrar_seleccion();
        }
        let a = self.seleccion.cursor;
        let texto = self.linea(a.linea);
        if a.byte >= texto.len() {
            if a.linea + 1 < self.lineas.len() {
                self.cambiar(a, Punto::new(a.linea + 1, 0), "", None, false);
            }
            return;
        }
        let hasta = match tramo {
            Tramo::Letra => letra_adelante(texto, a.byte),
            Tramo::Palabra => {
                let resto = &texto[a.byte..];
                let espacios = resto.len() - resto.trim_start().len();
                fin_de_clase(texto, a.byte + espacios)
            }
        };
        self.cambiar(a, Punto::new(a.linea, hasta), "", None, false);
    }

    /// Enter: sigue la lista, la cita o el código, y termina la lista vacía.
    pub fn partir(&mut self) {
        let (a, b) = self.seleccion.extremos();
        let solo = a == b;
        let texto = self.linea(a.linea).to_owned();
        let tipo = &self.tipos[a.linea];
        let inicio = tipo.inicio;
        if let Tipo::Codigo { cierra: false, .. } = tipo.tipo {
            let antes = &texto[..a.byte];
            let sangria = &antes[..antes.len() - antes.trim_start().len()];
            return self.cambiar(a, b, &format!("\n{sangria}"), None, false);
        }
        if solo && a.byte == texto.len() && tipo.tipo == Tipo::Parrafo && valla(&texto).is_some() {
            let dentro = Punto::new(a.linea + 1, 0);
            return self.cambiar(a, b, "\n\n```", Some(dentro), false);
        }
        if inicio > 0 && a.byte >= inicio {
            if solo && texto.len() == inicio {
                let quita = primeros_espacios(&texto);
                let nuevo = if quita > 0 { &texto[quita..] } else { "" };
                return self.reescribir(a.linea, nuevo, usize::MAX);
            }
            let signo = &texto[..inicio];
            let signo = match tipo.tipo {
                Tipo::Casilla { .. } => con_marca(signo, ' '),
                Tipo::Numero => siguiente_numero(signo),
                _ => signo.to_owned(),
            };
            return self.cambiar(a, b, &format!("\n{signo}"), None, false);
        }
        if tipo.tipo == Tipo::Cita {
            if solo && texto.len() == analisis::signo_de_cita(&texto) {
                return self.reescribir(a.linea, "", 0);
            }
            return self.cambiar(a, b, "\n> ", None, false);
        }
        self.cambiar(a, b, "\n", None, false);
    }

    /// Tab. Devuelve si hizo algo: fuera de listas y código la tecla es de la
    /// ventana, para pasar al siguiente control.
    pub fn sangrar(&mut self) -> bool {
        let (a, b) = self.seleccion.extremos();
        let tipo = &self.tipos[a.linea];
        if tipo.es_lista() {
            let nuevo = format!("  {}", self.linea(a.linea));
            self.reescribir(a.linea, &nuevo, a.byte + 2);
        } else if tipo.es_codigo() {
            self.cambiar(a, b, "  ", None, false);
        } else {
            return false;
        }
        true
    }

    /// Mayús+Tab.
    pub fn quitar_sangria(&mut self) -> bool {
        let (a, _) = self.seleccion.extremos();
        let tipo = &self.tipos[a.linea];
        if !tipo.es_lista() && !tipo.es_codigo() {
            return false;
        }
        let quita = primeros_espacios(self.linea(a.linea));
        if quita > 0 {
            let nuevo = self.linea(a.linea)[quita..].to_owned();
            self.reescribir(a.linea, &nuevo, a.byte.saturating_sub(quita));
        }
        true
    }

    /// Pone o quita un signo a los lados de lo seleccionado, en una sola línea.
    pub fn envolver(&mut self, signo: &str) {
        let (a, b) = self.seleccion.extremos();
        if a.linea != b.linea {
            return;
        }
        let texto = self.linea(a.linea);
        let dentro = texto[a.byte..b.byte].to_owned();
        let largo = signo.len();
        let ya = texto[..a.byte].ends_with(signo) && texto[b.byte..].starts_with(signo);
        let byte = if ya {
            let desde = Punto::new(a.linea, a.byte - largo);
            let hasta = Punto::new(a.linea, b.byte + largo);
            self.cambiar(desde, hasta, &dentro, None, false);
            a.byte - largo
        } else {
            let inicio = self.tipos[a.linea].inicio;
            let desde = if a == b { a.byte.max(inicio) } else { a.byte };
            self.cambiar(a, b, &[signo, &dentro, signo].concat(), None, false);
            desde + largo
        };
        self.seleccion = Seleccion {
            ancla: Punto::new(a.linea, byte),
            cursor: Punto::new(a.linea, byte + dentro.len()),
        };
    }

    /// Ctrl+L: vuelve casillas las líneas elegidas; si ya lo son, las marca.
    pub fn alternar_casillas(&mut self) {
        let (a, b) = self.seleccion.extremos();
        if self.tipos[a.linea].es_codigo() {
            return;
        }
        let varias = a.linea != b.linea;
        let en_blanco = |i: usize| varias && self.linea(i).trim().is_empty();
        let casilla = |i: usize| match self.tipos[i].tipo {
            Tipo::Casilla { hecha } => Some(hecha),
            _ => None,
        };
        let elegidas = a.linea..b.linea + 1;
        let todas = elegidas
            .clone()
            .all(|i| casilla(i).is_some() || en_blanco(i));
        let hay_pendientes = elegidas.clone().any(|i| casilla(i) == Some(false));
        let nuevas: Vec<String> = elegidas
            .map(|i| {
                let texto = self.linea(i);
                let tipo = &self.tipos[i];
                if en_blanco(i) || tipo.es_codigo() || (casilla(i).is_some() && !todas) {
                    return texto.to_owned();
                }
                if casilla(i).is_some() {
                    return con_marca(texto, if hay_pendientes { 'x' } else { ' ' });
                }
                let sangria = texto.len() - texto.trim_start().len();
                let resto = &texto[tipo.inicio.max(sangria)..];
                format!("{}- [ ] {resto}", &texto[..sangria])
            })
            .collect();
        let largo = self.linea(b.linea).len();
        let largo_nuevo = nuevas.last().map_or(0, String::len);
        let cursor = (b.byte + largo_nuevo).saturating_sub(largo);
        self.cambiar(
            Punto::new(a.linea, 0),
            Punto::new(b.linea, largo),
            &nuevas.join("\n"),
            Some(Punto::new(b.linea, cursor)),
            false,
        );
        if varias {
            self.seleccion = Seleccion {
                ancla: Punto::new(a.linea, 0),
                cursor: Punto::new(b.linea, largo_nuevo),
            };
        }
    }

    /// Marca o desmarca la casilla de una línea, sin mover el cursor.
    pub fn marcar(&mut self, linea: usize) {
        let Some(Tipo::Casilla { hecha }) = self.tipos.get(linea).map(|t| t.tipo) else {
            return;
        };
        let nuevo = Renglon {
            texto: con_marca(self.linea(linea), if hecha { ' ' } else { 'x' }),
            retorno: self.lineas[linea].retorno,
        };
        self.guardar_paso(false);
        self.poner_lineas(linea..linea + 1, vec![nuevo]);
    }

    // --- movimiento del cursor que no depende del dibujo

    pub fn a_la_izquierda(&self, desde: Punto, tramo: Tramo, extiende: bool) -> Punto {
        let inicio = self.tipos[desde.linea].inicio;
        if desde.byte > inicio {
            let texto = self.linea(desde.linea);
            let byte = match tramo {
                Tramo::Letra => letra_atras(texto, desde.byte),
                Tramo::Palabra => palabra_atras(texto, desde.byte),
            };
            return Punto::new(desde.linea, byte.max(inicio));
        }
        // Al seleccionar se puede incluir el signo de la lista.
        if extiende && desde.byte > 0 {
            return Punto::new(desde.linea, 0);
        }
        if desde.linea == 0 {
            return desde;
        }
        Punto::new(desde.linea - 1, self.linea(desde.linea - 1).len())
    }

    pub fn a_la_derecha(&self, desde: Punto, tramo: Tramo) -> Punto {
        let texto = self.linea(desde.linea);
        let inicio = self.tipos[desde.linea].inicio;
        if desde.byte < inicio {
            return Punto::new(desde.linea, inicio);
        }
        if desde.byte < texto.len() {
            let byte = match tramo {
                Tramo::Letra => letra_adelante(texto, desde.byte),
                Tramo::Palabra => palabra_adelante(texto, desde.byte),
            };
            return Punto::new(desde.linea, byte);
        }
        if desde.linea + 1 == self.lineas.len() {
            return desde;
        }
        Punto::new(desde.linea + 1, self.tipos[desde.linea + 1].inicio)
    }

    /// La palabra, los espacios o los signos que hay en ese punto.
    pub fn palabra_en(&self, punto: Punto) -> Range<usize> {
        let texto = self.linea(punto.linea);
        let clase = texto[punto.byte..]
            .chars()
            .next()
            .or_else(|| texto[..punto.byte].chars().next_back())
            .map(Letra::de);
        let Some(clase) = clase else {
            return punto.byte..punto.byte;
        };
        let igual = |c: char| Letra::de(c) == clase;
        let desde = texto[..punto.byte].trim_end_matches(igual).len();
        let resto = &texto[punto.byte..];
        desde..texto.len() - resto.trim_start_matches(igual).len()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Letra {
    Espacio,
    Palabra,
    Signo,
}

impl Letra {
    fn de(c: char) -> Self {
        if c.is_whitespace() {
            Self::Espacio
        } else if es_de_palabra(c) {
            Self::Palabra
        } else {
            Self::Signo
        }
    }
}

fn renglones(texto: &str) -> Vec<Renglon> {
    let mut lineas: Vec<Renglon> = texto
        .split('\n')
        .map(|linea| match linea.strip_suffix('\r') {
            Some(texto) => Renglon {
                texto: texto.to_owned(),
                retorno: true,
            },
            None => Renglon {
                texto: linea.to_owned(),
                retorno: false,
            },
        })
        .collect();
    // La última no tiene salto detrás: un `\r` suelto ahí es parte del texto.
    if let Some(ultima) = lineas.last_mut().filter(|l| l.retorno) {
        ultima.texto.push('\r');
        ultima.retorno = false;
    }
    lineas
}

fn letra_atras(texto: &str, byte: usize) -> usize {
    let largo = texto[..byte]
        .graphemes(true)
        .next_back()
        .map_or(0, str::len);
    byte - largo
}

fn letra_adelante(texto: &str, byte: usize) -> usize {
    byte + texto[byte..].graphemes(true).next().map_or(0, str::len)
}

fn palabra_atras(texto: &str, byte: usize) -> usize {
    let antes = texto[..byte].trim_end();
    let Some(clase) = antes.chars().next_back().map(Letra::de) else {
        return 0;
    };
    antes.trim_end_matches(|c| Letra::de(c) == clase).len()
}

/// El comienzo de la palabra siguiente, como en Windows.
fn palabra_adelante(texto: &str, byte: usize) -> usize {
    let fin = fin_de_clase(texto, byte);
    texto.len() - texto[fin..].trim_start().len()
}

fn fin_de_clase(texto: &str, byte: usize) -> usize {
    let resto = &texto[byte..];
    let Some(clase) = resto.chars().next().map(Letra::de) else {
        return byte;
    };
    texto.len() - resto.trim_start_matches(|c| Letra::de(c) == clase).len()
}

/// Los bytes de un nivel de sangría: hasta dos espacios o tabulaciones.
fn primeros_espacios(texto: &str) -> usize {
    texto
        .chars()
        .take(2)
        .take_while(|c| c.is_whitespace())
        .map(char::len_utf8)
        .sum()
}

/// Cambia la primera `[ ]` o `[x]` del texto.
fn con_marca(texto: &str, marca: char) -> String {
    let casilla = ["[ ]", "[x]", "[X]"]
        .iter()
        .filter_map(|c| texto.find(c))
        .min();
    match casilla {
        Some(i) => format!("{}[{marca}]{}", &texto[..i], &texto[i + 3..]),
        None => texto.to_owned(),
    }
}

/// `  9. ` pasa a `  10. `.
fn siguiente_numero(signo: &str) -> String {
    let desde = signo.len() - signo.trim_start().len();
    let largo = signo[desde..]
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    let numero: u64 = signo[desde..desde + largo].parse().unwrap_or(0);
    let siguiente = numero.saturating_add(1);
    format!("{}{siguiente}{}", &signo[..desde], &signo[desde + largo..])
}

#[cfg(test)]
#[path = "documento_pruebas.rs"]
mod pruebas;
