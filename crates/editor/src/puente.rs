//! Une [`crate::Hojas`] con los tipos que Slint genera en cada ventana.

/// Crea `conectar_editor(&ventana, cuantas) -> editor::Hojas` para una ventana
/// que usa `Editor` y exporta todo lo de `editor.slint`. Se escribe una sola
/// vez, en el módulo donde están los tipos generados por Slint.
#[macro_export]
macro_rules! puente {
    ($ventana:ident) => {
        struct PuenteEditor {
            ventana: slint::Weak<$ventana>,
            fondos: Vec<std::rc::Rc<slint::VecModel<RectanguloEditor>>>,
            letras: Vec<std::rc::Rc<slint::VecModel<LetrasEditor>>>,
            tachados: Vec<std::rc::Rc<slint::VecModel<RectanguloEditor>>>,
            marcas: Vec<std::rc::Rc<slint::VecModel<MarcaEditor>>>,
            hojas: std::rc::Rc<slint::VecModel<HojaEditor>>,
        }

        impl $crate::Ventana for PuenteEditor {
            fn escala(&self) -> f32 {
                use slint::ComponentHandle;
                self.ventana
                    .upgrade()
                    .map_or(1.0, |ventana| ventana.window().scale_factor())
            }

            fn poner(
                &self,
                cual: usize,
                estado: $crate::Estado,
                pintura: Option<$crate::vista::Pintura>,
            ) {
                use slint::Model;
                if let Some(pintura) = pintura {
                    let fondos = pintura.fondos.iter().map(Self::rectangulo).collect();
                    $crate::igualar(&self.fondos[cual], fondos, |a, b| a.figura == b.figura);
                    let tachados = pintura.tachados.iter().map(Self::rectangulo).collect();
                    $crate::igualar(&self.tachados[cual], tachados, |a, b| a.y == b.y);
                    let letras = pintura.letras.into_iter().map(Self::letras).collect();
                    $crate::igualar(&self.letras[cual], letras, |a, b| {
                        a.texto == b.texto && a.tamano == b.tamano && a.peso == b.peso
                    });
                    let marcas = pintura.marcas.iter().map(Self::marca).collect();
                    $crate::igualar(&self.marcas[cual], marcas, |a, b| a.hecha == b.hecha);
                }
                let hoja = HojaEditor {
                    alto: estado.alto,
                    vacia: estado.vacia,
                    mano: estado.mano,
                    arrastrando: estado.arrastrando,
                    eligiendo: estado.eligiendo,
                    cursor_x: estado.cursor.x,
                    cursor_y: estado.cursor.y,
                    cursor_alto: estado.cursor.alto,
                    cursor_tamano: estado.cursor.tamano,
                    linea: estado.linea.into(),
                    turno: estado.turno,
                    mostrar_y: estado.mostrar.0,
                    mostrar_alto: estado.mostrar.1,
                    fondos: self.fondos[cual].clone().into(),
                    letras: self.letras[cual].clone().into(),
                    tachados: self.tachados[cual].clone().into(),
                    marcas: self.marcas[cual].clone().into(),
                };
                if self.hojas.row_data(cual).as_ref() != Some(&hoja) {
                    self.hojas.set_row_data(cual, hoja);
                }
            }
        }

        impl PuenteEditor {
            fn rectangulo(r: &$crate::vista::Rectangulo) -> RectanguloEditor {
                use $crate::vista::Figura;
                RectanguloEditor {
                    figura: match r.figura {
                        Figura::Resaltado => FiguraEditor::Resaltado,
                        Figura::CodigoEnLinea => FiguraEditor::CodigoEnLinea,
                        Figura::Codigo => FiguraEditor::Codigo,
                        Figura::BarraDeCita => FiguraEditor::BarraDeCita,
                        Figura::Division => FiguraEditor::Division,
                        Figura::BordeDeFila => FiguraEditor::BordeDeFila,
                        Figura::BordeDeCabecera => FiguraEditor::BordeDeCabecera,
                        Figura::Vineta => FiguraEditor::Vineta,
                        Figura::Subrayado => FiguraEditor::Subrayado,
                        Figura::SubrayadoEncima => FiguraEditor::SubrayadoEncima,
                        Figura::Tachado => FiguraEditor::Tachado,
                        Figura::Seleccion => FiguraEditor::Seleccion,
                    },
                    x: r.x,
                    y: r.y,
                    ancho: r.ancho,
                    alto: r.alto,
                }
            }

            fn letras(l: $crate::vista::Letras) -> LetrasEditor {
                use $crate::estilo::Tono;
                LetrasEditor {
                    x: l.x,
                    y: l.y,
                    ancho: l.ancho,
                    alto: l.alto,
                    texto: l.texto.into(),
                    codigo: l.fuente.codigo,
                    tamano: l.fuente.tamano,
                    peso: l.fuente.peso.into(),
                    cursiva: l.fuente.cursiva,
                    espaciado: l.fuente.espaciado,
                    tono: match l.tono {
                        Tono::Texto => TonoEditor::Texto,
                        Tono::Signo => TonoEditor::Signo,
                        Tono::Titulo => TonoEditor::Titulo,
                        Tono::Negrita => TonoEditor::Negrita,
                        Tono::Resaltado => TonoEditor::Resaltado,
                        Tono::Apagado => TonoEditor::Apagado,
                        Tono::CodigoEnLinea => TonoEditor::CodigoEnLinea,
                        Tono::Enlace => TonoEditor::Enlace,
                        Tono::Cita => TonoEditor::Cita,
                        Tono::Cabecera => TonoEditor::Cabecera,
                        Tono::Codigo => TonoEditor::Codigo,
                        Tono::Comentario => TonoEditor::Comentario,
                        Tono::Cadena => TonoEditor::Cadena,
                        Tono::Palabra => TonoEditor::Palabra,
                        Tono::Lista => TonoEditor::Lista,
                        Tono::Lenguaje => TonoEditor::Lenguaje,
                        Tono::Encima => TonoEditor::Encima,
                    },
                }
            }

            fn marca(m: &$crate::vista::Marca) -> MarcaEditor {
                MarcaEditor {
                    x: m.x,
                    y: m.y,
                    hecha: m.hecha,
                    encima: m.encima,
                }
            }
        }

        /// Conecta las hojas del editor con su ventana, ya creada.
        fn conectar_editor(ventana: &$ventana, cuantas: usize) -> $crate::Hojas {
            use slint::ComponentHandle;
            use std::rc::Rc;
            $crate::teclado::atender_teclas_muertas(ventana.window());
            let editores = ventana.global::<Editores>();
            let tema = ventana.global::<TemaEditor>();
            let modelo = Rc::new(slint::VecModel::from(vec![HojaEditor::default(); cuantas]));
            editores.set_hojas(modelo.clone().into());
            let puente = PuenteEditor {
                ventana: ventana.as_weak(),
                fondos: (0..cuantas).map(|_| Rc::default()).collect(),
                letras: (0..cuantas).map(|_| Rc::default()).collect(),
                tachados: (0..cuantas).map(|_| Rc::default()).collect(),
                marcas: (0..cuantas).map(|_| Rc::default()).collect(),
                hojas: modelo,
            };
            let hojas = $crate::Hojas::new(
                cuantas,
                &tema.get_letra(),
                &tema.get_letra_codigo(),
                Box::new(puente),
            );
            let h = hojas.clone();
            editores.on_medidas(move |cual, enfocada, ancho, x, y, desde, alto| {
                h.medidas(cual as usize, enfocada, ancho, (x, y), (desde, alto));
            });
            let h = hojas.clone();
            editores.on_foco(move |cual, enfocada| h.foco(cual as usize, enfocada));
            let h = hojas.clone();
            editores.on_tecla(move |cual, texto, control, mayus, alt, pagina| {
                match h.tecla(cual as usize, &texto, control, mayus, alt, pagina) {
                    $crate::Accion::Ninguna => AccionEditor::Ninguna,
                    $crate::Accion::Hecha => AccionEditor::Hecha,
                    $crate::Accion::Copiar => AccionEditor::Copiar,
                    $crate::Accion::Cortar => AccionEditor::Cortar,
                    $crate::Accion::Pegar => AccionEditor::Pegar,
                }
            });
            let h = hojas.clone();
            editores.on_recibir(move |cual, texto| h.recibir(cual as usize, &texto));
            let h = hojas.clone();
            editores.on_seleccionado(move |cual| h.seleccionado(cual as usize).into());
            let h = hojas.clone();
            editores.on_borrar_seleccion(move |cual| h.borrar_seleccion(cual as usize));
            let h = hojas.clone();
            editores.on_pulsar(move |cual, x, y, control, mayus| {
                let clic = h.pulsar(cual as usize, x, y, control, mayus);
                ClicEditor {
                    enfocar: clic.enfocar,
                    copiar: clic.copiar.unwrap_or_default().into(),
                }
            });
            let h = hojas.clone();
            editores.on_mover(move |cual, x, y| h.mover(cual as usize, x, y));
            let h = hojas.clone();
            editores.on_soltar(move |cual| h.soltar(cual as usize));
            let h = hojas.clone();
            editores.on_salir(move |cual| h.salir(cual as usize));
            hojas
        }
    };
}
