//! Las listas de Home. Cada fila conserva su sitio mientras se anima: la que se
//! va termina de cerrarse antes de desaparecer, y las demás se corren a su
//! lugar. Slint mueve cada fila según `lugar`, no según su orden en el modelo.

use std::{cell::Cell, rc::Rc, time::Duration};

use slint::{Model, ModelRc, Timer, TimerMode, VecModel};

use crate::{FaseFila, FilaHome};

/// Lo que tarda en llenarse el círculo: `Movimiento.rapido`.
const LLENA: Duration = Duration::from_millis(160);
/// Lo que tarda en cerrarse una fila: `Movimiento.medio`.
const CIERRA: Duration = Duration::from_millis(220);
/// Lo que tardan las demás en quedarse quietas: `Movimiento.mueve` y el final del
/// resorte. Si se ordenan antes, dan un salto.
const ASIENTA: Duration = Duration::from_millis(600);

#[derive(Clone)]
pub struct Lista(Rc<Interior>);

struct Interior {
    modelo: Rc<VecModel<FilaHome>>,
    /// Lo que se mira. Al cambiar, no se anima nada.
    vista: Cell<Option<usize>>,
    reloj: Timer,
}

impl Lista {
    pub fn nueva() -> Self {
        Self(Rc::new(Interior {
            modelo: Rc::default(),
            vista: Cell::default(),
            reloj: Timer::default(),
        }))
    }

    pub fn modelo(&self) -> ModelRc<FilaHome> {
        ModelRc::from(self.0.modelo.clone())
    }

    /// Deja la lista con estas filas, en este orden. `terminada` dice si una que
    /// ya no está se terminó: su círculo se llena antes de cerrarse.
    pub fn poner(&self, vista: usize, filas: Vec<FilaHome>, terminada: impl Fn(&str) -> bool) {
        let modelo = &self.0.modelo;
        if self.0.vista.replace(Some(vista)) != Some(vista) {
            self.0.reloj.stop();
            modelo.set_vec(numerar(filas));
            return;
        }
        let (nuevas, se_mueve) = conciliar(modelo.iter().collect(), filas, terminada);
        for (i, fila) in nuevas.iter().enumerate() {
            match modelo.row_data(i) {
                Some(actual) if actual == *fila => {}
                Some(_) => modelo.set_row_data(i, fila.clone()),
                None => modelo.push(fila.clone()),
            }
        }
        if se_mueve {
            self.seguir();
        }
    }

    /// El siguiente paso de la animación.
    fn seguir(&self) {
        let lista = self.clone();
        let hay = |fase| self.0.modelo.iter().any(|fila| fila.fase == fase);
        if hay(FaseFila::Llena) {
            self.0.reloj.start(TimerMode::SingleShot, LLENA, move || {
                let filas = cerrar_llenas(lista.0.modelo.iter().collect());
                for (i, fila) in filas.into_iter().enumerate() {
                    lista.0.modelo.set_row_data(i, fila);
                }
                lista.seguir();
            });
        } else if hay(FaseFila::Sale) {
            // Cerrada ya no se ve: no espera a que las demás se queden quietas.
            self.0.reloj.start(TimerMode::SingleShot, CIERRA, move || {
                lista.quitar_cerradas();
                lista.acomodar_en(ASIENTA - CIERRA);
            });
        } else {
            self.acomodar_en(ASIENTA);
        }
    }

    fn acomodar_en(&self, espera: Duration) {
        let lista = self.clone();
        self.0
            .reloj
            .start(TimerMode::SingleShot, espera, move || lista.acomodar());
    }

    fn quitar_cerradas(&self) {
        let modelo = &self.0.modelo;
        for i in (0..modelo.row_count()).rev() {
            if modelo.row_data(i).is_some_and(|f| f.fase == FaseFila::Sale) {
                modelo.remove(i);
            }
        }
    }

    /// Quita las que ya se cerraron y deja el modelo en el orden en que se ve,
    /// que es el del teclado.
    fn acomodar(&self) {
        self.quitar_cerradas();
        let modelo = &self.0.modelo;
        for i in 0..modelo.row_count() {
            let Some(j) = modelo.iter().position(|fila| fila.lugar as usize == i) else {
                continue;
            };
            let mut fila = modelo.row_data(j).unwrap_or_default();
            let quieta = fila.fase == FaseFila::Quieta;
            fila.fase = FaseFila::Quieta;
            if i != j {
                modelo.remove(j);
                modelo.insert(i, fila);
            } else if !quieta {
                modelo.set_row_data(i, fila);
            }
        }
    }
}

fn numerar(mut filas: Vec<FilaHome>) -> Vec<FilaHome> {
    for (i, fila) in filas.iter_mut().enumerate() {
        fila.lugar = i as i32;
    }
    filas
}

/// Las filas que había, con sus datos nuevos, y al final las que llegan. Dice
/// también si algo cambió de sitio.
fn conciliar(
    antes: Vec<FilaHome>,
    mut filas: Vec<FilaHome>,
    terminada: impl Fn(&str) -> bool,
) -> (Vec<FilaHome>, bool) {
    // Las que se están llenando guardan su lugar hasta cerrarse.
    let mut se_van: Vec<FilaHome> = antes
        .iter()
        .filter(|fila| !filas.iter().any(|nueva| nueva.id == fila.id))
        .cloned()
        .collect();
    for fila in &mut se_van {
        fila.fase = match fila.fase {
            FaseFila::Sale | FaseFila::Llena => fila.fase,
            _ if terminada(&fila.id) => FaseFila::Llena,
            _ => FaseFila::Sale,
        };
    }
    let mut llenas: Vec<_> = se_van
        .iter()
        .filter(|f| f.fase == FaseFila::Llena)
        .collect();
    llenas.sort_by_key(|fila| fila.lugar);
    for fila in llenas {
        filas.insert(filas.len().min(fila.lugar as usize), fila.clone());
    }
    let mut filas = numerar(filas);

    let mut se_mueve = !se_van.is_empty();
    let mut juntas = Vec::with_capacity(antes.len() + filas.len());
    for vieja in antes {
        if let Some(i) = filas.iter().position(|fila| fila.id == vieja.id) {
            let mut fila = filas.remove(i);
            se_mueve |= fila.lugar != vieja.lugar;
            if fila.fase != FaseFila::Llena && vieja.fase == FaseFila::Entra {
                fila.fase = FaseFila::Entra;
                se_mueve = true;
            }
            juntas.push(fila);
        } else if let Some(fila) = se_van.iter().find(|fila| fila.id == vieja.id) {
            juntas.push(fila.clone());
        }
    }
    for mut fila in filas {
        fila.fase = FaseFila::Entra;
        se_mueve = true;
        juntas.push(fila);
    }
    (juntas, se_mueve)
}

/// Las que ya se llenaron empiezan a cerrarse, y las de abajo suben.
fn cerrar_llenas(mut filas: Vec<FilaHome>) -> Vec<FilaHome> {
    let mut orden: Vec<usize> = (0..filas.len())
        .filter(|i| !matches!(filas[*i].fase, FaseFila::Llena | FaseFila::Sale))
        .collect();
    orden.sort_by_key(|i| filas[*i].lugar);
    for fila in &mut filas {
        if fila.fase == FaseFila::Llena {
            fila.fase = FaseFila::Sale;
        }
    }
    for (lugar, i) in orden.into_iter().enumerate() {
        filas[i].lugar = lugar as i32;
    }
    filas
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn filas(ids: &str) -> Vec<FilaHome> {
        let fila = |c: char| FilaHome {
            id: c.to_string().into(),
            ..FilaHome::default()
        };
        ids.chars().map(fila).collect()
    }

    fn ver(filas: &[FilaHome]) -> String {
        let una = |f: &FilaHome| {
            let fase = match f.fase {
                FaseFila::Quieta => "",
                FaseFila::Entra => "+",
                FaseFila::Llena => "*",
                FaseFila::Sale => "-",
            };
            format!("{}{}{fase}", f.id, f.lugar)
        };
        filas.iter().map(una).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn la_terminada_espera_llena_y_luego_se_cierra() {
        let antes = numerar(filas("abc"));
        let (ahora, se_mueve) = conciliar(antes, filas("ac"), |id| id == "b");
        assert!(se_mueve);
        assert_eq!(ver(&ahora), "a0 b1* c2");
        // Un refresco en medio no la corta.
        let (ahora, _) = conciliar(ahora, filas("ac"), |_| false);
        assert_eq!(ver(&ahora), "a0 b1* c2");
        assert_eq!(ver(&cerrar_llenas(ahora)), "a0 b1- c1");
    }

    #[test]
    fn las_demas_abren_espacio_a_la_que_llega() {
        let antes = numerar(filas("abc"));
        let (ahora, _) = conciliar(antes, filas("axb"), |_| false);
        assert_eq!(ver(&ahora), "a0 b2 c2- x1+");
        // Si vuelve antes de cerrarse, sigue ahí.
        let (ahora, _) = conciliar(ahora, filas("axbc"), |_| false);
        assert_eq!(ver(&ahora), "a0 b2 c3 x1+");
    }

    #[test]
    fn sin_cambios_no_se_anima() {
        let antes = numerar(filas("abc"));
        let (ahora, se_mueve) = conciliar(antes.clone(), filas("abc"), |_| true);
        assert!(!se_mueve && ahora == antes);
    }

    #[test]
    fn al_final_el_orden_es_el_que_se_ve() {
        let lista = Lista::nueva();
        lista.poner(0, filas("abcd"), |_| false);
        lista.poner(0, filas("dxa"), |_| false);
        lista.acomodar();
        let quedan: Vec<_> = lista.0.modelo.iter().collect();
        assert_eq!(ver(&quedan), "d0 x1 a2");
        // Otro día se cambia de golpe.
        lista.poner(3, filas("zy"), |_| true);
        let quedan: Vec<_> = lista.0.modelo.iter().collect();
        assert_eq!(ver(&quedan), "z0 y1");
    }
}
