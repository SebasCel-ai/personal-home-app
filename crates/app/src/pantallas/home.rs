use nucleo::Elemento;
use slint::ComponentHandle;

use crate::{
    DatosHome, VentanaPrincipal,
    contexto::Contexto,
    formato,
    papeles::{self, Papel, Papeles},
};

pub fn conectar(ctx: &Contexto, _ventana: &VentanaPrincipal, papeles: &Papeles) {
    let (c, papeles) = (ctx.clone(), papeles.clone());
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        let datos = ventana.global::<DatosHome>();
        datos.set_dia(formato::largo(ahora.dia).into());
        datos.set_reloj(formato::hora(ahora.hora).into());
        let en_proceso = almacen.en_proceso(ahora)?;
        if let Some(una) = c.elegida(&en_proceso)
            && !una.es_rutina
        {
            papeles.poner(papeles::HOME, papel(&almacen.elemento(una.id)?));
        }
        Ok(())
    });
}

fn papel(tarea: &Elemento) -> Papel<'_> {
    Papel {
        id: tarea.id,
        es_rutina: false,
        texto: &tarea.texto,
        sin_casillas: tarea.padre.is_none(),
        tamano: 14.0,
    }
}
