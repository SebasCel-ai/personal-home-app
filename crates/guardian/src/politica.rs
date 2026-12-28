use nucleo::{Ajustes, RegistroDia, ajustes::MAXIMO_INSTAGRAM};

use crate::direccion::pertenece;

/// Qué sitios están cerrados, según los ajustes vigentes y el día.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Politica {
    siempre: Vec<String>,
    tras_cierre: Vec<String>,
    dia_cerrado: bool,
    minutos: u32,
    segundos_usados: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Siempre,
    DiaAbierto,
    /// Se usaron todos los minutos del día.
    CupoAgotado {
        minutos: u32,
    },
    /// En una ventana privada no se mide nada, así que el cupo no valdría.
    VentanaPrivada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Libre,
    /// Abierto mientras quede cupo: su tiempo se descuenta.
    ConCupo,
    Cerrado {
        /// El sitio tal como está en Ajustes, sin subdominio.
        sitio: String,
        motivo: Motivo,
    },
}

impl Politica {
    /// `sin_guardar` son segundos de cupo ya entregados que no llegaron a
    /// `registro`.
    pub fn para(ajustes: &Ajustes, registro: &RegistroDia, sin_guardar: u32) -> Self {
        Self {
            siempre: ajustes.sitios_bloqueados.clone(),
            tras_cierre: ajustes.sitios_tras_cierre.clone(),
            dia_cerrado: registro.cerrado(),
            minutos: ajustes.minutos_instagram.min(MAXIMO_INSTAGRAM),
            segundos_usados: registro.segundos_instagram.saturating_add(sin_guardar),
        }
    }

    /// `sin_contar` son los segundos de cupo medidos después de crear esta
    /// política, para cerrar a tiempo sin esperar a la próxima.
    pub fn decidir(&self, dominio: &str, privada: bool, sin_contar: u32) -> Decision {
        let en = |sitios: &[String]| sitios.iter().find(|s| pertenece(dominio, s)).cloned();
        let cerrado = |sitio, motivo| Decision::Cerrado { sitio, motivo };
        if let Some(sitio) = en(&self.siempre) {
            return cerrado(sitio, Motivo::Siempre);
        }
        let Some(sitio) = en(&self.tras_cierre) else {
            return Decision::Libre;
        };
        if !self.dia_cerrado {
            cerrado(sitio, Motivo::DiaAbierto)
        } else if self.segundos_usados.saturating_add(sin_contar) >= self.minutos * 60 {
            let minutos = self.minutos;
            cerrado(sitio, Motivo::CupoAgotado { minutos })
        } else if privada {
            cerrado(sitio, Motivo::VentanaPrivada)
        } else {
            Decision::ConCupo
        }
    }
}

#[cfg(test)]
mod pruebas {
    use nucleo::{Almacen, Momento};

    use super::*;

    fn politica(cerrado: bool, segundos_instagram: u32) -> Politica {
        let ahora = Momento::ahora();
        let mut registro = Almacen::en_memoria()
            .unwrap()
            .registro_de_hoy(&ahora)
            .unwrap();
        registro.cerrado_en = cerrado.then_some(ahora.utc);
        registro.segundos_instagram = segundos_instagram;
        Politica::para(&Ajustes::default(), &registro, 0)
    }

    fn motivo(decision: Decision) -> Option<Motivo> {
        match decision {
            Decision::Cerrado { motivo, .. } => Some(motivo),
            _ => None,
        }
    }

    #[test]
    fn instagram_se_abre_solo_con_el_dia_cerrado_y_cupo() {
        let agotado = Some(Motivo::CupoAgotado { minutos: 20 });
        let instagram = |cerrado, usados, sin_guardar| {
            politica(cerrado, usados).decidir("instagram.com", false, sin_guardar)
        };
        assert_eq!(motivo(instagram(false, 0, 0)), Some(Motivo::DiaAbierto));
        assert_eq!(instagram(true, 0, 0), Decision::ConCupo);
        assert_eq!(instagram(true, 20 * 60 - 1, 0), Decision::ConCupo);
        assert_eq!(motivo(instagram(true, 20 * 60, 0)), agotado);
        assert_eq!(motivo(instagram(true, 20 * 60 - 5, 5)), agotado);
    }

    #[test]
    fn el_cupo_nunca_pasa_de_30_minutos() {
        let politica = Politica {
            minutos: 0,
            ..politica(true, 30 * 60)
        };
        assert!(motivo(politica.decidir("instagram.com", false, 0)).is_some());

        let ahora = Momento::ahora();
        let mut registro = Almacen::en_memoria()
            .unwrap()
            .registro_de_hoy(&ahora)
            .unwrap();
        registro.cerrado_en = Some(ahora.utc);
        registro.segundos_instagram = 30 * 60;
        let ajustes = Ajustes {
            minutos_instagram: 90,
            ..Ajustes::default()
        };
        let decision = Politica::para(&ajustes, &registro, 0).decidir("instagram.com", false, 0);
        assert_eq!(motivo(decision), Some(Motivo::CupoAgotado { minutos: 30 }));
    }

    #[test]
    fn cerrar_el_dia_no_abre_lo_que_siempre_esta_cerrado() {
        for sitio in ["youtube.com", "m.youtube.com", "tiktok.com"] {
            let decision = politica(true, 0).decidir(sitio, false, 0);
            assert_eq!(motivo(decision), Some(Motivo::Siempre));
        }
        let parecido = politica(false, 0).decidir("notyoutube.com", false, 0);
        assert_eq!(parecido, Decision::Libre);
    }

    #[test]
    fn el_aviso_nombra_el_sitio_y_no_el_subdominio() {
        let Decision::Cerrado { sitio, .. } = politica(false, 0).decidir("m.tiktok.com", false, 0)
        else {
            panic!("debe estar cerrado");
        };
        assert_eq!(sitio, "tiktok.com");
    }

    #[test]
    fn en_privado_se_bloquea_y_no_hay_cupo() {
        let abierta = politica(true, 0);
        assert_eq!(
            motivo(abierta.decidir("instagram.com", true, 0)),
            Some(Motivo::VentanaPrivada)
        );
        assert_eq!(
            motivo(abierta.decidir("tiktok.com", true, 0)),
            Some(Motivo::Siempre)
        );
        assert_eq!(abierta.decidir("docs.rs", true, 0), Decision::Libre);
    }
}
