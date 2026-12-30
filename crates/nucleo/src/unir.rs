//! Une dos ediciones hechas sobre un mismo texto, línea por línea.

use std::ops::Range;

/// Tablas más grandes tardarían: solo se compara el comienzo y el final.
const MUCHO: usize = 4_000_000;

/// `una` y `otra` salieron de `base`. Se quedan las dos; si tocaron lo mismo,
/// gana `una`.
pub(crate) fn unir(base: &str, una: &str, otra: &str) -> String {
    let [base, una, otra] = [base, una, otra].map(|t| t.split('\n').collect::<Vec<_>>());
    let (en_una, en_otra) = (parejas(&base, &una), parejas(&base, &otra));
    let mut unidas: Vec<String> = Vec::new();
    let (mut b, mut u, mut o) = (0, 0, 0);
    for fin in 0..=base.len() {
        let (hasta_u, hasta_o) = if fin == base.len() {
            (una.len(), otra.len())
        } else if let (Some(u), Some(o)) = (en_una[fin], en_otra[fin]) {
            (u, o)
        } else {
            continue;
        };
        tramo(
            &base[b..fin],
            &una[u..hasta_u],
            &otra[o..hasta_o],
            &mut unidas,
        );
        if fin < base.len() {
            unidas.push(base[fin].to_owned());
        }
        (b, u, o) = (fin + 1, hasta_u + 1, hasta_o + 1);
    }
    unidas.join("\n")
}

/// Lo que hay entre dos líneas que no cambiaron.
fn tramo(base: &[&str], una: &[&str], otra: &[&str], unidas: &mut Vec<String>) {
    let elegido = if una == base { otra } else { una };
    if una != base && otra != base && una.len() == base.len() && otra.len() == base.len() {
        let lineas = base.iter().zip(una).zip(otra);
        unidas.extend(lineas.map(|((base, una), otra)| unir_linea(base, una, otra)));
    } else {
        unidas.extend(elegido.iter().map(|linea| (*linea).to_owned()));
    }
}

fn unir_linea(base: &str, una: &str, otra: &str) -> String {
    if otra == base {
        return una.to_owned();
    }
    let [base, una, otra] = [base, una, otra].map(|t| t.chars().collect::<Vec<_>>());
    let (de_una, de_otra) = (cambio(&base, &una), cambio(&base, &otra));
    let (primero, segundo) = if de_una.0.end <= de_otra.0.start {
        (de_una, de_otra)
    } else if de_otra.0.end <= de_una.0.start {
        (de_otra, de_una)
    } else {
        return una.iter().collect();
    };
    let partes = [
        &base[..primero.0.start],
        primero.1,
        &base[primero.0.end..segundo.0.start],
        segundo.1,
        &base[segundo.0.end..],
    ];
    partes.concat().iter().collect()
}

/// Qué parte de `base` cambió y por qué.
fn cambio<'a, T: PartialEq>(base: &[T], nueva: &'a [T]) -> (Range<usize>, &'a [T]) {
    let (inicio, final_) = puntas(base, nueva);
    (
        inicio..base.len() - final_,
        &nueva[inicio..nueva.len() - final_],
    )
}

/// Cuánto tienen igual al comienzo y al final.
fn puntas<T: PartialEq>(una: &[T], otra: &[T]) -> (usize, usize) {
    let inicio = una.iter().zip(otra).take_while(|(a, b)| a == b).count();
    let resto = una[inicio..].iter().rev().zip(otra[inicio..].iter().rev());
    (inicio, resto.take_while(|(a, b)| a == b).count())
}

/// Para cada línea de `base`, dónde quedó en `nueva`, sin cambiar el orden.
fn parejas(base: &[&str], nueva: &[&str]) -> Vec<Option<usize>> {
    let (inicio, final_) = puntas(base, nueva);
    let mut parejas = vec![None; base.len()];
    for (i, pareja) in parejas.iter_mut().enumerate() {
        let desde_el_final = base.len() - i;
        if i < inicio {
            *pareja = Some(i);
        } else if desde_el_final <= final_ {
            *pareja = Some(nueva.len() - desde_el_final);
        }
    }
    let base = &base[inicio..base.len() - final_];
    let nueva = &nueva[inicio..nueva.len() - final_];
    let ancho = nueva.len() + 1;
    if base.len().saturating_mul(nueva.len()) > MUCHO {
        return parejas;
    }
    // Cuántas parejas caben desde cada par de líneas hasta el final.
    let mut caben = vec![0_u32; (base.len() + 1) * ancho];
    for i in (0..base.len()).rev() {
        for j in (0..nueva.len()).rev() {
            caben[i * ancho + j] = if base[i] == nueva[j] {
                caben[(i + 1) * ancho + j + 1] + 1
            } else {
                caben[(i + 1) * ancho + j].max(caben[i * ancho + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < base.len() && j < nueva.len() {
        if base[i] == nueva[j] {
            parejas[inicio + i] = Some(inicio + j);
            (i, j) = (i + 1, j + 1);
        } else if caben[(i + 1) * ancho + j] >= caben[i * ancho + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    parejas
}

#[cfg(test)]
mod pruebas {
    use super::unir;

    #[test]
    fn se_quedan_las_dos_ediciones() {
        // Lo escrito antes y después de la línea que vuelve.
        assert_eq!(unir("a\nb\nc", "a1\nb\nc1", "a\nB\nc"), "a1\nB\nc1");
        // Vuelve una línea que se había quitado.
        assert_eq!(
            unir("a\nc", "nueva\na\nc\nfin", "a\nb\nc"),
            "nueva\na\nb\nc\nfin"
        );
        // En la misma línea: se escribe el nombre y se desmarca la casilla.
        assert_eq!(
            unir("- [x] pan", "- [x] pan y leche", "- [ ] pan"),
            "- [ ] pan y leche"
        );
    }

    #[test]
    fn si_chocan_gana_lo_escrito() {
        assert_eq!(
            unir("a\nb\nc", "a\nescrito\nc", "a\nviejo\nc"),
            "a\nescrito\nc"
        );
        assert_eq!(unir("a\nb", "a\nb1\nb2", "a\nviejo"), "a\nb1\nb2");
        assert_eq!(unir("", "escrito", ""), "escrito");
        assert_eq!(unir("b", "b", "viejo"), "viejo");
    }
}
