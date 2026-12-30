//! Una ventana del navegador: qué sitio tiene y dónde está su página. No
//! consulta a Windows: quien llama aporta lo que se ve de ella.

use std::time::{Duration, Instant};

use crate::{
    barras::{self, Huecos, Piezas},
    memoria::{Barra, Memoria},
    navegador::{Familia, Lectura},
    ventana::{Area, Margenes, Ventana, area_a_tapar},
    vigia::Salud,
};

/// Al frente, porque una página puede cambiar de dirección sin cambiar de
/// título.
pub const REVISION: Duration = Duration::from_secs(1);
/// Tras un cambio de título la barra tarda un poco en ponerse al día.
pub const REVISION_CORTA: Duration = Duration::from_millis(120);
/// A la vista, pero detrás o al lado de lo que se está usando.
const REVISION_DE_FONDO: Duration = Duration::from_secs(5);
/// Una ventana recién abierta tarda en tener barra. Antes de esto no se avisa y
/// se conserva el último sitio leído.
const PACIENCIA: Duration = Duration::from_secs(4);
/// Cuando no hay barra, buscarla recorre la ventana entera: se hace menos.
const SIN_BARRA: Duration = Duration::from_secs(5);
const SIN_BARRA_DE_FONDO: Duration = Duration::from_secs(30);

/// Mientras se desliza una barra, o el ratón se mueve donde puede hacerla salir.
const BARRAS_EN_MOVIMIENTO: Duration = Duration::from_millis(15);
/// Con el ratón quieto cerca de una, o con una afuera.
const BARRAS_CERCA: Duration = Duration::from_millis(60);
/// Al frente, por si salió con el teclado y nadie avisó.
const BARRAS_LEJOS: Duration = Duration::from_millis(400);
/// Cuánto se sigue atento después del último movimiento.
const ATENCION: Duration = Duration::from_millis(400);

/// Lo que se sabe de la ventana sin leer su barra, que es lo que cuesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aspecto {
    /// Del título solo una huella, nunca el texto.
    pub titulo: u64,
    pub cliente: Area,
    pub dpi: u32,
    pub completa: bool,
}

pub struct Vigilada {
    pub ventana: Ventana,
    pub familia: Familia,
    pub a_la_vista: bool,
    /// Su página toca taparla.
    pub tapada: bool,
    memoria: Memoria,
    aspecto: Option<Aspecto>,
    al_frente: bool,
    dominio: Option<String>,
    /// Ante la duda se trata como privada: se bloquea igual, pero no se mide.
    privada: bool,
    margenes: Margenes,
    /// El margen de arriba sin las barras que se esconden. La tapa conserva ese
    /// tamaño y se recorta cuando bajan, para no redibujarse.
    techo: Option<i32>,
    /// Lo último que se vio de la ventana tapada, y dónde estaba.
    piezas: Piezas,
    piezas_en: Area,
    proximas_piezas: Instant,
    atenta_hasta: Instant,
    sin_barra_desde: Option<Instant>,
    proxima: Instant,
}

impl Vigilada {
    pub fn nueva(ventana: Ventana, familia: Familia, ahora: Instant) -> Self {
        Self {
            ventana,
            familia,
            a_la_vista: true,
            tapada: false,
            memoria: Memoria::default(),
            aspecto: None,
            al_frente: false,
            dominio: None,
            privada: true,
            margenes: Margenes::default(),
            techo: None,
            piezas: Piezas::default(),
            piezas_en: Area::default(),
            proximas_piezas: ahora,
            atenta_hasta: ahora,
            sin_barra_desde: None,
            proxima: ahora,
        }
    }

    /// El sitio abierto y si la ventana es privada.
    pub fn sitio(&self) -> Option<(&str, bool)> {
        self.dominio.as_deref().map(|d| (d, self.privada))
    }

    /// Dónde está la página ahora mismo.
    pub fn area(&self) -> Area {
        self.aspecto
            .map(|a| self.margenes.pagina(a.cliente, a.dpi))
            .unwrap_or_default()
    }

    /// Por dónde se recorta la tapa.
    pub fn huecos(&self) -> Huecos {
        let Some(aspecto) = self.aspecto.filter(|_| self.piezas != Piezas::default()) else {
            return Huecos::default();
        };
        let (antes, cliente) = (self.piezas_en, aspecto.cliente);
        let piezas = self.piezas.corridas(
            cliente.izquierda - antes.izquierda,
            cliente.arriba - antes.arriba,
        );
        barras::huecos(cliente, self.area(), aspecto.dpi, aspecto.completa, &piezas)
    }

    /// El ratón puede estar llamando una barra o usándola.
    pub fn raton_cerca(&self, raton: (i32, i32)) -> bool {
        self.aspecto
            .is_some_and(|a| barras::cerca(raton, a.cliente, self.area(), a.dpi, &self.huecos()))
    }

    /// Algo puede estar moviendo las barras: se miran ya y se siguen de cerca.
    pub fn atender_barras(&mut self, ahora: Instant) {
        self.atenta_hasta = ahora + ATENCION;
        self.proximas_piezas = self.proximas_piezas.min(ahora);
    }

    /// Solo con la página tapada. Devuelve cuándo hay que volver a llamarla.
    pub fn mirar_barras(
        &mut self,
        ahora: Instant,
        raton: Option<(i32, i32)>,
        leer: impl FnOnce() -> Option<Piezas>,
    ) -> Instant {
        let Some(aspecto) = self.aspecto else {
            return self.proximas_piezas;
        };
        let cambio_de_tamano = (self.piezas_en.ancho(), self.piezas_en.alto())
            != (aspecto.cliente.ancho(), aspecto.cliente.alto());
        if ahora < self.proximas_piezas && !cambio_de_tamano {
            return self.proximas_piezas;
        }
        // Sin respuesta, como en Firefox, queda lo de `mirar`.
        let piezas = leer().unwrap_or_default();
        let antes = std::mem::replace(&mut self.piezas_en, aspecto.cliente);
        let quietas = self.piezas.corridas(
            aspecto.cliente.izquierda - antes.izquierda,
            aspecto.cliente.arriba - antes.arriba,
        );
        if quietas != piezas {
            self.atenta_hasta = ahora + ATENCION;
        }
        if let Some(pagina) = piezas.pagina {
            self.acomodar(aspecto, area_a_tapar(aspecto.cliente, None, Some(pagina)));
        }
        let sin_piezas = piezas == Piezas::default();
        self.piezas = piezas;
        let espera = if sin_piezas {
            BARRAS_LEJOS
        } else if ahora < self.atenta_hasta {
            BARRAS_EN_MOVIMIENTO
        } else if raton.is_some_and(|r| self.raton_cerca(r)) || !self.huecos().libres.is_empty() {
            BARRAS_CERCA
        } else if self.al_frente {
            BARRAS_LEJOS
        } else {
            REVISION
        };
        self.proximas_piezas = ahora + espera;
        self.proximas_piezas
    }

    fn acomodar(&mut self, aspecto: Aspecto, mut pagina: Area) {
        let cliente = aspecto.cliente;
        if barras::sin_barra_arriba(cliente, pagina, aspecto.dpi) {
            self.techo = Some(pagina.arriba - cliente.arriba);
        } else if let Some(techo) = self.techo {
            pagina.arriba = cliente.arriba + techo;
        }
        self.margenes = Margenes::entre(cliente, pagina, aspecto.dpi);
    }

    /// Cuándo hay que volver a mirarla aunque nadie avise.
    pub fn proxima(&self) -> Instant {
        self.proxima
    }

    /// Se pone al día y llama a `leer` solo si hace falta. `recien` indica que
    /// acaba de cambiar la ventana al frente. Devuelve si se encontró la barra,
    /// o nada si no se sabe.
    pub fn mirar(
        &mut self,
        aspecto: Aspecto,
        al_frente: bool,
        recien: bool,
        ahora: Instant,
        leer: impl FnOnce() -> Option<Lectura>,
    ) -> Option<Salud> {
        let titulo_nuevo = self.memoria.titulo(aspecto.titulo, ahora);
        let llega = al_frente && !self.al_frente;
        self.al_frente = al_frente;
        if self.aspecto.is_some_and(|antes| antes != aspecto) {
            // Al moverla se sigue con los márgenes que ya se conocen, sin leer
            // en cada paso.
            self.proxima = self.proxima.min(ahora + REVISION_CORTA);
        }
        let forma = |a: Aspecto| (a.cliente.ancho(), a.cliente.alto(), a.dpi, a.completa);
        if self.aspecto.map(forma) != Some(forma(aspecto)) {
            self.techo = None;
        }
        self.aspecto = Some(aspecto);
        if ahora < self.proxima && !titulo_nuevo && !llega {
            return None;
        }

        let lectura = leer();
        let mut espera = if al_frente && recien || self.memoria.acomodando(ahora) {
            REVISION_CORTA
        } else if al_frente {
            REVISION
        } else {
            REVISION_DE_FONDO
        };
        let salud = match lectura {
            Some(lectura) => {
                self.sin_barra_desde = None;
                self.privada = lectura.privada;
                self.dominio = self.memoria.leer(&lectura.barra, ahora).map(str::to_owned);
                let pagina = area_a_tapar(aspecto.cliente, lectura.area_barra, lectura.area_pagina);
                self.acomodar(aspecto, pagina);
                Some(Salud::Activo)
            }
            // En pantalla completa no hay barra: sigue el último sitio leído.
            None if aspecto.completa => {
                self.sin_barra_desde = None;
                self.margenes = Margenes::default();
                self.dominio = self.memoria.leer(&Barra::Oculta, ahora).map(str::to_owned);
                None
            }
            None => {
                let desde = *self.sin_barra_desde.get_or_insert(ahora);
                if ahora - desde >= PACIENCIA {
                    self.dominio = None;
                    espera = if al_frente {
                        SIN_BARRA
                    } else {
                        SIN_BARRA_DE_FONDO
                    };
                    Some(Salud::SinBarra)
                } else {
                    espera = espera.min(REVISION);
                    None
                }
            }
        };
        self.proxima = ahora + espera;
        salud
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CLIENTE: Area = Area {
        izquierda: 100,
        arriba: 50,
        derecha: 1100,
        abajo: 850,
    };

    fn aspecto(titulo: u64) -> Aspecto {
        Aspecto {
            titulo,
            cliente: CLIENTE,
            dpi: 96,
            completa: false,
        }
    }

    /// Una barra de 80 px arriba de la página.
    fn lectura(cliente: Area, direccion: &str) -> Option<Lectura> {
        Some(Lectura {
            barra: Barra::Quieta(direccion.into()),
            privada: false,
            area_barra: None,
            area_pagina: Some(Area {
                arriba: cliente.arriba + 80,
                ..cliente
            }),
        })
    }

    fn nueva(ahora: Instant) -> Vigilada {
        Vigilada::nueva(Ventana(1), Familia::Chromium, ahora)
    }

    fn no_leer() -> Option<Lectura> {
        panic!("no hacía falta leer")
    }

    fn mover(area: Area, x: i32, y: i32) -> Area {
        Area {
            izquierda: area.izquierda + x,
            arriba: area.arriba + y,
            derecha: area.derecha + x,
            abajo: area.abajo + y,
        }
    }

    /// Leída hace rato, con el título ya quieto.
    fn asentada(t: Instant) -> Vigilada {
        let mut v = nueva(t);
        for segundos in 0..2 {
            let cuando = t + Duration::from_secs(segundos);
            v.mirar(aspecto(1), true, false, cuando, || {
                lectura(CLIENTE, "youtube.com/watch")
            });
        }
        v
    }

    #[test]
    fn sigue_a_la_ventana_sin_leer_en_cada_paso() {
        let t = Instant::now();
        let mut v = asentada(t);
        let mut leidas = 0;
        // Un segundo arrastrándola, a 60 pasos por segundo.
        for paso in 0..60 {
            let cliente = mover(CLIENTE, paso * 5 - 2000, paso);
            let movida = Aspecto {
                cliente,
                ..aspecto(1)
            };
            let cuando = t + Duration::from_millis(1100 + paso as u64 * 16);
            v.mirar(movida, true, false, cuando, || {
                leidas += 1;
                lectura(cliente, "youtube.com/watch")
            });
            let esperada = Area {
                arriba: cliente.arriba + 80,
                ..cliente
            };
            assert_eq!(v.area(), esperada);
        }
        assert!((1..=9).contains(&leidas), "se leyó {leidas} veces");
    }

    #[test]
    fn cambia_de_tamano_y_de_escala_al_instante() {
        let t = Instant::now();
        let mut v = asentada(t);
        let cliente = Area {
            izquierda: 1920,
            arriba: 0,
            derecha: 2880,
            abajo: 1040,
        };
        let en_otro_monitor = Aspecto {
            cliente,
            dpi: 120,
            ..aspecto(1)
        };
        let cuando = t + Duration::from_millis(1100);
        v.mirar(en_otro_monitor, true, false, cuando, no_leer);
        // Los 80 px de arriba son 100 con la escala al 125 %.
        assert_eq!(
            v.area(),
            Area {
                arriba: 100,
                ..cliente
            }
        );
        assert_eq!(v.sitio(), Some(("youtube.com", false)));
    }

    #[test]
    fn en_pantalla_completa_tapa_todo_y_no_olvida_el_sitio() {
        let t = Instant::now();
        let mut v = asentada(t);
        let cliente = Area {
            izquierda: 0,
            arriba: 0,
            derecha: 1920,
            abajo: 1080,
        };
        let completa = Aspecto {
            cliente,
            completa: true,
            ..aspecto(2)
        };
        for segundos in 2..20 {
            let cuando = t + Duration::from_secs(segundos);
            assert_eq!(v.mirar(completa, true, false, cuando, || None), None);
        }
        // Sigue sin ser privada: un Instagram en pantalla completa se mide.
        assert_eq!(v.sitio(), Some(("youtube.com", false)));
        assert_eq!(v.area(), cliente);
        // Al salir vuelve a dejar libre la barra.
        let cuando = t + Duration::from_secs(21);
        v.mirar(aspecto(1), true, false, cuando, || {
            lectura(CLIENTE, "youtube.com")
        });
        assert_eq!(v.area().arriba, CLIENTE.arriba + 80);
    }

    #[test]
    fn si_no_se_lee_la_barra_espera_y_luego_destapa_y_avisa() {
        let t = Instant::now();
        let mut v = asentada(t);
        let falla = |v: &mut Vigilada, milis| {
            let cuando = t + Duration::from_millis(milis);
            v.mirar(aspecto(1), true, false, cuando, || None)
        };
        assert_eq!(falla(&mut v, 2000), None);
        assert_eq!(falla(&mut v, 5900), None);
        assert!(v.sitio().is_some());
        assert_eq!(falla(&mut v, 6000 + 900), Some(Salud::SinBarra));
        assert_eq!(v.sitio(), None);
        // Después la busca cada cinco segundos, no en cada vuelta.
        let cuando = t + Duration::from_millis(9000);
        assert_eq!(v.mirar(aspecto(1), true, false, cuando, no_leer), None);
        let cuando = t + Duration::from_millis(12_000);
        let salud = v.mirar(aspecto(1), true, false, cuando, || {
            lectura(CLIENTE, "youtube.com")
        });
        assert_eq!(salud, Some(Salud::Activo));
        assert!(v.sitio().is_some());
    }

    #[test]
    fn de_fondo_se_lee_menos_salvo_que_cambie_el_titulo() {
        let t = Instant::now();
        let mut v = asentada(t);
        let s = |n| t + Duration::from_secs(n);
        v.mirar(aspecto(1), false, false, s(2), || {
            lectura(CLIENTE, "youtube.com")
        });
        v.mirar(aspecto(1), false, false, s(6), no_leer);
        v.mirar(aspecto(2), false, false, s(6), || {
            lectura(CLIENTE, "docs.rs")
        });
        assert_eq!(v.sitio(), Some(("docs.rs", false)));
        // Al volver al frente se lee sin esperar.
        let mut leida = false;
        v.mirar(aspecto(2), true, true, s(6), || {
            leida = true;
            lectura(CLIENTE, "docs.rs")
        });
        assert!(leida);
    }
}
