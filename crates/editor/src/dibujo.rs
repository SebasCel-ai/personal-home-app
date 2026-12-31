//! Convierte una línea del texto en letras con su lugar exacto.
//!
//! Las medidas salen de las clases `.l-*` del diseño (`Home.dc.html`). Una
//! línea activa muestra sus signos; las demás los ocultan.

use std::ops::Range;

use unicode_linebreak::linebreaks;

use crate::{
    analisis::{Linea, Tipo, signo_de_cita},
    escala::Escala,
    estilo::{Clase, Estilo, Formato, Pieza, Tono},
    medida::{Fuente, Medidor},
};

/// Interlineado del texto normal.
pub(crate) const RENGLON: f32 = 1.72;
const TAMANO_CODIGO: f32 = 13.0;
const RENGLON_CODIGO: f32 = 1.65;
const TAMANO_TABLA: f32 = 14.0;
/// Lo que ocupa el signo de una lista, y cada nivel de sangría.
pub(crate) const SIGNO: f32 = 24.0;
pub(crate) const NIVEL: f32 = 22.0;

/// Una letra ya colocada. `rango` es su lugar en la línea del texto.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Atomo {
    pub x: f32,
    pub ancho: f32,
    pub rango: Range<usize>,
    /// Su lugar en `Bloque::vista`.
    vista: Range<usize>,
    estilo: usize,
    espacio: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fila {
    pub atomos: Range<usize>,
    pub y: f32,
    pub alto: f32,
    /// Línea base, desde el mismo origen que `y`.
    pub base: f32,
    /// Sigue en la fila de abajo.
    pub partida: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EstiloMedido {
    pub estilo: Estilo,
    pub fuente: Fuente,
    pub sube: f32,
    pub baja: f32,
    /// El ancho de un espacio.
    pub espacio: f32,
}

/// Un párrafo o una celda.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Bloque {
    pub x: f32,
    /// La parte de la línea que le toca, aunque esté oculta.
    pub rango: Range<usize>,
    pub vista: String,
    pub estilos: Vec<EstiloMedido>,
    pub atomos: Vec<Atomo>,
    pub filas: Vec<Fila>,
    pub piezas: Vec<Pieza>,
}

/// Un trozo seguido de letras iguales en una fila.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Trozo<'a> {
    pub x: f32,
    pub ancho: f32,
    pub texto: &'a str,
    pub estilo: &'a EstiloMedido,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Dibujo {
    pub alto: f32,
    pub margen_arriba: f32,
    pub margen_abajo: f32,
    pub bloques: Vec<Bloque>,
}

/// Lo que decide la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Medidas {
    pub ancho: f32,
    pub tamano: f32,
    pub escala: Escala,
}

/// Cómo se escribe el texto de una clase de línea.
struct Forma {
    escala: Escala,
    x: f32,
    y: f32,
    ancho: f32,
    base: Estilo,
    tamano: f32,
    renglon: f32,
    /// Tamaño del código en línea, respecto al de la línea.
    codigo: f32,
    espaciado: f32,
    /// Todo va con la letra de código.
    de_codigo: bool,
    /// Varios espacios seguidos se ven como uno.
    junta_espacios: bool,
}

impl Forma {
    fn texto(medidas: Medidas) -> Self {
        let Medidas {
            ancho,
            tamano,
            escala,
        } = medidas;
        Self {
            escala,
            x: 0.0,
            y: 0.0,
            ancho,
            base: Estilo {
                peso: 400,
                ..Default::default()
            },
            tamano,
            renglon: RENGLON,
            codigo: 0.87,
            espaciado: 0.0,
            de_codigo: false,
            junta_espacios: false,
        }
    }

    fn fuente(&self, estilo: &Estilo) -> Fuente {
        Fuente {
            codigo: estilo.codigo || self.de_codigo,
            tamano: if estilo.codigo {
                self.tamano * self.codigo
            } else {
                self.tamano
            },
            peso: estilo.peso,
            cursiva: estilo.cursiva,
            espaciado: self.espaciado,
        }
    }
}

impl Dibujo {
    pub fn new(
        texto: &str,
        linea: &Linea,
        (activa, entera): (bool, bool),
        medidas: Medidas,
        medidor: &mut Medidor,
    ) -> Self {
        let Medidas { tamano, escala, .. } = medidas;
        let mut forma = Forma::texto(medidas);
        let mut formato = Formato::default();
        let largo = texto.len();
        let mut dibujo = Dibujo::default();
        let mut minimo = escala.ajustado(RENGLON * tamano);
        let mut relleno = 0.0;

        match linea.tipo {
            Tipo::Parrafo => {
                if texto.is_empty() && !entera {
                    forma.renglon = 1.05;
                    minimo = 0.0;
                }
                formato.dentro(texto, 0..largo, forma.base);
            }
            Tipo::Titulo(nivel) => {
                let (veces, renglon, arriba, abajo) = match nivel {
                    1 => (1.6, 1.3, 0.5, 0.1),
                    2 => (1.32, 1.35, 0.6, 0.1),
                    3 => (1.1, 1.4, 0.5, 0.0),
                    _ => (1.0, RENGLON, 0.4, 0.0),
                };
                forma.tamano = tamano * veces;
                forma.renglon = renglon;
                forma.codigo = 0.9;
                forma.espaciado = -0.015 * forma.tamano;
                forma.base.peso = 600;
                forma.base.tono = Tono::Titulo;
                minimo = escala.ajustado(RENGLON * forma.tamano);
                dibujo.margen_arriba = escala.ajustado(arriba * forma.tamano);
                dibujo.margen_abajo = escala.ajustado(abajo * forma.tamano);
                let signo = nivel as usize + 1;
                formato.signo(0..signo, forma.base);
                formato.dentro(texto, signo..largo, forma.base);
            }
            Tipo::Division => formato.signo(0..largo, forma.base),
            Tipo::Casilla { .. } | Tipo::Vineta | Tipo::Numero => {
                forma.x = SIGNO + NIVEL * linea.nivel as f32;
                forma.ancho -= forma.x;
                formato.dentro(texto, linea.inicio..largo, forma.base);
            }
            Tipo::Cita => {
                forma.x = escala.borde(2.0) + 14.0;
                forma.ancho -= forma.x;
                forma.base.tono = Tono::Cita;
                let signo = signo_de_cita(texto);
                formato.signo(0..signo, forma.base);
                formato.dentro(texto, signo..largo, forma.base);
            }
            Tipo::Codigo { abre, cierra } => {
                let borde = escala.borde(1.0);
                forma.x = borde + 16.0;
                forma.ancho -= 2.0 * forma.x;
                forma.tamano = TAMANO_CODIGO;
                forma.renglon = RENGLON_CODIGO;
                forma.de_codigo = true;
                forma.base.tono = Tono::Codigo;
                minimo = escala.ajustado(RENGLON_CODIGO * TAMANO_CODIGO);
                if abre || cierra {
                    formato.signo(0..largo, forma.base);
                    relleno = 7.0 + borde;
                    if !activa {
                        let alto = if abre { 1.5 * TAMANO_CODIGO } else { 6.0 };
                        dibujo.alto = alto + relleno;
                    }
                } else {
                    formato.codigo(texto, &linea.lenguaje);
                }
                if abre {
                    forma.y = 7.0 + borde;
                    dibujo.margen_arriba = 8.0;
                }
                if cierra {
                    dibujo.margen_abajo = 10.0;
                }
            }
            Tipo::Tabla {
                cabecera, columnas, ..
            } if !activa => {
                forma.tamano = TAMANO_TABLA;
                forma.junta_espacios = true;
                if cabecera {
                    forma.base.tono = Tono::Cabecera;
                    forma.base.peso = 500;
                }
                let columnas = columnas.max(1) as usize;
                dibujo.celdas(texto, forma, columnas, linea.tachada, medidor);
                return dibujo;
            }
            Tipo::Tabla { separa, .. } => {
                forma.tamano = TAMANO_CODIGO;
                forma.renglon = RENGLON_CODIGO;
                forma.de_codigo = true;
                minimo = escala.ajustado(RENGLON * TAMANO_CODIGO);
                let mut desde = if separa { largo } else { 0 };
                for (i, _) in texto.match_indices('|').filter(|_| !separa) {
                    formato.dentro(texto, desde..i, forma.base);
                    formato.signo(i..i + 1, forma.base);
                    desde = i + 1;
                }
                let resto = if separa { 0 } else { desde };
                formato.signo(resto..largo, forma.base);
            }
        }

        if linea.tachada {
            formato.apagar();
        }
        let bloque = Bloque::new(texto, linea.inicio..largo, formato, &forma, activa, medidor);
        let alto: f32 = bloque.filas.iter().map(|f| f.alto).sum();
        if dibujo.alto == 0.0 {
            dibujo.alto = alto.max(minimo) + relleno;
        }
        dibujo.bloques.push(bloque);
        dibujo
    }

    /// Una fila de tabla sin sus barras.
    fn celdas(
        &mut self,
        texto: &str,
        mut forma: Forma,
        columnas: usize,
        tachada: bool,
        medidor: &mut Medidor,
    ) {
        let borde = forma.escala.borde(1.0);
        let paso = forma.ancho / columnas as f32;
        forma.ancho = paso - 12.0;
        let barras: Vec<usize> = texto.match_indices('|').map(|(i, _)| i).collect();
        let mut y = 0.0;
        let mut alto_fila = 0.0f32;
        for (i, par) in barras.windows(2).enumerate() {
            if i > 0 && i % columnas == 0 {
                y += alto_fila;
                alto_fila = 0.0;
            }
            let celda = &texto[par[0] + 1..par[1]];
            let desde = par[0] + 1 + celda.len() - celda.trim_start().len();
            let hasta = desde + celda.trim().len();
            forma.x = (i % columnas) as f32 * paso;
            forma.y = y + 6.0;
            let mut formato = Formato::default();
            formato.dentro(texto, desde..hasta, forma.base);
            if tachada {
                formato.apagar();
            }
            let bloque = Bloque::new(texto, desde..hasta, formato, &forma, false, medidor);
            let alto: f32 = bloque.filas.iter().map(|f| f.alto).sum();
            alto_fila = alto_fila.max(alto + 12.0);
            self.bloques.push(bloque);
        }
        self.alto = y + alto_fila + borde;
    }

    /// El bloque más cercano a un punto.
    pub fn bloque_en(&self, x: f32, y: f32) -> Option<&Bloque> {
        let lejos = |b: &Bloque| {
            let arriba = b.filas.first().map_or(0.0, |f| f.y);
            let abajo = b.filas.last().map_or(0.0, |f| f.y + f.alto);
            let en_y = (arriba - y).max(y - abajo).max(0.0);
            // Entre celdas, la última que empieza antes del punto.
            let en_x = if b.x <= x {
                x - b.x
            } else {
                10_000.0 + b.x - x
            };
            (en_y, en_x)
        };
        self.bloques
            .iter()
            .min_by(|a, b| lejos(a).partial_cmp(&lejos(b)).expect("sin NaN"))
    }

    /// El bloque donde está un byte de la línea.
    pub fn bloque_de(&self, byte: usize) -> Option<&Bloque> {
        self.bloques
            .iter()
            .find(|b| byte <= b.rango.end)
            .or(self.bloques.last())
    }
}

impl Atomo {
    pub fn estilo(&self) -> usize {
        self.estilo
    }
}

impl Bloque {
    /// Desde dónde hay letras en una fila y cuánto ocupan, sin los espacios de
    /// los lados.
    pub fn escrito(&self, fila: &Fila) -> Option<(f32, f32)> {
        let mut letras = self.atomos[fila.atomos.clone()].iter();
        let primera = letras.clone().find(|a| !a.espacio)?;
        let ultima = letras.rfind(|a| !a.espacio)?;
        Some((self.x + primera.x, ultima.x + ultima.ancho - primera.x))
    }

    fn new(
        texto: &str,
        rango: Range<usize>,
        formato: Formato,
        forma: &Forma,
        con_signos: bool,
        medidor: &mut Medidor,
    ) -> Self {
        let mut bloque = Bloque {
            x: forma.x,
            rango,
            piezas: formato.piezas,
            ..Default::default()
        };
        // El primer estilo es el de la línea, que da el alto mínimo.
        bloque.estilo(forma.base, forma, medidor);
        // Lo que se ve, y de dónde viene cada carácter.
        let mut origen: Vec<(usize, Range<usize>)> = Vec::with_capacity(texto.len());
        let mut tramos: Vec<(Range<usize>, Fuente)> = Vec::new();
        let mut estilos: Vec<usize> = Vec::new();
        let mut columna = 0;
        for tramo in formato.tramos.iter().filter(|t| con_signos || !t.signo) {
            let estilo = bloque.estilo(tramo.estilo, forma, medidor);
            let inicio = bloque.vista.len();
            for (i, letra) in texto[tramo.rango.clone()].char_indices() {
                if forma.junta_espacios && letra == ' ' && bloque.vista.ends_with(' ') {
                    continue;
                }
                let desde = tramo.rango.start + i;
                origen.push((bloque.vista.len(), desde..desde + letra.len_utf8()));
                if letra == '\t' {
                    // Hasta la siguiente columna par.
                    let espacios = 2 - columna % 2;
                    bloque.vista.extend(std::iter::repeat_n(' ', espacios));
                    columna += espacios;
                } else {
                    bloque
                        .vista
                        .push(if letra.is_control() { ' ' } else { letra });
                    columna += 1;
                }
            }
            let fin = bloque.vista.len();
            if fin > inicio {
                tramos.push((inicio..fin, bloque.estilos[estilo].fuente));
                estilos.push(estilo);
            }
        }

        let mut tramo = 0;
        let mut previo: Option<Range<usize>> = None;
        for grafema in medidor.medir(&bloque.vista, &tramos) {
            while tramos[tramo].0.end <= grafema.rango.start {
                tramo += 1;
            }
            let primero = origen.partition_point(|(en, _)| *en <= grafema.rango.start) - 1;
            let ultimo = origen.partition_point(|(en, _)| *en < grafema.rango.end) - 1;
            let rango = origen[primero].1.start..origen[ultimo].1.end;
            // Una tabulación son varios espacios: todos son la misma letra.
            if previo.as_ref() == Some(&rango)
                && let Some(atomo) = bloque.atomos.last_mut()
            {
                atomo.ancho += grafema.ancho;
                atomo.vista.end = grafema.rango.end;
                continue;
            }
            previo = Some(rango.clone());
            bloque.atomos.push(Atomo {
                x: 0.0,
                ancho: grafema.ancho,
                espacio: bloque.vista[grafema.rango.clone()].trim().is_empty(),
                vista: grafema.rango,
                rango,
                estilo: estilos[tramo],
            });
        }
        bloque.repartir(forma);
        bloque
    }

    fn estilo(&mut self, estilo: Estilo, forma: &Forma, medidor: &mut Medidor) -> usize {
        if let Some(i) = self.estilos.iter().position(|e| e.estilo == estilo) {
            return i;
        }
        let fuente = forma.fuente(&estilo);
        let metricas = medidor.metricas(&fuente, forma.escala);
        self.estilos.push(EstiloMedido {
            estilo,
            fuente,
            sube: metricas.sube,
            baja: metricas.baja,
            espacio: metricas.espacio,
        });
        self.estilos.len() - 1
    }

    /// Coloca las letras en filas que quepan en el ancho.
    fn repartir(&mut self, forma: &Forma) {
        let total = self.atomos.len();
        let mut antes = vec![0.0f32; total + 1];
        let mut despues = vec![0.0f32; total + 1];
        // Los trozos resaltados repiten su borde en cada fila.
        let mut repite = vec![false; total + 1];
        for pieza in &self.piezas {
            let borde = match pieza.clase {
                Clase::Resaltado => 3.0,
                Clase::Codigo => 5.0,
                Clase::Enlace => continue,
            };
            let dentro = self.atomos_de(&pieza.rango);
            if dentro.is_empty() {
                continue;
            }
            antes[dentro.start] += borde;
            despues[dentro.end - 1] += borde;
            if pieza.clase == Clase::Resaltado {
                repite[dentro.start + 1..dentro.end].fill(true);
            }
        }
        let mut se_puede = vec![false; total + 1];
        for (byte, _) in linebreaks(&self.vista) {
            let i = self.atomos.partition_point(|a| a.vista.start < byte);
            se_puede[i] = true;
        }

        let mut y = forma.y;
        let mut inicio = 0;
        loop {
            let mut x = if repite[inicio] { 3.0 } else { 0.0 };
            let mut corte = None;
            let mut i = inicio;
            while i < total {
                if se_puede[i] && i > inicio {
                    corte = Some(i);
                }
                let atomo = &mut self.atomos[i];
                let borde = if repite[i + 1] { 3.0 } else { despues[i] };
                let fin = x + antes[i] + atomo.ancho;
                if !atomo.espacio && i > inicio && fin + borde > forma.ancho + 0.01 {
                    i = corte.unwrap_or(i);
                    break;
                }
                atomo.x = x + antes[i];
                x = fin + despues[i];
                i += 1;
            }
            let fila = self.fila(inicio..i, y, i < total, forma);
            y += fila.alto;
            self.filas.push(fila);
            if i >= total {
                break;
            }
            inicio = i;
        }
    }

    fn fila(&self, atomos: Range<usize>, y: f32, partida: bool, forma: &Forma) -> Fila {
        let caja = |estilo: &EstiloMedido| {
            let alto = forma.escala.ajustado(forma.renglon * estilo.fuente.tamano);
            let letra = estilo.sube + estilo.baja;
            let sobre = estilo.sube + forma.escala.hacia_abajo((alto - letra) / 2.0);
            (sobre, alto - sobre)
        };
        let (mut sobre, mut bajo) = caja(&self.estilos[0]);
        let mut visto = 0;
        for atomo in &self.atomos[atomos.clone()] {
            if atomo.estilo != visto {
                visto = atomo.estilo;
                let (s, b) = caja(&self.estilos[visto]);
                sobre = sobre.max(s);
                bajo = bajo.max(b);
            }
        }
        Fila {
            atomos,
            y,
            alto: sobre + bajo,
            base: y + sobre,
            partida,
        }
    }

    /// Las letras que caen dentro de un rango de la línea.
    pub fn atomos_de(&self, rango: &Range<usize>) -> Range<usize> {
        let desde = self.atomos.partition_point(|a| a.rango.start < rango.start);
        let hasta = self.atomos.partition_point(|a| a.rango.end <= rango.end);
        desde..hasta.max(desde)
    }

    pub fn trozos<'a>(&'a self, fila: &Fila) -> Vec<Trozo<'a>> {
        let mut trozos: Vec<Trozo<'a>> = Vec::new();
        let mut abierto: Option<(Range<usize>, usize, f32, f32)> = None;
        let mut cerrar = |abierto: Option<(Range<usize>, usize, f32, f32)>| {
            if let Some((vista, estilo, x, fin)) = abierto {
                trozos.push(Trozo {
                    x: self.x + x,
                    ancho: fin - x,
                    texto: &self.vista[vista],
                    estilo: &self.estilos[estilo],
                });
            }
        };
        for atomo in &self.atomos[fila.atomos.clone()] {
            match &mut abierto {
                Some((vista, estilo, _, fin))
                    if *estilo == atomo.estilo && (atomo.x - *fin).abs() < 0.01 =>
                {
                    vista.end = atomo.vista.end;
                    *fin = atomo.x + atomo.ancho;
                }
                _ => {
                    cerrar(abierto.take());
                    abierto = Some((
                        atomo.vista.clone(),
                        atomo.estilo,
                        atomo.x,
                        atomo.x + atomo.ancho,
                    ));
                }
            }
        }
        cerrar(abierto);
        trozos
    }

    /// De dónde a dónde va, en cada fila, un rango de la línea.
    pub fn franjas(&self, rango: &Range<usize>) -> Vec<(&Fila, f32, f32)> {
        let dentro = self.atomos_de(rango);
        self.filas
            .iter()
            .filter_map(|fila| {
                let desde = dentro.start.max(fila.atomos.start);
                let hasta = dentro.end.min(fila.atomos.end);
                (desde < hasta).then(|| {
                    let ultimo = &self.atomos[hasta - 1];
                    (
                        fila,
                        self.x + self.atomos[desde].x,
                        self.x + ultimo.x + ultimo.ancho,
                    )
                })
            })
            .collect()
    }

    /// Las franjas de una selección: no cubren los bordes de los trozos con
    /// fondo. Si sigue en otra línea, el salto se ve como un espacio.
    pub fn elegido(&self, rango: &Range<usize>, sigue: bool) -> Vec<(f32, f32, f32, f32)> {
        let dentro = self.atomos_de(rango);
        let mut franjas = Vec::new();
        for fila in &self.filas {
            let desde = dentro.start.max(fila.atomos.start);
            let hasta = dentro.end.min(fila.atomos.end);
            let mut abierta: Option<(f32, f32)> = None;
            for atomo in self.atomos.get(desde..hasta).unwrap_or_default() {
                let (x0, x1) = (atomo.x, atomo.x + atomo.ancho);
                abierta = match abierta {
                    Some((inicio, fin)) if x0 - fin < 0.1 => Some((inicio, x1)),
                    otra => {
                        franjas.extend(otra.map(|(a, b)| (a, fila.y, b - a, fila.alto)));
                        Some((x0, x1))
                    }
                };
            }
            franjas.extend(abierta.map(|(a, b)| (a, fila.y, b - a, fila.alto)));
        }
        if let (true, Some(fila)) = (sigue, self.filas.last()) {
            let base = &self.estilos[0];
            let ultimo = self.atomos.last();
            let x = ultimo.map_or(0.0, |a| a.x + a.ancho);
            let letra = base.sube + base.baja;
            if letra > fila.alto {
                franjas.push((x, fila.base - base.sube, base.espacio, letra));
            } else {
                franjas.push((x, fila.y, base.espacio, fila.alto));
            }
        }
        for franja in &mut franjas {
            franja.0 += self.x;
        }
        franjas
    }

    /// La fila, la x y el estilo donde se dibuja el cursor. Entre dos filas,
    /// `arriba` lo deja al final de la primera.
    pub fn cursor(&self, byte: usize, arriba: bool) -> (usize, f32, &EstiloMedido) {
        let i = self.atomos.partition_point(|a| a.rango.end <= byte);
        let previo = i.checked_sub(1).map(|p| &self.atomos[p]);
        let siguiente = self.atomos.get(i);
        let final_de = |a: &Atomo| self.x + a.x + a.ancho;
        let fila_de = |i: usize| {
            self.filas
                .iter()
                .position(|f| f.atomos.contains(&i))
                .unwrap_or(0)
        };
        match (previo, siguiente) {
            (Some(p), Some(s)) => {
                let (fila_p, fila_s) = (fila_de(i - 1), fila_de(i));
                // Con el cursor justo tras una letra se sigue su estilo.
                if (fila_p == fila_s || arriba) && p.rango.end == byte {
                    (fila_p, final_de(p), &self.estilos[p.estilo])
                } else {
                    (fila_s, self.x + s.x, &self.estilos[s.estilo])
                }
            }
            (Some(p), None) => (fila_de(i - 1), final_de(p), &self.estilos[p.estilo]),
            (None, Some(s)) => (0, self.x + s.x, &self.estilos[s.estilo]),
            (None, None) => (0, self.x, &self.estilos[0]),
        }
    }

    /// El byte de la línea que queda en `x`, y si es el final de una fila que
    /// sigue abajo.
    pub fn byte_en(&self, fila: usize, x: f32) -> (usize, bool) {
        let fila = &self.filas[fila];
        let atomos = &self.atomos[fila.atomos.clone()];
        let x = x - self.x;
        match atomos.iter().find(|a| x < a.x + a.ancho / 2.0) {
            Some(atomo) => (atomo.rango.start, false),
            None => match atomos.last() {
                Some(ultimo) => (ultimo.rango.end, fila.partida),
                None => (self.rango.end, false),
            },
        }
    }

    pub fn fila_en(&self, y: f32) -> usize {
        self.filas
            .iter()
            .position(|f| y < f.y + f.alto)
            .unwrap_or(self.filas.len() - 1)
    }
}
