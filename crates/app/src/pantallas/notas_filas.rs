//! Cómo cambian las filas de la lista de Notas: las que llegan entran una detrás
//! de otra y las demás se corren a su nuevo sitio. Las que se van pasan a otro
//! modelo, que solo se dibuja un momento mientras se apagan.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use slint::{Model, ModelRc, Timer, TimerMode, VecModel};

use crate::{FilaNotas, QueFilaNotas};

/// Lo que tarda en apagarse una fila que se va: `Movimiento.se-va`.
const SE_VA: Duration = Duration::from_millis(170);
/// Desde aquí las que llegan entran juntas: nadie espera a la última.
const TOPE: i32 = 10;

#[derive(Clone, Default)]
pub struct Filas {
    modelo: Rc<VecModel<FilaNotas>>,
    idas: Rc<VecModel<FilaNotas>>,
    reloj: Rc<Timer>,
}

impl Filas {
    pub fn modelo(&self) -> ModelRc<FilaNotas> {
        ModelRc::from(self.modelo.clone())
    }

    /// Las que se acaban de ir.
    pub fn idas(&self) -> ModelRc<FilaNotas> {
        ModelRc::from(self.idas.clone())
    }

    pub fn poner(&self, mut nuevas: Vec<FilaNotas>) {
        let idas = conciliar(self.modelo.iter().collect(), &mut nuevas);
        editor::igualar(&self.modelo, nuevas, es_la_misma);
        if idas.is_empty() {
            return;
        }
        // Lo que ya se estaba apagando se quita.
        self.idas.set_vec(idas);
        let idas = self.idas.clone();
        self.reloj
            .start(TimerMode::SingleShot, SE_VA, move || idas.clear());
    }

    /// Cambia el nombre que se ve, sin esperar a que se guarde.
    pub fn nombrar(&self, id: &str, nombre: &str) {
        let lugar = self.modelo.iter().position(|fila| fila.id == id);
        if let Some((lugar, mut fila)) = lugar.and_then(|i| Some((i, self.modelo.row_data(i)?))) {
            fila.nombre = nombre.into();
            self.modelo.set_row_data(lugar, fila);
        }
    }
}

fn es_la_misma(una: &FilaNotas, otra: &FilaNotas) -> bool {
    (una.que, &una.id) == (otra.que, &otra.id)
}

/// Numera las que llegan y da las que se van.
fn conciliar(antes: Vec<FilaNotas>, nuevas: &mut [FilaNotas]) -> Vec<FilaNotas> {
    let clave = |fila: &FilaNotas| (fila.que as i32, fila.id.clone());
    let viejas: HashMap<_, _> = antes.iter().map(|f| (clave(f), f.entra)).collect();
    let mut llegan = 0;
    for fila in nuevas.iter_mut() {
        fila.entra = match viejas.get(&clave(fila)) {
            Some(entra) => *entra,
            // La primera vez aparecen todas en su sitio. Un nombre que se escribe
            // tiene su propia entrada.
            None if antes.is_empty() || fila.que == QueFilaNotas::Nombre => 0,
            None => {
                llegan = TOPE.min(llegan + 1);
                llegan
            }
        };
    }
    let quedan: HashSet<_> = nuevas.iter().map(&clave).collect();
    let se_va =
        |fila: &FilaNotas| fila.que != QueFilaNotas::Nombre && !quedan.contains(&clave(fila));
    antes.into_iter().filter(se_va).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn filas(ids: &str) -> Vec<FilaNotas> {
        let fila = |c: char| FilaNotas {
            id: c.to_string().into(),
            ..FilaNotas::default()
        };
        ids.chars().map(fila).collect()
    }

    fn ver(filas: &[FilaNotas]) -> String {
        let una = |f: &FilaNotas| match f.entra {
            0 => f.id.to_string(),
            entra => format!("{}{entra}", f.id),
        };
        filas.iter().map(una).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn las_que_llegan_entran_en_orden_y_las_que_se_van_salen_aparte() {
        let pasar = |antes: &[FilaNotas], ids| {
            let mut nuevas = filas(ids);
            let idas = conciliar(antes.to_vec(), &mut nuevas);
            (ver(&nuevas), ver(&idas), nuevas)
        };
        let (ahora, idas, lista) = pasar(&[], "ad");
        assert_eq!((ahora.as_str(), idas.as_str()), ("a d", ""));
        let (ahora, idas, lista) = pasar(&lista, "abcd");
        assert_eq!((ahora.as_str(), idas.as_str()), ("a b1 c2 d", ""));
        let (ahora, idas, _) = pasar(&lista, "ad");
        assert_eq!((ahora.as_str(), idas.as_str()), ("a d", "b1 c2"));
    }
}
