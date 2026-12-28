//! Crea una base con datos de ejemplo en la ruta de QUIET_HOME_DB. Se niega a
//! tocar un archivo que ya existe.

use std::{error::Error, path::PathBuf};

use chrono::{Datelike, Days, Local, Weekday};
use nucleo::{Almacen, Columna, DetallesTarea, DiasSemana, Momento};

fn main() -> Result<(), Box<dyn Error>> {
    let ruta = std::env::var_os("QUIET_HOME_DB").ok_or("Define QUIET_HOME_DB con una ruta.")?;
    let ruta = PathBuf::from(ruta);
    if ruta.exists() {
        return Err(format!("{} ya existe.", ruta.display()).into());
    }
    let mut almacen = Almacen::abrir(&ruta)?;
    let ahora = Momento::ahora();
    for (titulo, columna) in [
        ("Escribir el informe de lectura", Columna::Curso),
        ("Llamar al dentista", Columna::Hoy),
        ("Comprar pintura", Columna::Bandeja),
        ("Ordenar las fotos", Columna::Bandeja),
        ("Pagar el agua", Columna::Hecho),
    ] {
        let tarea = almacen.crear_tarea(DetallesTarea::con_titulo(titulo), &ahora)?;
        almacen.mover_tarea(tarea.id, columna, None, &ahora)?;
    }
    // Los hábitos empiezan 10 semanas atrás, con algunos días sin cumplir.
    let inicio = Momento::desde(Local::now() - Days::new(70));
    let agua = almacen.crear_habito("Tomar agua al despertar", DiasSemana::TODOS, &inicio)?;
    let entre_semana = DiasSemana::de(&[Weekday::Mon, Weekday::Wed, Weekday::Fri]);
    let caminar = almacen.crear_habito("Caminar 20 minutos", entre_semana, &inicio)?;
    almacen.crear_habito("Leer antes de dormir", DiasSemana::TODOS, &ahora)?;
    for (i, dia) in inicio.dia.iter_days().take(70).enumerate() {
        if i % 6 != 2 {
            almacen.marcar_habito(agua, dia, true, &ahora)?;
        }
        if entre_semana.incluye(dia.weekday()) && i % 5 != 0 {
            almacen.marcar_habito(caminar, dia, true, &ahora)?;
        }
    }
    almacen.marcar_habito(agua, ahora.dia, true, &ahora)?;
    almacen.crear_nota(
        "Ideas para la sala",
        "Casa",
        "# Sala\n\nUna pared clara.",
        &ahora,
    )?;
    almacen.crear_nota("Lecturas", "", "Lista de libros.", &ahora)?;
    println!("Listo: {}", ruta.display());
    Ok(())
}
