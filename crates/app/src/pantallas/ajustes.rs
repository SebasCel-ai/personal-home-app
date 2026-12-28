use nucleo::{Almacen, Letra, Momento};
use slint::ComponentHandle;

use super::modelo;
use crate::{DatosAjustes, FilaAjuste, Tema, VentanaPrincipal, contexto::Contexto};

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    ctx.al_refrescar(refrescar);
    let datos = ventana.global::<DatosAjustes>();
    datos.set_letras(modelo(Letra::TODAS.map(|letra| letra.familia().into())));

    let c = ctx.clone();
    datos.on_elegir_letra(move |familia| {
        let Some(letra) = Letra::de_familia(&familia) else {
            return;
        };
        c.cambiar(|almacen, ahora| {
            let mut ajustes = almacen.ajustes()?;
            ajustes.letra = letra;
            almacen.guardar_ajustes(&ajustes, ahora)
        });
    });
}

fn refrescar(
    ventana: &VentanaPrincipal,
    almacen: &mut Almacen,
    _ahora: &Momento,
) -> nucleo::Resultado<()> {
    let ajustes = almacen.ajustes()?;
    let letra = ajustes.letra.familia();
    ventana.global::<Tema>().set_letra(letra.into());

    let filas = [
        ("Enfoque", format!("{} minutos", ajustes.minutos_enfoque)),
        ("Descanso", format!("{} minutos", ajustes.minutos_descanso)),
        (
            "Cerrar el día desde",
            ajustes.cerrar_desde.format("%H:%M").to_string(),
        ),
        (
            "Instagram al cerrar",
            format!("{} minutos", ajustes.minutos_instagram),
        ),
        ("Siempre bloqueados", ajustes.sitios_bloqueados.join(", ")),
        (
            "Bloqueados hasta cerrar",
            ajustes.sitios_tras_cierre.join(", "),
        ),
    ];
    let datos = ventana.global::<DatosAjustes>();
    datos.set_letra(letra.into());
    datos.set_filas(modelo(filas.map(|(nombre, valor)| FilaAjuste {
        nombre: nombre.into(),
        valor: valor.into(),
    })));
    Ok(())
}
