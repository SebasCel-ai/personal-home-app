use nucleo::{Ajustes, RegistroDia};

/// Los dominios cerrados en este momento.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Politica {
    dominios: Vec<String>,
}

impl Politica {
    /// Los sitios bloqueados lo están siempre. Los de tras el cierre se abren
    /// con el día cerrado y hasta agotar el cupo.
    pub fn para(ajustes: &Ajustes, registro: &RegistroDia) -> Self {
        let abierto = registro.cerrado()
            && registro.segundos_instagram < ajustes.minutos_instagram.saturating_mul(60);
        let mut dominios = ajustes.sitios_bloqueados.clone();
        if !abierto {
            dominios.extend(ajustes.sitios_tras_cierre.iter().cloned());
        }
        dominios.sort();
        dominios.dedup();
        Self { dominios }
    }

    pub fn dominios(&self) -> &[String] {
        &self.dominios
    }

    /// Vale para el dominio y sus subdominios.
    pub fn bloquea(&self, dominio: &str) -> bool {
        let dominio = dominio.trim_end_matches('.').to_ascii_lowercase();
        self.dominios.iter().any(|bloqueado| {
            dominio
                .strip_suffix(bloqueado.as_str())
                .is_some_and(|resto| resto.is_empty() || resto.ends_with('.'))
        })
    }
}

#[cfg(test)]
mod pruebas {
    use nucleo::{Almacen, Momento};

    use super::*;

    fn registro(cerrado: bool, segundos_instagram: u32) -> RegistroDia {
        let ahora = Momento::ahora();
        let mut registro = Almacen::en_memoria()
            .unwrap()
            .registro_de_hoy(&ahora)
            .unwrap();
        registro.cerrado_en = cerrado.then_some(ahora.utc);
        registro.segundos_instagram = segundos_instagram;
        registro
    }

    #[test]
    fn instagram_se_abre_solo_con_el_dia_cerrado_y_cupo() {
        let ajustes = Ajustes::default();
        let bloquea = |cerrado, segundos, sitio| {
            Politica::para(&ajustes, &registro(cerrado, segundos)).bloquea(sitio)
        };
        assert!(bloquea(false, 0, "instagram.com"));
        assert!(!bloquea(true, 0, "instagram.com"));
        assert!(!bloquea(true, 20 * 60 - 1, "instagram.com"));
        assert!(bloquea(true, 20 * 60, "instagram.com"));
        assert!(bloquea(true, 0, "youtube.com"));
        assert!(bloquea(true, 0, "tiktok.com"));
    }

    #[test]
    fn incluye_subdominios_pero_no_nombres_parecidos() {
        let politica = Politica::para(&Ajustes::default(), &registro(false, 0));
        assert!(politica.bloquea("www.youtube.com"));
        assert!(politica.bloquea("M.YouTube.com."));
        assert!(!politica.bloquea("noyoutube.com"));
        assert!(!politica.bloquea("youtube.com.co"));
    }
}
