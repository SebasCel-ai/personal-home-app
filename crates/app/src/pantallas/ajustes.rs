use std::{
    cell::RefCell,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
};

use chrono::{Local, NaiveDate, NaiveTime, Timelike};
use directories::UserDirs;
use nucleo::{
    Ajustes, Almacen, Letra, Momento,
    ajustes::{
        Cambio, MAXIMO_INSTAGRAM, Pendiente, SITIO_FIJO,
        reglas::{cubre, dominio_de, repartir},
    },
};
use slint::{ComponentHandle, VecModel};

use super::{
    habitos::{fecha, igualar},
    modelo,
};
use crate::{
    DatosAjustes, PendienteVista, SitioVista, Tema, VentanaPrincipal, contexto::Contexto, rutas,
};

const PASO_CIERRE: i32 = 15;
const ULTIMO_CIERRE: i32 = 24 * 60 - PASO_CIERRE;

/// Las reglas cambiadas en pantalla y sin guardar. Solo guarda lo que se tocó,
/// para no pisar lo que cambie por otro lado, como al empezar un día.
#[derive(Default)]
struct Borrador {
    instagram: Option<u32>,
    cierre: Option<NaiveTime>,
    agregados: Vec<String>,
    quitados: Vec<String>,
}

impl Borrador {
    fn vacio(&self) -> bool {
        self.instagram.is_none()
            && self.cierre.is_none()
            && self.agregados.is_empty()
            && self.quitados.is_empty()
    }

    fn sobre(&self, vigentes: &Ajustes) -> Ajustes {
        let mut pedidos = vigentes.clone();
        pedidos.minutos_instagram = self.instagram.unwrap_or(pedidos.minutos_instagram);
        pedidos.cerrar_desde = self.cierre.unwrap_or(pedidos.cerrar_desde);
        let sitios = &mut pedidos.sitios_bloqueados;
        sitios.retain(|s| !self.quitados.contains(s));
        for sitio in &self.agregados {
            if !sitios.contains(sitio) {
                sitios.push(sitio.clone());
            }
        }
        pedidos
    }
}

/// Lo último leído y el borrador.
struct Estado {
    vigentes: Ajustes,
    pendientes: Vec<Pendiente>,
    borrador: Borrador,
    aviso_sitio: String,
}

pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let estado = Rc::new(RefCell::new(Estado {
        vigentes: Ajustes::default(),
        pendientes: Vec::new(),
        borrador: Borrador::default(),
        aviso_sitio: String::new(),
    }));
    let sitios = Rc::new(VecModel::default());
    let pendientes = Rc::new(VecModel::default());

    let datos = ventana.global::<DatosAjustes>();
    datos.set_letras(modelo(Letra::TODAS.map(|letra| letra.familia().into())));
    datos.set_sitios(sitios.clone().into());
    datos.set_pendientes(pendientes.clone().into());

    let e = estado.clone();
    ctx.al_refrescar(move |ventana, almacen, ahora| {
        let estado = &mut *e.borrow_mut();
        leer(estado, almacen, ahora)?;
        pintar(ventana, estado, ahora.dia, &sitios, &pendientes);
        Ok(())
    });

    conectar_preferencias(ctx, &datos);
    conectar_reglas(ctx, &datos, &estado);
    conectar_copia(ctx, ventana);
}

fn conectar_preferencias(ctx: &Contexto, datos: &DatosAjustes) {
    fn cambiar(ctx: &Contexto, cambio: impl FnOnce(&mut Ajustes)) {
        ctx.cambiar(|almacen, ahora| {
            let mut ajustes = almacen.ajustes_vigentes(ahora.dia)?;
            cambio(&mut ajustes);
            almacen.guardar_ajustes(&ajustes, ahora)
        });
    }

    let c = ctx.clone();
    datos.on_elegir_letra(move |familia| {
        if let Some(letra) = Letra::de_familia(&familia) {
            cambiar(&c, |ajustes| ajustes.letra = letra);
        }
    });
    let c = ctx.clone();
    datos.on_cambiar_enfoque(move |pasos| {
        cambiar(&c, |ajustes| {
            ajustes.minutos_enfoque = sumar(ajustes.minutos_enfoque, pasos * 5, 5, 120);
        });
    });
    let c = ctx.clone();
    datos.on_cambiar_descanso(move |pasos| {
        cambiar(&c, |ajustes| {
            ajustes.minutos_descanso = sumar(ajustes.minutos_descanso, pasos, 1, 60);
        });
    });
}

fn conectar_reglas(ctx: &Contexto, datos: &DatosAjustes, estado: &Rc<RefCell<Estado>>) {
    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_cambiar_instagram(move |pasos| {
        {
            let estado = &mut *e.borrow_mut();
            let vigente = estado.vigentes.minutos_instagram;
            let actual = estado.borrador.instagram.unwrap_or(vigente);
            let nuevo = sumar(actual, pasos * 5, 0, MAXIMO_INSTAGRAM);
            estado.borrador.instagram = (nuevo != vigente).then_some(nuevo);
        }
        c.refrescar();
    });

    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_cambiar_cierre(move |pasos| {
        {
            let estado = &mut *e.borrow_mut();
            let vigente = estado.vigentes.cerrar_desde;
            let actual = estado.borrador.cierre.unwrap_or(vigente);
            let nuevo = mover_hora(actual, pasos);
            estado.borrador.cierre = (nuevo != vigente).then_some(nuevo);
        }
        c.refrescar();
    });

    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_agregar_sitio(move |texto| {
        let (agregado, cancelar) = agregar_sitio(&mut e.borrow_mut(), &texto);
        match cancelar {
            Some(id) => {
                c.cambiar(|almacen, ahora| almacen.cancelar_pendiente(id, ahora));
            }
            None => c.refrescar(),
        }
        agregado
    });

    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_alternar_sitio(move |dominio| {
        {
            let borrador = &mut e.borrow_mut().borrador;
            let dominio = dominio.to_string();
            if borrador.agregados.contains(&dominio) {
                borrador.agregados.retain(|s| *s != dominio);
            } else if borrador.quitados.contains(&dominio) {
                borrador.quitados.retain(|s| *s != dominio);
            } else {
                borrador.quitados.push(dominio);
            }
        }
        c.refrescar();
    });

    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_guardar_reglas(move || {
        c.cambiar(|almacen, ahora| {
            let vigentes = almacen.ajustes_vigentes(ahora.dia)?;
            let pedidos = e.borrow().borrador.sobre(&vigentes);
            almacen.guardar_ajustes(&pedidos, ahora)?;
            e.borrow_mut().borrador = Borrador::default();
            Ok(())
        });
    });

    let (c, e) = (ctx.clone(), estado.clone());
    datos.on_descartar_reglas(move || {
        {
            let mut estado = e.borrow_mut();
            estado.borrador = Borrador::default();
            estado.aviso_sitio.clear();
        }
        c.refrescar();
    });

    let c = ctx.clone();
    datos.on_cancelar(move |id| {
        if let Ok(id) = id.parse() {
            c.cambiar(|almacen, ahora| almacen.cancelar_pendiente(id, ahora));
        }
    });
}

/// Suma el sitio al borrador. Si estaba por quitarse, devuelve el pendiente que
/// hay que cancelar para conservarlo.
fn agregar_sitio(estado: &mut Estado, texto: &str) -> (bool, Option<nucleo::Id>) {
    estado.aviso_sitio.clear();
    let Some(dominio) = dominio_de(texto) else {
        estado.aviso_sitio = "Escribe un sitio como ejemplo.com.".into();
        return (false, None);
    };
    let borrador = &mut estado.borrador;
    if borrador.quitados.contains(&dominio) {
        borrador.quitados.retain(|s| *s != dominio);
        return (true, None);
    }
    let quitar = Cambio::QuitarBloqueado(dominio.clone());
    if let Some(pendiente) = estado.pendientes.iter().find(|p| p.cambio == quitar) {
        return (true, Some(pendiente.id));
    }
    // Lo que está por quitarse no cuenta: mañana dejaría de cubrirlo.
    let mut sitios = borrador.sobre(&estado.vigentes).sitios_bloqueados;
    sitios.retain(|s| {
        let quitar = Cambio::QuitarBloqueado(s.clone());
        !estado.pendientes.iter().any(|p| p.cambio == quitar)
    });
    if cubre(&sitios, &dominio) {
        estado.aviso_sitio = format!("{dominio} ya está bloqueado.");
    } else {
        borrador.agregados.push(dominio);
    }
    (true, None)
}

fn conectar_copia(ctx: &Contexto, ventana: &VentanaPrincipal) {
    let datos = ventana.global::<DatosAjustes>();
    match rutas::base_de_datos() {
        Ok(ruta) => datos.set_ruta(ruta.display().to_string().into()),
        Err(error) => ctx.mostrar_error(error),
    }
    if let Some(carpetas) = UserDirs::new() {
        let documentos = carpetas
            .document_dir()
            .unwrap_or_else(|| carpetas.home_dir());
        let carpeta = documentos.join("Quiet Home");
        datos.set_carpeta(carpeta.display().to_string().into());
    }

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_guardar_copia(move || {
        let Some(ventana) = v.upgrade() else { return };
        let datos = ventana.global::<DatosAjustes>();
        datos.set_copia("".into());
        let destino = match destino_de_copia(datos.get_carpeta().trim()) {
            Ok(destino) => destino,
            Err(error) => {
                return c.mostrar_error(format!("No se pudo usar esa carpeta: {error}"));
            }
        };
        if c.cambiar(|almacen, _| almacen.copiar_en(&destino))
            .is_some()
        {
            datos.set_copia(format!("Copia guardada en {}", destino.display()).into());
        }
    });

    let c = ctx.clone();
    let v = ventana.as_weak();
    datos.on_abrir_carpeta(move || {
        let Some(ventana) = v.upgrade() else { return };
        let carpeta = ventana.global::<DatosAjustes>().get_carpeta();
        if let Err(error) = Command::new("explorer").arg(carpeta.trim()).spawn() {
            c.mostrar_error(error);
        }
    });
}

/// Crea la carpeta si falta y propone un archivo con la fecha y la hora.
fn destino_de_copia(carpeta: &str) -> io::Result<PathBuf> {
    let carpeta = Path::new(carpeta);
    if !carpeta.is_absolute() {
        return Err(io::Error::other(
            "escribe la ruta completa, como C:\\Copias.",
        ));
    }
    fs::create_dir_all(carpeta)?;
    let nombre = Local::now().format("quiet-home-%Y-%m-%d-%H%M%S.db");
    Ok(carpeta.join(nombre.to_string()))
}

fn leer(estado: &mut Estado, almacen: &mut Almacen, ahora: &Momento) -> nucleo::Resultado<()> {
    almacen.anotar_dia_visto(ahora)?;
    estado.vigentes = almacen.ajustes_vigentes(ahora.dia)?;
    estado.pendientes = almacen.ajustes_pendientes(ahora.dia)?;
    Ok(())
}

fn pintar(
    ventana: &VentanaPrincipal,
    estado: &Estado,
    hoy: NaiveDate,
    sitios: &VecModel<SitioVista>,
    pendientes: &VecModel<PendienteVista>,
) {
    let Estado {
        vigentes, borrador, ..
    } = estado;
    let letra = vigentes.letra.familia();
    ventana.global::<Tema>().set_letra(letra.into());

    let pedidos = borrador.sobre(vigentes);
    let (_, despues) = repartir(vigentes, &pedidos);
    let nota = |cambia: bool, afloja: bool| match (cambia, afloja) {
        (false, _) => "",
        (true, true) => "Desde mañana",
        (true, false) => "Al guardar",
    };

    let datos = ventana.global::<DatosAjustes>();
    datos.set_letra(letra.into());
    datos.set_enfoque(minutos(vigentes.minutos_enfoque).into());
    datos.set_descanso(minutos(vigentes.minutos_descanso).into());
    datos.set_cierre(pedidos.cerrar_desde.format("%H:%M").to_string().into());
    let afloja = pedidos.cerrar_desde < vigentes.cerrar_desde;
    datos.set_nota_cierre(nota(borrador.cierre.is_some(), afloja).into());
    datos.set_instagram(minutos(pedidos.minutos_instagram).into());
    let afloja = pedidos.minutos_instagram > vigentes.minutos_instagram;
    datos.set_nota_instagram(nota(borrador.instagram.is_some(), afloja).into());
    datos.set_tras_cierre(vigentes.sitios_tras_cierre.join(", ").into());
    datos.set_aviso_sitio(estado.aviso_sitio.as_str().into());
    datos.set_hay_borrador(!borrador.vacio());

    let actuales = vigentes.sitios_bloqueados.iter().map(|sitio| {
        let quitar = Cambio::QuitarBloqueado(sitio.clone());
        let espera = estado.pendientes.iter().find(|p| p.cambio == quitar);
        let quitado = borrador.quitados.contains(sitio);
        let (nota, accion) = match espera {
            Some(pendiente) => (format!("Se quita {}", desde(pendiente.desde, hoy)), ""),
            None if quitado && despues.contains(&quitar) => {
                ("Se quita desde mañana".into(), "Conservar")
            }
            None if quitado => ("Se quita al guardar".into(), "Conservar"),
            None if sitio == SITIO_FIJO => (String::new(), ""),
            None => (String::new(), "Quitar"),
        };
        SitioVista {
            dominio: sitio.as_str().into(),
            nota: nota.into(),
            accion: accion.into(),
            quitado: quitado || espera.is_some(),
        }
    });
    let nuevos = borrador.agregados.iter().map(|sitio| SitioVista {
        dominio: sitio.as_str().into(),
        nota: "Se bloquea al guardar".into(),
        accion: "Quitar".into(),
        quitado: false,
    });
    igualar(sitios, actuales.chain(nuevos));

    let vistas = estado.pendientes.iter().map(|pendiente| {
        let texto = match &pendiente.cambio {
            Cambio::MinutosInstagram(total) => format!("Instagram: {}", minutos(*total)),
            Cambio::CerrarDesde(hora) => {
                format!("Cerrar el día desde las {}", hora.format("%H:%M"))
            }
            Cambio::QuitarBloqueado(sitio) => format!("Quitar {sitio}"),
            Cambio::QuitarTrasCierre(sitio) => format!("Quitar {sitio} hasta cerrar"),
        };
        let desde = desde(pendiente.desde, hoy);
        PendienteVista {
            id: pendiente.id.to_string().into(),
            texto: texto.into(),
            desde: desde.replacen('d', "D", 1).into(),
        }
    });
    igualar(pendientes, vistas);
}

/// "desde mañana" o, si el reloj se atrasó, la fecha.
fn desde(dia: NaiveDate, hoy: NaiveDate) -> String {
    if hoy.succ_opt() == Some(dia) {
        "desde mañana".into()
    } else {
        format!("desde el {}", fecha(dia))
    }
}

fn minutos(total: u32) -> String {
    format!("{total} min")
}

fn sumar(valor: u32, cambio: i32, minimo: u32, maximo: u32) -> u32 {
    valor.saturating_add_signed(cambio).clamp(minimo, maximo)
}

fn mover_hora(hora: NaiveTime, pasos: i32) -> NaiveTime {
    let actual = (hora.hour() * 60 + hora.minute()) as i32;
    let total = (actual + pasos * PASO_CIERRE).clamp(0, ULTIMO_CIERRE) as u32;
    NaiveTime::from_hms_opt(total / 60, total % 60, 0).unwrap_or(hora)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn estado() -> Estado {
        Estado {
            vigentes: Ajustes::default(),
            pendientes: Vec::new(),
            borrador: Borrador::default(),
            aviso_sitio: String::new(),
        }
    }

    #[test]
    fn pegar_una_direccion_agrega_su_dominio_una_sola_vez() {
        let mut e = estado();
        assert_eq!(agregar_sitio(&mut e, "https://www.x.com/a"), (true, None));
        assert_eq!(e.borrador.agregados, ["x.com"]);
        agregar_sitio(&mut e, "m.x.com");
        assert_eq!(e.borrador.agregados, ["x.com"]);
        assert!(e.aviso_sitio.contains("ya está bloqueado"));
        assert_eq!(agregar_sitio(&mut e, "hola"), (false, None));
    }

    #[test]
    fn el_borrador_solo_cambia_lo_que_se_toco() {
        let mut e = estado();
        e.borrador.quitados.push("youtube.com".into());
        let otros = Ajustes {
            minutos_instagram: 5,
            ..Ajustes::default()
        };
        let pedidos = e.borrador.sobre(&otros);
        assert_eq!(pedidos.minutos_instagram, 5);
        assert_eq!(pedidos.sitios_bloqueados, ["tiktok.com"]);
    }

    #[test]
    fn la_hora_no_da_la_vuelta() {
        let hora = |texto: &str| texto.parse::<NaiveTime>().unwrap();
        assert_eq!(mover_hora(hora("21:00:00"), -1), hora("20:45:00"));
        assert_eq!(mover_hora(hora("23:45:00"), 1), hora("23:45:00"));
        assert_eq!(mover_hora(hora("00:00:00"), -1), hora("00:00:00"));
    }
}
