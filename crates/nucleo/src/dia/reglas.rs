//! Regla pura del cierre del día.

use chrono::NaiveTime;

/// `cumplidas` lleva un valor por cada tarea del compromiso. Sin compromiso
/// solo vale la hora.
pub fn puede_cerrar(
    ya_cerrado: bool,
    cumplidas: &[bool],
    hora: NaiveTime,
    cerrar_desde: NaiveTime,
) -> bool {
    let todo_cumplido = !cumplidas.is_empty() && cumplidas.iter().all(|cumplida| *cumplida);
    !ya_cerrado && (todo_cumplido || hora >= cerrar_desde)
}
