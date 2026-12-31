//! Tomar una tarea, llevarla y dejarla en otra parte.

use super::*;

impl Tablero {
    /// `en` y `raton`, en la ventana.
    pub(super) fn tomar(&self, clave: &str, en: Caja, raton: (f32, f32)) {
        let i = &*self.0;
        let numero = clave.split(['@', '~']).next().unwrap_or_default();
        let Ok(id) = numero.parse::<Id>() else { return };
        let hoy = i.datos.borrow().as_ref().map(|d| d.hoy);
        let Some(hoy) = hoy else { return };
        let columna = clave.split_once('@').and_then(|(_, dia)| dia.parse().ok());
        let desde = columna.unwrap_or_else(|| {
            let plano = i.plano.borrow();
            let barra = plano.barras.get(clave).map(|(desde, hasta)| {
                let parte = (raton.0 - en.x) / en.ancho.max(1.0);
                plano::dia_de_barra(*desde, *hasta, parte)
            });
            let tramo = plano.tarjetas.iter().find(|(suyo, ..)| *suyo == id);
            let de_columna = tramo.and_then(|(_, n, _)| match plano.tramos[*n].sitio {
                Sitio::Dia(dia) => Some(dia),
                _ => None,
            });
            barra.or(de_columna).unwrap_or(hoy)
        });
        let zona = i.zona.get();
        let (x, y) = (en.x - zona.x, en.y - zona.y);
        let tarjeta = i.tarjetas.iter().find(|t| t.id == clave);
        let en_dias = i.tareas.iter().flat_map(|dia| dia.iter());
        let barra = i.barras.iter().chain(en_dias).find(|b| b.clave == clave);
        self.ver_fantasma(Some(FantasmaTareas {
            x,
            y,
            ancho: en.ancho,
            alto: en.alto,
            es_tarjeta: tarjeta.is_some(),
            tarjeta: tarjeta.unwrap_or_default(),
            barra: barra.unwrap_or_default(),
        }));
        i.lleva.replace(Some(Llevada {
            id,
            desde,
            agarre: (raton.0 - en.x, raton.1 - en.y),
            clave: clave.into(),
        }));
    }

    pub(super) fn ver_fantasma(&self, fantasma: Option<FantasmaTareas>) {
        if let Some(ventana) = self.0.ventana.upgrade() {
            let global = ventana.global::<DatosTablero>();
            global.set_llevando(fantasma.is_some());
            if let Some(fantasma) = fantasma {
                global.set_fantasma(fantasma);
            }
        }
    }

    pub(super) fn mover(&self, x: f32, y: f32) {
        let i = &*self.0;
        let Some((agarre, id)) = i.lleva.borrow().as_ref().map(|l| (l.agarre, l.id)) else {
            return;
        };
        let Some(ventana) = i.ventana.upgrade() else {
            return;
        };
        let zona = i.zona.get();
        let (x, y) = (x - zona.x, y - zona.y);
        let global = ventana.global::<DatosTablero>();
        let mut fantasma = global.get_fantasma();
        (fantasma.x, fantasma.y) = (x - agarre.0, y - agarre.1);
        global.set_fantasma(fantasma);
        self.resaltar(self.tarjeta_en(Some(id), x, y));
    }

    /// Una rutina del lateral pasa por ahí, en la ventana. Devuelve si está
    /// sobre una tarjeta.
    pub(super) fn pasar_rutina(&self, x: f32, y: f32) -> bool {
        let zona = self.0.zona.get();
        let recibe = self.tarjeta_en(None, x - zona.x, y - zona.y);
        self.resaltar(recibe);
        recibe.is_some()
    }

    /// Las rutinas no van dentro de una tarea. En las columnas no hacen nada.
    pub(super) fn soltar_rutina(&self) {
        if self.0.recibe.get().is_some() {
            self.resaltar(None);
            self.0.ctx.avisar("Las rutinas no llevan subtareas");
        }
    }

    /// La que recibiría lo que se suelte ahí.
    fn tarjeta_en(&self, lleva: Option<Id>, x: f32, y: f32) -> Option<Id> {
        match self.sitio_en(lleva, x, y) {
            Some(Sitio::Dentro(otra)) => Some(otra),
            _ => None,
        }
    }

    fn resaltar(&self, recibe: Option<Id>) {
        let i = &*self.0;
        if i.recibe.replace(recibe) != recibe {
            for fila in 0..i.tarjetas.row_count() {
                if let Some(mut tarjeta) = i.tarjetas.row_data(fila) {
                    let suya = recibe.is_some_and(|id| tarjeta.id == id.to_string());
                    if tarjeta.recibe != suya {
                        tarjeta.recibe = suya;
                        i.tarjetas.set_row_data(fila, tarjeta);
                    }
                }
            }
            for barras in std::iter::once(&i.barras).chain(&i.tareas) {
                for fila in 0..barras.row_count() {
                    if let Some(mut barra) = barras.row_data(fila) {
                        let suya = recibe.is_some_and(|id| barra.id == id.to_string());
                        if barra.recibe != suya {
                            barra.recibe = suya;
                            barras.set_row_data(fila, barra);
                        }
                    }
                }
            }
        }
    }

    /// Qué hay debajo, en la zona. El medio de una tarjeta o de una barra es para
    /// dejarla dentro; sus bordes, para la columna o el día.
    fn sitio_en(&self, lleva: Option<Id>, x: f32, y: f32) -> Option<Sitio> {
        let i = &*self.0;
        let zona = i.zona.get();
        if !(0.0..zona.ancho).contains(&x) || !(0.0..zona.alto).contains(&y) {
            return None;
        }
        let plano = i.plano.borrow();
        let encima = plano.tarjetas.iter().find(|(id, tramo, caja)| {
            let tramo = &plano.tramos[*tramo];
            Some(*id) != lleva && caja.tiene(x, y) && tramo.tope <= y && y < tramo.fondo
        });
        if let Some((id, _, caja)) = encima
            && caja.tiene_en_medio(x, y, 0.25)
        {
            return Some(Sitio::Dentro(*id));
        }
        let barra = plano
            .cajas_barras
            .iter()
            .find(|(id, caja)| Some(*id) != lleva && caja.tiene_en_medio(x, y, 0.2));
        if let Some((id, _)) = barra {
            return Some(Sitio::Dentro(*id));
        }
        if i.mirada.get().vista == Vista::Mes {
            let mes = Mes {
                ancho: zona.ancho,
                alto: zona.alto,
            };
            let dia = plano.primer_dia? + Days::new(mes.dia_en(x, y)?);
            return Some(Sitio::Dia(dia));
        }
        let tramo = plano.tramos.iter().find(|t| t.caja.tiene(x, y));
        tramo.map(|t| t.sitio)
    }

    pub(super) fn soltar(&self) {
        let i = &*self.0;
        let Some(lleva) = i.lleva.take() else { return };
        let Some(ventana) = i.ventana.upgrade() else {
            return;
        };
        let fantasma = ventana.global::<DatosTablero>().get_fantasma();
        let zona = i.zona.get();
        let raton = (fantasma.x + lleva.agarre.0, fantasma.y + lleva.agarre.1);
        let sitio = self.sitio_en(Some(lleva.id), raton.0, raton.1);
        i.recibe.set(None);
        self.ver_fantasma(None);
        // Se queda un cuadro donde se soltó y de ahí se desliza a su sitio.
        let fila = i.tarjetas.iter().position(|t| t.id == lleva.clave.as_str());
        if let Some((fila, tarjeta)) = fila.and_then(|f| Some((f, i.tarjetas.row_data(f)?))) {
            i.tarjetas.set_row_data(
                fila,
                TarjetaTareas {
                    x: fantasma.x,
                    y: fantasma.y,
                    tope: 0.0,
                    fondo: zona.alto,
                    salta: true,
                    ..tarjeta
                },
            );
        }
        let yo = self.clone();
        Timer::single_shot(CUADRO, move || {
            if let Some(sitio) = sitio {
                yo.dejar(lleva.id, lleva.desde, sitio);
            }
            yo.colocar(false);
        });
    }

    fn dejar(&self, id: Id, desde: NaiveDate, sitio: Sitio) {
        let ctx = &self.0.ctx;
        match sitio {
            Sitio::Dentro(en) => meter(ctx, id, en),
            Sitio::Columna(destino) => self.dejar_en_columna(id, desde, destino),
            Sitio::Dia(dia) => self.mover_a_dia(id, Some(dia), desde),
            Sitio::SinFecha => self.mover_a_dia(id, None, desde),
        }
    }

    fn dejar_en_columna(&self, id: Id, desde: NaiveDate, destino: Destino) {
        let ctx = &self.0.ctx;
        let filtros = self.0.mirada.get().filtros;
        let Some((tarea, hoy)) = ctx.leer(|almacen, ahora| Ok((almacen.elemento(id)?, ahora.dia)))
        else {
            return;
        };
        // Desde la columna sin fecha toma además la de los días que se miran.
        let fecha = filtros.fecha_al_pasar(&tarea, destino, hoy);
        match (destino, fecha) {
            (_, None) if destino.ya_es_de(&tarea) => return,
            (Destino::SinFecha, _) => return self.mover_a_dia(id, None, desde),
            (Destino::Estado(estado), None) => {
                cambiar_estado(ctx, id, estado);
                return;
            }
            _ => {}
        }
        let hecho = ctx.cambiar(|almacen, ahora| {
            let cambio = match destino {
                Destino::Friccion(friccion) => almacen.poner_friccion(id, friccion, ahora)?,
                Destino::Proyecto(proyecto) => almacen.poner_proyecto(id, proyecto, ahora)?,
                Destino::Estado(_) | Destino::SinFecha => Deshacer::default(),
            };
            match fecha {
                Some(fecha) => Ok(cambio.y(almacen.poner_fecha(id, fecha, ahora)?)),
                None => Ok(cambio),
            }
        });
        if let (Some(cambio), Some(fecha)) = (hecho, fecha) {
            let dicho = formato::dicho(fecha, hoy);
            ctx.avisar_deshacer(format!("Queda {dicho}"), cambio);
        }
    }

    fn mover_a_dia(&self, id: Id, dia: Option<NaiveDate>, desde: NaiveDate) {
        let ctx = &self.0.ctx;
        let hecho = ctx.cambiar(|almacen, ahora| {
            let cambio = almacen.mover_a_dia(id, dia, desde, ahora)?;
            let dicho = formato::dicho(almacen.elemento(id)?.fecha, ahora.dia);
            Ok((dicho, cambio))
        });
        if let Some((dicho, cambio)) = hecho {
            ctx.avisar_deshacer(format!("Queda {dicho}"), cambio);
        }
    }
}
