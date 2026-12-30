//! Cuánto mide cada letra. Usa el mismo motor y las mismas fuentes que Slint,
//! así que lo medido coincide con lo que Slint dibuja.

use std::{collections::HashMap, ops::Range};

use crate::escala::Escala;
use parley::{
    FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, GenericFamily, LayoutContext,
    StyleProperty,
    fontique::{Collection, SourceCache},
};

/// Una letra concreta: familia, tamaño y forma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fuente {
    pub codigo: bool,
    pub tamano: f32,
    pub peso: u16,
    pub cursiva: bool,
    /// Espacio extra entre letras.
    pub espaciado: f32,
}

/// Distancias desde la línea base, redondeadas como en el diseño.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Metricas {
    pub sube: f32,
    pub baja: f32,
    /// Del borde de un `Text` de Slint a su línea base.
    pub base_en_slint: f32,
    pub alto_en_slint: f32,
    /// El ancho de un espacio.
    pub espacio: f32,
}

/// Una letra tal como se ve: puede ser más de un carácter.
#[derive(Debug, Clone, PartialEq)]
pub struct Grafema {
    pub rango: Range<usize>,
    pub ancho: f32,
}

pub struct Medidor {
    fuentes: FontContext,
    contexto: LayoutContext<()>,
    metricas: HashMap<(bool, u32, u16, bool, u32), Metricas>,
    /// Familia del texto y familia del código.
    familias: [String; 2],
}

impl Medidor {
    pub fn new(fuentes: Collection, texto: &str, codigo: &str) -> Self {
        Self {
            fuentes: FontContext {
                collection: fuentes,
                source_cache: SourceCache::default(),
            },
            contexto: LayoutContext::new(),
            metricas: HashMap::new(),
            familias: [texto.to_owned(), codigo.to_owned()],
        }
    }

    /// Mide `texto` en un solo renglón. Los tramos lo cubren todo y en orden.
    pub fn medir(&mut self, texto: &str, tramos: &[(Range<usize>, Fuente)]) -> Vec<Grafema> {
        if texto.is_empty() {
            return Vec::new();
        }
        let familias = self.familias.clone().map(|f| familia(&f));
        let mut armado = self
            .contexto
            .ranged_builder(&mut self.fuentes, texto, 1.0, false);
        for (rango, fuente) in tramos.iter().filter(|(rango, _)| !rango.is_empty()) {
            for propiedad in propiedades(fuente, &familias) {
                armado.push(propiedad, rango.clone());
            }
        }
        let mut medido = armado.build(texto);
        medido.break_all_lines(None);
        let mut grafemas: Vec<Grafema> = medido
            .lines()
            .flat_map(|linea| linea.runs())
            .flat_map(|trozo| trozo.clusters())
            .map(|letra| Grafema {
                rango: letra.text_range(),
                ancho: letra.advance(),
            })
            .collect();
        // El texto de derecha a izquierda llega en el orden en que se ve.
        grafemas.sort_by_key(|g| g.rango.start);
        grafemas
    }

    pub(crate) fn metricas(&mut self, fuente: &Fuente, escala: Escala) -> Metricas {
        let clave = (
            fuente.codigo,
            fuente.tamano.to_bits(),
            fuente.peso,
            fuente.cursiva,
            escala.0.to_bits(),
        );
        if let Some(metricas) = self.metricas.get(&clave) {
            return *metricas;
        }
        let espacio = self.medir(" ", &[(0..1, *fuente)]);
        let espacio = espacio.first().map_or(0.0, |g| g.ancho);
        let familias = self.familias.clone().map(|f| familia(&f));
        let mut armado = self
            .contexto
            .ranged_builder(&mut self.fuentes, "x", 1.0, false);
        for propiedad in propiedades(fuente, &familias) {
            armado.push_default(propiedad);
        }
        let mut medido = armado.build("x");
        medido.break_all_lines(None);
        let metricas = medido
            .lines()
            .next()
            .and_then(|linea| linea.runs().next())
            .map(|trozo| {
                let m = trozo.font_metrics();
                Metricas {
                    sube: escala.redondo(m.ascent),
                    baja: escala.redondo(m.descent),
                    base_en_slint: m.ascent + m.leading / 2.0,
                    alto_en_slint: m.ascent + m.descent + m.leading,
                    espacio,
                }
            })
            .unwrap_or_default();
        self.metricas.insert(clave, metricas);
        metricas
    }
}

/// La familia pedida y las que Slint usa si falta una letra.
fn familia(nombre: &str) -> FontFamily<'static> {
    FontFamily::List(
        vec![
            FontFamilyName::Named(nombre.to_owned().into()),
            FontFamilyName::Generic(GenericFamily::SystemUi),
            FontFamilyName::Generic(GenericFamily::SansSerif),
        ]
        .into(),
    )
}

fn propiedades<'a>(fuente: &Fuente, familias: &[FontFamily<'a>; 2]) -> [StyleProperty<'a, ()>; 5] {
    [
        StyleProperty::FontFamily(familias[fuente.codigo as usize].clone()),
        StyleProperty::FontSize(fuente.tamano),
        StyleProperty::FontWeight(FontWeight::new(fuente.peso as f32)),
        StyleProperty::FontStyle(if fuente.cursiva {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        }),
        StyleProperty::LetterSpacing(fuente.espaciado),
    ]
}
