//! Decide qué sitio está abierto en una ventana a partir de lo que se lee de su
//! barra, que no siempre coincide con la página: puede tener el foco y un texto
//! a medio escribir, o estar oculta en pantalla completa.

use std::time::{Duration, Instant};

use crate::direccion::dominio;

/// Al cambiar de pestaña, el título y la barra no cambian a la vez.
const ACOMODO: Duration = Duration::from_millis(600);

/// Lo que se ve de la barra de direcciones en un instante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Barra {
    /// Muestra la dirección de la página.
    Quieta(String),
    /// Tiene el foco: la persona puede estar escribiendo.
    ConFoco(String),
    /// La ventana está en pantalla completa y no la muestra.
    Oculta,
}

/// Vive solo en memoria. Del título guarda una huella, nunca el texto.
#[derive(Debug, Default)]
pub struct Memoria {
    titulo: Option<(u64, Instant)>,
    dominio: Option<String>,
}

impl Memoria {
    /// Anota la huella del título. Devuelve si cambió.
    pub fn titulo(&mut self, huella: u64, ahora: Instant) -> bool {
        let cambio = self.titulo.is_none_or(|(anterior, _)| anterior != huella);
        if cambio {
            self.titulo = Some((huella, ahora));
        }
        cambio
    }

    /// Hay que volver a leer pronto, porque el título acaba de cambiar.
    pub fn acomodando(&self, ahora: Instant) -> bool {
        self.titulo
            .is_some_and(|(_, desde)| ahora.saturating_duration_since(desde) < ACOMODO)
    }

    pub fn leer(&mut self, barra: &Barra, ahora: Instant) -> Option<&str> {
        match barra {
            Barra::Quieta(texto) => self.dominio = dominio(texto),
            // Con el mismo título sigue la misma página, escriba lo que escriba.
            Barra::ConFoco(texto) if self.acomodando(ahora) => self.dominio = dominio(texto),
            Barra::ConFoco(_) | Barra::Oculta => {}
        }
        self.dominio.as_deref()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con_foco(texto: &str) -> Barra {
        Barra::ConFoco(texto.into())
    }

    fn quieta(texto: &str) -> Barra {
        Barra::Quieta(texto.into())
    }

    #[test]
    fn escribir_en_la_barra_no_cambia_el_sitio() {
        let mut m = Memoria::default();
        let t = Instant::now();
        m.titulo(1, t);
        m.leer(&quieta("github.com/a"), t);
        let luego = t + Duration::from_secs(3);
        assert!(!m.titulo(1, luego));
        assert_eq!(m.leer(&con_foco("youtube.com"), luego), Some("github.com"));
        assert_eq!(m.leer(&con_foco(""), luego), Some("github.com"));
        assert_eq!(m.leer(&quieta("youtube.com/"), luego), Some("youtube.com"));
    }

    #[test]
    fn una_pestana_nueva_descubre_aunque_la_barra_tenga_el_foco() {
        let mut m = Memoria::default();
        let t = Instant::now();
        m.titulo(1, t);
        m.leer(&quieta("tiktok.com"), t);
        let luego = t + Duration::from_secs(3);
        assert!(m.titulo(2, luego));
        // La primera lectura todavía puede traer el texto anterior.
        assert_eq!(m.leer(&con_foco("tiktok.com"), luego), Some("tiktok.com"));
        let acomodada = luego + Duration::from_millis(200);
        assert_eq!(m.leer(&con_foco(""), acomodada), None);
    }

    #[test]
    fn en_pantalla_completa_se_conserva_el_ultimo_sitio() {
        let mut m = Memoria::default();
        let t = Instant::now();
        assert_eq!(m.leer(&Barra::Oculta, t), None);
        m.leer(&quieta("tiktok.com"), t);
        m.titulo(2, t);
        assert_eq!(m.leer(&Barra::Oculta, t), Some("tiktok.com"));
    }
}
