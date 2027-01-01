//! La semana, la agenda y el mes.

use super::*;

impl Tablero {
    pub(super) fn colocar_semana(
        &self,
        ventana: &VentanaPrincipal,
        datos: &Datos,
        lista: &Lista,
        mirada: Mirada,
    ) {
        let i = &*self.0;
        let zona = i.zona.get();
        let proyecto = mirada.filtros.proyecto;
        let base = base(datos.hoy, mirada.semanas);
        let barras = lista.barras(base, proyecto);
        let libres = lista.sin_fecha(proyecto);
        let dias: Vec<_> = base.iter_days().take(7).collect();
        let tareas: Vec<_> = dias.iter().map(|d| lista.del_dia(*d, proyecto)).collect();
        let medidas: Vec<_> = dias
            .iter()
            .zip(&tareas)
            .map(|(dia, suyas)| {
                let rutinas = datos.rutinas.iter().filter(|r| r.toca(*dia)).count();
                let rutinas = mirada.con_rutinas.then_some(rutinas);
                (*dia, rutinas, self.altos(suyas))
            })
            .collect();
        let altos_libres = self.altos(&libres);
        let mut tramos = plano::semana(
            zona.ancho,
            zona.alto,
            filas(&barras),
            &altos_libres,
            &medidas,
        );

        let mut tarjetas = Vec::new();
        let desplazo = self.desplazo(SIN_FECHA, tramos[0].desborda());
        ventana.global::<DatosTablero>().set_desplazo(desplazo);
        let sitios = tramos[0].filas(&altos_libres);
        for (tarea, y) in libres.iter().zip(sitios) {
            let y = y + plano::BAJO_EL_NOMBRE - desplazo;
            let tarjeta = self.tarjeta(datos, lista, tarea, None);
            tarjetas.push((0, en_tramo(tarjeta, &tramos[0], y)));
        }
        let mut columnas = vec![ColumnaTareas {
            clave: SIN_FECHA.into(),
            sigue: tramos[0].desborda() - desplazo,
            rutinas: ModelRc::from(i.rutinas[7].clone()),
            ..ColumnaTareas::default()
        }];
        for (n, dia) in dias.iter().enumerate() {
            let tramo = &mut tramos[n + 1];
            let clave = dia.to_string();
            let altos = &medidas[n].2;
            let (desplazo, faltan) = tramo.enteras(altos, |tope| self.desplazo(&clave, tope));
            let del_boton = if faltan > 0 { plano::FALTAN } else { 0.0 };
            let carga = lista.carga(*dia);
            columnas.push(ColumnaTareas {
                clave: clave.into(),
                nombre: en_calendario(*dia, datos.hoy).into(),
                largo: formato::nombre(*dia, datos.hoy).into(),
                cuenta: if carga > 0 {
                    carga.to_string().into()
                } else {
                    SharedString::default()
                },
                x: tramo.caja.x,
                ancho: tramo.caja.ancho,
                // Dentro del borde del panel.
                agregar_y: tramo.fondo + 3.0 - 1.0 + del_boton,
                mas: cuantas_mas(faltan),
                mas_y: tramo.fondo + 3.0 - 1.0,
                hoy: *dia == datos.hoy,
                pasado: *dia < datos.hoy,
                carga: carga as i32,
                rutinas_y: plano::debajo_de_barras(filas(&barras)) - 1.0,
                rutinas: self.rutinas(datos, *dia, n),
                ..ColumnaTareas::default()
            });
            let sitios = tramo.filas(altos);
            for (tarea, y) in tareas[n].iter().zip(sitios) {
                let tarjeta = self.tarjeta(datos, lista, tarea, Some(*dia));
                tarjetas.push((n + 1, en_tramo(tarjeta, tramo, y - desplazo)));
            }
        }
        igualar(&i.columnas, columnas);
        let mut dias_de = HashMap::new();
        let colocadas: Vec<_> = barras
            .iter()
            .map(|barra| {
                let numero = |dia: NaiveDate| (dia - base).num_days() as usize;
                let (desde, hasta) = (numero(barra.desde), numero(barra.hasta));
                let caja = plano::barra_de_semana(zona.ancho, desde, hasta, barra.fila);
                let clave = barra.tarea.id.to_string();
                dias_de.insert(clave.clone(), (barra.desde, barra.hasta));
                self.barra(datos, clave, barra.tarea, true, caja)
            })
            .collect();
        por_clave(&i.barras, colocadas, |b| b.clave.clone());
        self.poner_tarjetas(tarjetas, tramos, dias_de, Some(base));
    }

    pub(super) fn colocar_agenda(
        &self,
        ventana: &VentanaPrincipal,
        datos: &Datos,
        lista: &Lista,
        mirada: Mirada,
    ) {
        let i = &*self.0;
        let proyecto = mirada.filtros.proyecto;
        let base = base(datos.hoy, mirada.semanas);
        let barras = lista.barras(base, proyecto);
        let mut filas: Vec<_> = base
            .iter_days()
            .take(7)
            .enumerate()
            .map(|(n, dia)| {
                let largas = barras
                    .iter()
                    .filter(|b| b.desde <= dia && dia <= b.hasta)
                    .map(|b| b.tarea);
                let tareas = largas.chain(lista.del_dia(dia, proyecto)).map(|tarea| {
                    let clave = format!("{}@{dia}", tarea.id);
                    self.barra(datos, clave, tarea, false, Caja::default())
                });
                igualar(&i.tareas[n], tareas);
                DiaTareas {
                    dia: dia.to_string().into(),
                    nombre: en_calendario(dia, datos.hoy).into(),
                    largo: formato::nombre(dia, datos.hoy).into(),
                    hoy: dia == datos.hoy,
                    rutinas: self.rutinas(datos, dia, n),
                    tareas: ModelRc::from(i.tareas[n].clone()),
                    ..DiaTareas::default()
                }
            })
            .collect();
        let libres = lista.sin_fecha(proyecto);
        let libres = libres
            .iter()
            .map(|tarea| self.barra(datos, tarea.id.to_string(), tarea, false, Caja::default()));
        igualar(&i.tareas[7], libres);
        filas.push(DiaTareas {
            nombre: "Sin fecha".into(),
            largo: "Sin fecha".into(),
            rutinas: ModelRc::from(i.rutinas[7].clone()),
            tareas: ModelRc::from(i.tareas[7].clone()),
            ..DiaTareas::default()
        });
        i.rutinas[7].set_vec(Vec::new());
        igualar(&i.dias, filas);

        let altos = i.filas_agenda.borrow();
        let zona = i.zona.get();
        let desborda = (altos.iter().sum::<f32>() + 2.0 - zona.alto).max(0.0);
        let desplazo = self.desplazo(SIN_FECHA, desborda);
        ventana.global::<DatosTablero>().set_desplazo(desplazo);
        let mut y = 1.0 - desplazo;
        let tramos = altos
            .iter()
            .enumerate()
            .map(|(n, alto)| {
                let dia = base + Days::new(n as u64);
                let caja = Caja {
                    x: 0.0,
                    y,
                    ancho: zona.ancho,
                    alto: *alto,
                };
                y += alto;
                Tramo {
                    sitio: if n < 7 {
                        Sitio::Dia(dia)
                    } else {
                        Sitio::SinFecha
                    },
                    caja,
                    x: 0.0,
                    ancho: 0.0,
                    tope: 0.0,
                    fondo: 0.0,
                    aire: 0.0,
                    entre: 0.0,
                    contenido: 0.0,
                }
            })
            .collect();
        let medidas = i.barras_agenda.borrow();
        let filas: &Vec<Tramo> = &tramos;
        let cajas = i.tareas.iter().zip(filas).flat_map(|(tareas, fila)| {
            tareas.iter().filter_map(|barra| {
                let suya = medidas.get(barra.clave.as_str())?;
                let caja = Caja {
                    x: fila.caja.x + suya.x,
                    y: fila.caja.y + suya.y,
                    ..*suya
                };
                Some((barra.id.parse().ok()?, caja))
            })
        });
        let cajas_barras = cajas.collect();
        i.plano.replace(Plano {
            tramos,
            cajas_barras,
            ..Plano::default()
        });
    }

    pub(super) fn colocar_mes(&self, datos: &Datos, lista: &Lista, mirada: Mirada) {
        let i = &*self.0;
        let zona = i.zona.get();
        let proyecto = mirada.filtros.proyecto;
        let angosta = zona.ancho < ANGOSTA;
        let base = base(datos.hoy, mirada.semanas);
        let mes = Mes {
            ancho: zona.ancho,
            alto: zona.alto,
        };
        let mut dias = Vec::new();
        let mut colocadas = Vec::new();
        let mut dias_de = HashMap::new();
        for semana in 0..5 {
            let lunes = base + Days::new(semana as u64 * 7);
            let barras = lista.barras(lunes, proyecto);
            for barra in &barras {
                let numero = |dia: NaiveDate| (dia - lunes).num_days() as usize;
                let (desde, hasta) = (numero(barra.desde), numero(barra.hasta));
                let clave = format!("{}~{semana}", barra.tarea.id);
                dias_de.insert(clave.clone(), (barra.desde, barra.hasta));
                let caja = mes.barra(semana, desde, hasta, barra.fila);
                colocadas.push(self.barra(datos, clave, barra.tarea, true, caja));
            }
            // Caben hasta cuatro líneas por día. Si no, la última dice cuántas faltan.
            let ocupadas = filas(&barras);
            let libres = mes.lineas().saturating_sub(ocupadas);
            for n in 0..7 {
                let dia = lunes + Days::new(n as u64);
                let tareas = lista.del_dia(dia, proyecto);
                let se_ven = if tareas.len() > libres {
                    libres.saturating_sub(1)
                } else {
                    tareas.len()
                };
                for (fila, tarea) in tareas[..se_ven].iter().enumerate() {
                    let caja = mes.tarea(semana, n, ocupadas + fila);
                    let clave = tarea.id.to_string();
                    dias_de.insert(clave.clone(), (dia, dia));
                    colocadas.push(self.barra(datos, clave, tarea, false, caja));
                }
                let numero = semana * 7 + n;
                let mas = tareas.len() - se_ven;
                dias.push(DiaTareas {
                    dia: dia.to_string().into(),
                    nombre: if !angosta && (dia.day() == 1 || numero == 0) {
                        format!("{} {}", dia.day(), mes_corto(dia)).into()
                    } else {
                        dia.day().to_string().into()
                    },
                    largo: formato::nombre(dia, datos.hoy).into(),
                    hoy: dia == datos.hoy,
                    carga: lista.carga(dia) as i32,
                    pasado: dia < datos.hoy,
                    rutinas: self.rutinas(datos, dia, numero),
                    tareas: ModelRc::from(i.tareas[0].clone()),
                    mas: cuantas_mas(mas),
                    mas_y: 28.0 + (ocupadas + se_ven) as f32 * 24.0,
                });
            }
        }
        igualar(&i.dias, dias);
        por_clave(&i.barras, colocadas, |b| b.clave.clone());
        i.plano.replace(Plano {
            cajas_barras: self.cajas_barras(),
            barras: dias_de,
            primer_dia: Some(base),
            ..Plano::default()
        });
    }

    fn barra(
        &self,
        datos: &Datos,
        clave: String,
        tarea: &Elemento,
        con_cuenta: bool,
        caja: Caja,
    ) -> BarraTareas {
        let hijas = cuenta_de(&datos.elementos, tarea.id);
        let dice = if con_cuenta && !hijas.is_empty() {
            format!("{} {hijas}", titulo(tarea))
        } else {
            titulo(tarea).into()
        };
        BarraTareas {
            clave: clave.into(),
            id: texto(Some(tarea.id)),
            texto: dice.into(),
            hecha: tarea.estado == Estado::Hecha,
            vencida: tarea.vencida(datos.hoy),
            recibe: self.0.recibe.get() == Some(tarea.id),
            x: caja.x,
            y: caja.y,
            ancho: caja.ancho,
            alto: caja.alto,
        }
    }

    fn rutinas(&self, datos: &Datos, dia: NaiveDate, cual: usize) -> ModelRc<RutinaTareas> {
        let suyas = datos.rutinas.iter().filter(|r| r.toca(dia));
        let modelo = &self.0.rutinas[cual];
        igualar(
            modelo,
            suyas.map(|r| RutinaTareas {
                nombre: r.nombre.as_str().into(),
                hecha: r.hecha(dia),
            }),
        );
        ModelRc::from(modelo.clone())
    }
}
