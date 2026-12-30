use slint::{Model, VecModel};

/// Deja el modelo con estas filas tocando solo lo que cambió. Reemplazarlo
/// entero crearía de nuevo los elementos: se perdería el foco del teclado y
/// nada se podría animar desde su lugar.
pub fn igualar<T: Clone + PartialEq + 'static>(
    modelo: &VecModel<T>,
    filas: impl IntoIterator<Item = T>,
) {
    let mut total = 0;
    for fila in filas {
        match modelo.row_data(total) {
            Some(actual) if actual == fila => {}
            Some(_) => modelo.set_row_data(total, fila),
            None => modelo.push(fila),
        }
        total += 1;
    }
    while modelo.row_count() > total {
        modelo.remove(modelo.row_count() - 1);
    }
}
