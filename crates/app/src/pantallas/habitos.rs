use std::{cell::Cell, rc::Rc};

use chrono::{Datelike, Days, NaiveDate, Weekday};
use nucleo::{Almacen, DiasSemana, Habito, Id, Momento, habitos::EstadoDia};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::modelo;
use crate::{
    ArchivadoVista, DatosHabitos, DiaVista, EstadoPunto, HabitoVista, VentanaPrincipal,
    contexto::Contexto,
};

/// Los días que se ven, con hoy al final: 12 semanas.
const DIAS: u64 = 84;
const SEMANA: [(Weekday, &str); 7] = [
    (Weekday::Mon, "lunes"),
    (Weekday::Tue, "martes"),
    (Weekday::Wed, "miércoles"),
    (Weekday::Thu, "jueves"),
    (Weekday::Fri, "viernes"),
    (Weekday::Sat, "sábado"),
    (Weekday::Sun, "domingo"),
];
const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let habitos = Rc::new(VecModel::default());
    let archivados = Rc::new(VecModel::default());
    // El día que se ve como hoy. Tras la medianoche, un clic sigue valiendo para
    // el día que la persona tenía delante.
    let hoy = Rc::new(Cell::new(NaiveDate::default()));
    let datos = ventana.global::<DatosHabitos>();
    datos.set_habitos(habitos.clone().into());
    datos.set_archivados(archivados.clone().into());
    let h = hoy.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        h.set(ahora.dia);
        refrescar(ventana, almacen, ahora, &habitos, &archivados)
    });

    let c = ctx.clone();
    datos.on_marcar(move |id, posicion| {
        let (Ok(id), Ok(posicion)) = (id.parse::<Id>(), u64::try_from(posicion)) else {
            return;
        };
        c.cambiar(|almacen, ahora| {
            let dia = primer_dia(hoy.get()) + Days::new(posicion);
            let habitos = almacen.habitos()?;
            let cumplido = habitos.iter().any(|h| h.id == id && h.cumplido(dia));
            almacen.marcar_habito(id, dia, !cumplido, ahora)
        });
    });

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_editar(move |id| {
        let Some(ventana) = v.upgrade() else { return };
        let (nombre, dias) = if id == "nuevo" {
            (String::new(), DiasSemana::TODOS)
        } else {
            let buscar = |almacen: &mut Almacen, _: &Momento| {
                let habitos = almacen.habitos()?;
                let habito = habitos.into_iter().find(|h| h.id.to_string() == *id);
                habito.ok_or(nucleo::Error::NoExiste)
            };
            let Some(habito) = c.cambiar(buscar) else {
                return;
            };
            (habito.nombre, habito.dias)
        };
        let datos = ventana.global::<DatosHabitos>();
        datos.set_nombre(nombre.into());
        datos.set_dias_elegidos(modelo(SEMANA.map(|(dia, _)| dias.incluye(dia))));
        datos.set_borrando("".into());
        datos.set_editando(id);
    });

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_guardar(move || {
        let Some(ventana) = v.upgrade() else { return };
        let datos = ventana.global::<DatosHabitos>();
        let elegidos = datos.get_dias_elegidos();
        let dias: Vec<Weekday> = SEMANA
            .iter()
            .zip(elegidos.iter())
            .filter_map(|((dia, _), elegido)| elegido.then_some(*dia))
            .collect();
        let (nombre, dias) = (datos.get_nombre(), DiasSemana::de(&dias));
        let id = datos.get_editando().parse::<Id>();
        let guardado = c.cambiar(|almacen, ahora| match id {
            Ok(id) => almacen.editar_habito(id, &nombre, dias, ahora),
            Err(_) => almacen.crear_habito(&nombre, dias, ahora).map(|_| ()),
        });
        if guardado.is_some() {
            datos.invoke_cerrar();
        }
    });

    let c = ctx.clone();
    datos.on_mover(move |id, pasos| {
        let Ok(id) = id.parse::<Id>() else { return };
        c.cambiar(|almacen, ahora| {
            let habitos = almacen.habitos()?;
            let actual = habitos.iter().position(|h| h.id == id);
            let actual = actual.ok_or(nucleo::Error::NoExiste)?;
            let destino = actual.saturating_add_signed(pasos as isize);
            almacen.mover_habito(id, destino, ahora)
        });
    });

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_archivar(move |id, archivado| {
        let Ok(id) = id.parse::<Id>() else { return };
        let hecho = c.cambiar(|almacen, ahora| almacen.archivar_habito(id, archivado, ahora));
        if let (Some(()), true, Some(ventana)) = (hecho, archivado, v.upgrade()) {
            ventana.global::<DatosHabitos>().invoke_cerrar();
        }
    });

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_borrar(move |id| {
        let (Ok(habito), Some(ventana)) = (id.parse::<Id>(), v.upgrade()) else {
            return;
        };
        let borrado = c.cambiar(|almacen, ahora| almacen.borrar_habito(habito, ahora));
        if borrado.is_some() {
            let datos = ventana.global::<DatosHabitos>();
            datos.set_borrando("".into());
            if datos.get_editando() == id {
                datos.invoke_cerrar();
            }
        }
    });
}

fn refrescar(
    ventana: &VentanaPrincipal,
    almacen: &mut Almacen,
    ahora: &Momento,
    filas: &VecModel<HabitoVista>,
    archivados: &VecModel<ArchivadoVista>,
) -> nucleo::Resultado<()> {
    let hoy = ahora.dia;
    let datos = ventana.global::<DatosHabitos>();

    let habitos = almacen.habitos()?;
    let pendiente = habitos
        .iter()
        .position(|h| h.estado(hoy, hoy) == EstadoDia::Pendiente);
    let siguiente = pendiente.map(|i| &habitos[i]);
    datos.set_siguiente(siguiente.map_or(String::new(), |h| h.id.to_string()).into());
    datos.set_nombre_siguiente(siguiente.map_or("", |h| &h.nombre).into());
    let vistas = habitos.iter().enumerate().map(|(i, habito)| {
        // Cada fila conserva su modelo de días para no perder el foco.
        let dias = filas
            .row_data(i)
            .map_or_else(|| modelo([]), |fila| fila.dias);
        if let Some(modelo) = dias.as_any().downcast_ref::<VecModel<DiaVista>>() {
            igualar(modelo, dias_vista(habito, hoy));
        }
        vista(habito, hoy, pendiente == Some(i), dias)
    });
    igualar(filas, vistas.collect::<Vec<_>>());

    let vistas = almacen.habitos_archivados()?.into_iter();
    igualar(
        archivados,
        vistas.map(|h| ArchivadoVista {
            id: h.id.to_string().into(),
            nombre: h.nombre.into(),
        }),
    );
    Ok(())
}

/// El primero de los días que se ven.
fn primer_dia(hoy: NaiveDate) -> NaiveDate {
    hoy - Days::new(DIAS - 1)
}

fn vista(habito: &Habito, hoy: NaiveDate, ahora: bool, dias: ModelRc<DiaVista>) -> HabitoVista {
    HabitoVista {
        id: habito.id.to_string().into(),
        nombre: habito.nombre.as_str().into(),
        cuando: cuando(habito.dias).into(),
        toca_hoy: habito.toca(hoy),
        cumplido: habito.cumplido(hoy),
        ahora,
        dias,
    }
}

fn dias_vista(habito: &Habito, hoy: NaiveDate) -> impl Iterator<Item = DiaVista> {
    let dias = primer_dia(hoy).iter_days().take(DIAS as usize);
    dias.map(move |dia| {
        let (estado, texto) = match habito.estado(dia, hoy) {
            EstadoDia::Cumplido => (EstadoPunto::Cumplido, "cumplido"),
            EstadoDia::NoCumplido => (EstadoPunto::NoCumplido, "no cumplido"),
            EstadoDia::NoTocaba if dia == hoy => (EstadoPunto::NoTocaba, "no toca"),
            EstadoDia::NoTocaba => (EstadoPunto::NoTocaba, "no tocaba"),
            EstadoDia::Pendiente | EstadoDia::Futuro => (EstadoPunto::Pendiente, "pendiente"),
        };
        let fecha = if dia == hoy {
            format!("Hoy, {}", fecha(dia))
        } else {
            con_mayuscula(&fecha(dia))
        };
        DiaVista {
            estado,
            detalle: format!("{fecha}: {texto}").into(),
        }
    })
}

/// Como "martes 3 de marzo".
pub(super) fn fecha(dia: NaiveDate) -> String {
    let (_, semana) = SEMANA[dia.weekday().num_days_from_monday() as usize];
    format!("{semana} {} de {}", dia.day(), MESES[dia.month0() as usize])
}

fn con_mayuscula(texto: &str) -> String {
    let mut letras = texto.chars();
    let primera = letras.next().into_iter().flat_map(char::to_uppercase);
    primera.chain(letras).collect()
}

/// Como "Lunes, miércoles y viernes".
fn cuando(dias: DiasSemana) -> String {
    if dias == DiasSemana::TODOS {
        return "Todos los días".into();
    }
    let nombres: Vec<_> = SEMANA
        .iter()
        .filter(|(dia, _)| dias.incluye(*dia))
        .map(|(_, nombre)| *nombre)
        .collect();
    con_mayuscula(&match nombres.as_slice() {
        [varios @ .., ultimo] if !varios.is_empty() => {
            format!("{} y {ultimo}", varios.join(", "))
        }
        otros => otros.concat(),
    })
}

/// Deja el modelo con estas filas tocando solo lo que cambió. Reemplazarlo
/// entero crearía de nuevo los elementos y se perdería el foco del teclado.
pub(super) fn igualar<T: Clone + PartialEq + 'static>(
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

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(texto: &str) -> NaiveDate {
        texto.parse().unwrap()
    }

    #[test]
    fn la_cuadricula_termina_hoy() {
        let hoy = dia("2026-03-10");
        assert_eq!(primer_dia(hoy).iter_days().nth(83), Some(hoy));
    }

    #[test]
    fn los_dias_se_dicen_en_palabras() {
        use Weekday::*;
        assert_eq!(cuando(DiasSemana::TODOS), "Todos los días");
        assert_eq!(cuando(DiasSemana::de(&[Sat])), "Sábado");
        let tres = DiasSemana::de(&[Fri, Mon, Wed]);
        assert_eq!(cuando(tres), "Lunes, miércoles y viernes");
        assert_eq!(fecha(dia("2026-03-10")), "martes 10 de marzo");
    }
}
