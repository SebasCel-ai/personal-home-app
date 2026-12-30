use chrono::NaiveTime;
use nucleo::{
    Bloqueo,
    bloqueo::{
        FIJOS, INSTAGRAM, Instagram,
        reglas::{cubre, sin_acortar},
    },
};

/// Qué sitios están cerrados y cuánto tiempo de Instagram se ha usado hoy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Politica {
    siempre: Vec<String>,
    instagram: Instagram,
    segundos_usados: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Siempre,
    /// Aún no es la hora en punto en que abre.
    AunNoAbre {
        abre: u32,
    },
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
    /// `segundos_usados` es lo que ya se gastó hoy del tiempo de Instagram,
    /// aunque todavía no se haya podido guardar.
    pub fn para(bloqueo: &Bloqueo, segundos_usados: u32) -> Self {
        let fijos = FIJOS.iter().map(|(_, dominio)| (*dominio).to_owned());
        let suyos = bloqueo.sitios.iter().map(|sitio| sitio.dominio.clone());
        Self {
            siempre: fijos.chain(suyos).collect(),
            instagram: bloqueo.instagram,
            segundos_usados,
        }
    }

    /// Por qué está cerrado ahora ese dominio, si lo está.
    pub fn motivo(&self, dominio: &str, hora: NaiveTime) -> Option<Motivo> {
        match self.decidir(dominio, false, 0, hora) {
            Decision::Cerrado { motivo, .. } => Some(motivo),
            _ => None,
        }
    }

    /// `sin_contar` son los segundos de cupo medidos después de crear esta
    /// política, para cerrar a tiempo sin esperar a la próxima.
    pub fn decidir(
        &self,
        dominio: &str,
        privada: bool,
        sin_contar: u32,
        hora: NaiveTime,
    ) -> Decision {
        let dominio = sin_acortar(dominio);
        let cerrado = |sitio: &str, motivo| Decision::Cerrado {
            sitio: sitio.into(),
            motivo,
        };
        if let Some(sitio) = self.siempre.iter().find(|s| cubre(s, dominio)) {
            return cerrado(sitio, Motivo::Siempre);
        }
        if !cubre(INSTAGRAM, dominio) {
            return Decision::Libre;
        }
        let Instagram { minutos, abre, .. } = self.instagram;
        if !self.instagram.abierto(hora) {
            cerrado(INSTAGRAM, Motivo::AunNoAbre { abre })
        } else if self.segundos_usados.saturating_add(sin_contar) >= minutos * 60 {
            cerrado(INSTAGRAM, Motivo::CupoAgotado { minutos })
        } else if privada {
            cerrado(INSTAGRAM, Motivo::VentanaPrivada)
        } else {
            Decision::ConCupo
        }
    }
}

#[cfg(test)]
mod pruebas {
    use nucleo::bloqueo::Sitio;

    use super::*;

    fn politica(segundos_usados: u32) -> Politica {
        let bloqueo = Bloqueo {
            sitios: vec![Sitio {
                dominio: "x.com".into(),
                se_quita: None,
            }],
            ..Bloqueo::default()
        };
        Politica::para(&bloqueo, segundos_usados)
    }

    fn a_las(horas: u32, minutos: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(horas, minutos, 0).unwrap()
    }

    fn motivo(decision: Decision) -> Option<Motivo> {
        match decision {
            Decision::Cerrado { motivo, .. } => Some(motivo),
            _ => None,
        }
    }

    #[test]
    fn instagram_abre_a_su_hora_y_mientras_quede_cupo() {
        let agotado = Some(Motivo::CupoAgotado { minutos: 20 });
        let instagram = |usados, sin_contar, hora| {
            politica(usados).decidir("www.instagram.com", false, sin_contar, hora)
        };
        let temprano = Some(Motivo::AunNoAbre { abre: 19 });
        assert_eq!(motivo(instagram(0, 0, a_las(18, 59))), temprano);
        assert_eq!(motivo(instagram(0, 0, a_las(0, 0))), temprano);
        assert_eq!(instagram(0, 0, a_las(19, 0)), Decision::ConCupo);
        assert_eq!(instagram(20 * 60 - 1, 0, a_las(23, 59)), Decision::ConCupo);
        assert_eq!(motivo(instagram(20 * 60, 0, a_las(20, 0))), agotado);
        assert_eq!(motivo(instagram(20 * 60 - 5, 5, a_las(20, 0))), agotado);
    }

    #[test]
    fn lo_bloqueado_lo_esta_a_toda_hora() {
        for (dominio, sitio) in [
            ("youtube.com", "youtube.com"),
            ("m.youtube.com", "youtube.com"),
            ("youtu.be", "youtube.com"),
            ("vm.tiktok.com", "tiktok.com"),
            ("tiktok.com", "tiktok.com"),
            ("mobile.x.com", "x.com"),
        ] {
            let esperada = Decision::Cerrado {
                sitio: sitio.into(),
                motivo: Motivo::Siempre,
            };
            assert_eq!(
                politica(0).decidir(dominio, false, 0, a_las(20, 0)),
                esperada
            );
        }
        for parecido in [
            "notyoutube.com",
            "youtube.com.co",
            "miyoutu.be",
            "netflix.com",
        ] {
            let decision = politica(0).decidir(parecido, false, 0, a_las(20, 0));
            assert_eq!(decision, Decision::Libre, "{parecido}");
        }
    }

    #[test]
    fn en_privado_no_se_abre_lo_que_tiene_cupo() {
        let decision = politica(0).decidir("instagram.com", true, 0, a_las(20, 0));
        assert_eq!(motivo(decision), Some(Motivo::VentanaPrivada));
        let otro = politica(0).decidir("docs.rs", true, 0, a_las(20, 0));
        assert_eq!(otro, Decision::Libre);
    }
}
