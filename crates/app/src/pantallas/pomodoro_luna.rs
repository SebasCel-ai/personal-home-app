//! La luna de cuadros, que se llena mientras corre el pomodoro.

use crate::{DibujoLuna, OndaLuna};

/// B es la parte clara y R la azul.
const FORMA: [&str; 12] = [
    "....BBB.....",
    "..BBBR......",
    ".BBBRR...R..",
    ".BBRR.......",
    "BBBRR.......",
    "BBBRR.......",
    "BBBRRR......",
    "BBBBRRR...B.",
    ".BBBBRRRRBB.",
    ".BBBBBBBBB..",
    "..BBBBBBB...",
    "....BBB.....",
];
/// La estrella se llena al final.
const ESTRELLA: (usize, usize) = (9, 2);

struct Cuadro {
    fila: usize,
    azul: bool,
    trazo: String,
}

/// En el orden en que se llenan: de abajo arriba y de izquierda a derecha.
fn cuadros() -> Vec<Cuadro> {
    let mut lista = Vec::new();
    let mut ultimo = None;
    for (y, fila) in FORMA.iter().enumerate().rev() {
        for (x, c) in fila.char_indices().filter(|(_, c)| *c != '.') {
            let cuadro = Cuadro {
                fila: y,
                azul: c == 'R',
                trazo: format!("M{} {}h10v10h-10z", x * 12 + 1, y * 12 + 1),
            };
            if (x, y) == ESTRELLA {
                ultimo = Some(cuadro);
            } else {
                lista.push(cuadro);
            }
        }
    }
    lista.extend(ultimo);
    lista
}

/// `avance` va de 0 a 1. Mientras corre, el cuadro que sigue va aparte.
pub fn dibujo(avance: f32) -> DibujoLuna {
    let cuadros = cuadros();
    let llenos = (avance * cuadros.len() as f32 + 1e-4) as usize;
    let mut partes: [String; 5] = Default::default();
    for (i, cuadro) in cuadros.iter().enumerate() {
        let parte = match (i < llenos, cuadro.azul) {
            _ if i == llenos && avance > 0.0 => 2,
            (false, false) => 0,
            (false, true) => 1,
            (true, false) => 3,
            (true, true) => 4,
        };
        partes[parte].push_str(&cuadro.trazo);
    }
    let [apagada, apagada_azul, sigue, clara, azul] = partes.map(Into::into);
    DibujoLuna {
        apagada,
        apagada_azul,
        sigue,
        clara,
        azul,
    }
}

/// La luna llena, fila por fila desde abajo.
pub fn ondas() -> Vec<OndaLuna> {
    let cuadros = cuadros();
    let parte = |fila: usize, azul: bool| {
        let suyos = cuadros.iter().filter(|c| c.fila == fila && c.azul == azul);
        suyos.map(|c| c.trazo.as_str()).collect::<String>()
    };
    let onda = |fila| OndaLuna {
        clara: parte(fila, false).into(),
        azul: parte(fila, true).into(),
    };
    (0..FORMA.len()).rev().map(onda).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuantos(trazo: &str) -> usize {
        trazo.matches('z').count()
    }

    #[test]
    fn se_llena_de_abajo_arriba_y_la_estrella_va_al_final() {
        let total = cuadros().len();
        let nueva = dibujo(0.0);
        assert_eq!(
            cuantos(&nueva.apagada) + cuantos(&nueva.apagada_azul),
            total
        );
        assert!(nueva.sigue.is_empty());

        let media = dibujo(0.5);
        assert_eq!(cuantos(&media.clara) + cuantos(&media.azul), total / 2);
        assert_eq!(cuantos(&media.sigue), 1);

        let casi = dibujo((total as f32 - 0.5) / total as f32);
        assert_eq!(casi.sigue, "M109 25h10v10h-10z");
        let llena = dibujo(1.0);
        assert_eq!(cuantos(&llena.clara) + cuantos(&llena.azul), total);
        assert_eq!(ondas().len(), 12);
        assert_eq!(
            ondas()[0].clara,
            "M49 133h10v10h-10zM61 133h10v10h-10zM73 133h10v10h-10z"
        );
    }
}
