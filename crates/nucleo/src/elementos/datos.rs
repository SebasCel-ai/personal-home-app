use chrono::{NaiveDate, NaiveTime};
use rusqlite::{Connection, OptionalExtension, Row, ToSql};

use super::{Detalles, Elemento, Estado, Fecha, Friccion, NIVELES, curso, reglas, sincronia};
use crate::{
    Almacen, Deshacer, Error, Id, Momento, Resultado,
    deshacer::Libreta,
    texto::{en_una_linea, nombre_limpio, plegar},
};

/// Espacio entre dos elementos seguidos de «Mi orden», para poner otros en medio
/// sin cambiar los demás.
const PASO_ORDEN: i64 = 1 << 20;

/// Una nota encontrada al buscar.
#[derive(Debug, Clone, PartialEq)]
pub struct Hallazgo {
    pub id: Id,
    pub titulo: String,
    pub en_titulo: bool,
    /// Un trozo del texto, sin signos de formato.
    pub fragmento: String,
}

/// Cuántas subtareas cambiaron con las que se tocaron en un texto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Arrastradas {
    pub hechas: usize,
    pub pendientes: usize,
}

fn leer(fila: &Row<'_>) -> rusqlite::Result<Elemento> {
    let (inicio, fin): (Option<NaiveDate>, Option<NaiveDate>) =
        (fila.get("inicio")?, fila.get("fin")?);
    // Una unida no está en ningún texto, aunque recuerde en cuál estuvo.
    let unida: bool = fila.get("unida")?;
    let (hoja, casilla) = if unida {
        (None, None)
    } else {
        (fila.get("hoja")?, fila.get("casilla")?)
    };
    Ok(Elemento {
        id: fila.get("id")?,
        titulo: fila.get("titulo")?,
        texto: fila.get("texto")?,
        es_nota: fila.get("es_nota")?,
        en_notas: fila.get("en_notas")?,
        padre: fila.get("padre")?,
        hoja,
        proyecto: fila.get("proyecto")?,
        carpeta: fila.get("carpeta")?,
        estado: fila.get("estado")?,
        friccion: fila.get("friccion")?,
        fecha: match (inicio, fin) {
            (_, None) => Fecha::Sin,
            (None, Some(fin)) => Fecha::Entrega(fin),
            (Some(inicio), Some(fin)) => Fecha::rango(inicio, fin),
        },
        hora: fila.get("hora")?,
        hecha_dia: fila.get("hecha_dia")?,
        tomada_en: fila.get("tomada_en")?,
        orden: fila.get("orden")?,
        casilla,
        subtitulo: fila.get("subtitulo")?,
        creada_en: fila.get("creada_en")?,
    })
}

/// Los elementos vivos que cumplen la condición, en «Mi orden».
pub(super) fn varios(
    conexion: &Connection,
    condicion: &str,
    parametros: impl rusqlite::Params,
) -> Resultado<Vec<Elemento>> {
    let elementos = conexion
        .prepare_cached(&format!(
            "SELECT * FROM elementos WHERE borrado = 0 AND {condicion} ORDER BY orden, creada_en, id"
        ))?
        .query_map(parametros, leer)?
        .collect::<Result<_, _>>()?;
    Ok(elementos)
}

pub(super) fn uno(conexion: &Connection, id: Id) -> Resultado<Elemento> {
    varios(conexion, "id = ?1", [id])?
        .pop()
        .ok_or(Error::NoExiste)
}

/// Las subtareas de una tarea, en el orden de su texto, y después las unidas.
pub(super) fn hijas(conexion: &Connection, madre: Id) -> Resultado<Vec<Elemento>> {
    let mut hijas = varios(conexion, "padre = ?1", [madre])?;
    hijas.sort_by_key(|e| e.lugar_en(madre));
    Ok(hijas)
}

/// Las subtareas que tienen su casilla en ese texto, en su orden.
pub(super) fn de_la_hoja(conexion: &Connection, hoja: Id) -> Resultado<Vec<Elemento>> {
    let mut suyas = varios(conexion, "hoja = ?1 AND unida = 0", [hoja])?;
    suyas.sort_by_key(|e| e.lugar_en(hoja));
    Ok(suyas)
}

/// Las tareas que la contienen, de la más cercana a la de más arriba.
pub(super) fn madres(conexion: &Connection, tarea: &Elemento) -> Resultado<Vec<Elemento>> {
    let mut madres: Vec<Elemento> = Vec::new();
    let mut siguiente = tarea.padre;
    while let Some(id) = siguiente.filter(|_| madres.len() < NIVELES) {
        let Some(madre) = varios(conexion, "id = ?1", [id])?.pop() else {
            break;
        };
        siguiente = madre.padre;
        madres.push(madre);
    }
    Ok(madres)
}

/// Sus subtareas y las de ellas, cada una con cuántos niveles está por debajo.
pub(super) fn descendientes(conexion: &Connection, id: Id) -> Resultado<Vec<(usize, Elemento)>> {
    let mut todas = Vec::new();
    let mut nivel = vec![id];
    for abajo in 1..NIVELES {
        let mut siguientes = Vec::new();
        for madre in nivel {
            siguientes.extend(hijas(conexion, madre)?);
        }
        nivel = siguientes.iter().map(|e| e.id).collect();
        todas.extend(siguientes.into_iter().map(|e| (abajo, e)));
    }
    Ok(todas)
}

/// En qué texto se escribe una subtarea nueva: donde están sus hermanas o, si no
/// hay, donde está su tarea. Las unidas no cuentan: no están en ninguno.
fn hoja_para(conexion: &Connection, madre: &Elemento) -> Resultado<Id> {
    let hijas = hijas(conexion, madre.id)?;
    let suya = hijas.iter().rev().find_map(|hija| hija.hoja);
    Ok(suya.or(madre.hoja).unwrap_or(madre.id))
}

/// Dice de qué tarea es parte, o que de ninguna. No toca nada más.
fn unir(l: &mut Libreta, id: Id, madre: Option<Id>) -> Resultado<()> {
    let (sin_hoja, sin_casilla): (Option<Id>, Option<usize>) = (None, None);
    let valores: [(&str, &dyn ToSql); 5] = [
        ("padre", &madre),
        ("unida", &madre.is_some()),
        ("hoja", &sin_hoja),
        ("casilla", &sin_casilla),
        ("subtitulo", &""),
    ];
    cambiar(l, id, &valores)
}

/// Deja una subtarea como una tarea más, con sus subtareas. Todas suben un nivel:
/// sus casillas pueden volverse subtareas.
fn quedar_aparte(l: &mut Libreta, id: Id) -> Resultado<()> {
    unir(l, id, None)?;
    sincronia::leer_casillas(l, id)?;
    for hija in hijas(l.conexion, id)? {
        sincronia::leer_casillas(l, hija.id)?;
    }
    Ok(())
}

/// Una tarea con sus subtareas de cualquier nivel, y las que no la siguen porque
/// `aparte` lo dice. Lo que hay dentro de esas va con ellas.
fn lo_suyo(
    conexion: &Connection,
    id: Id,
    aparte: impl Fn(&Elemento) -> bool,
) -> Resultado<(Vec<Elemento>, Vec<Id>)> {
    let mut suyas = vec![uno(conexion, id)?];
    let mut otras = Vec::new();
    let mut i = 0;
    while let Some(madre) = suyas.get(i).map(|e| e.id) {
        for hija in hijas(conexion, madre)? {
            if aparte(&hija) {
                otras.push(hija.id);
            } else {
                suyas.push(hija);
            }
        }
        i += 1;
    }
    Ok((suyas, otras))
}

pub(super) fn cambiar(l: &mut Libreta, id: Id, valores: &[(&str, &dyn ToSql)]) -> Resultado<()> {
    l.cambiar("elementos", id, valores)
}

/// Lo que estaba en un proyecto o una carpeta pasa a `nuevo`.
pub(crate) fn cambiar_de_grupo(
    l: &mut Libreta,
    columna: &'static str,
    grupo: Id,
    nuevo: Option<Id>,
) -> Resultado<()> {
    for elemento in varios(l.conexion, &format!("{columna} = ?1"), [grupo])? {
        cambiar(l, elemento.id, &[(columna, &nuevo)])?;
    }
    Ok(())
}

/// Crea una fila al final de «Mi orden» con lo común y lo que se indique.
pub(super) fn insertar(
    l: &mut Libreta,
    titulo: &str,
    valores: &[(&str, &dyn ToSql)],
) -> Resultado<Id> {
    let id = Id::nuevo();
    let orden: i64 = l.conexion.query_row(
        "SELECT coalesce(max(orden), 0) + ?1 FROM elementos",
        [PASO_ORDEN],
        |fila| fila.get(0),
    )?;
    let creada_en = l.ahora.utc;
    let mut todos: Vec<(&str, &dyn ToSql)> = vec![
        ("titulo", &titulo),
        ("orden", &orden),
        ("creada_en", &creada_en),
    ];
    todos.extend_from_slice(valores);
    l.insertar("elementos", id, &todos)?;
    Ok(id)
}

/// Una hora sin fecha es de hoy.
fn con_dia(fecha: Fecha, hora: Option<NaiveTime>, hoy: NaiveDate) -> Fecha {
    if hora.is_some() && fecha == Fecha::Sin {
        Fecha::Entrega(hoy)
    } else {
        fecha
    }
}

/// Cambia el estado. Terminar una tarea termina todo lo de abajo, y desmarcarla
/// lo desmarca, también lo que ya estaba hecho antes. Devuelve cuántas subtareas
/// cambiaron con ella.
pub(super) fn poner_estado(l: &mut Libreta, id: Id, estado: Estado) -> Resultado<usize> {
    let elemento = uno(l.conexion, id)?;
    let marca = estado == Estado::Hecha;
    let desmarca = elemento.estado == Estado::Hecha && !marca;
    let mut tambien = descendientes(l.conexion, id)?;
    tambien.retain(|(_, hija)| {
        let hecha = hija.estado == Estado::Hecha;
        marca && !hecha || desmarca && hecha
    });
    let abajo = if marca {
        Estado::Hecha
    } else {
        Estado::Pendiente
    };
    let hecha_dia = (estado == Estado::Hecha).then_some(l.ahora.dia);
    let sin_tomar: Option<NaiveDate> = None;
    let valores: [(&str, &dyn ToSql); 3] = [
        ("estado", &abajo),
        ("hecha_dia", &hecha_dia),
        ("tomada_en", &sin_tomar),
    ];
    if estado == Estado::Proceso {
        curso::tomar(l, &elemento)?;
    } else {
        cambiar(l, id, &valores)?;
    }
    let mut hojas = vec![elemento.hoja.unwrap_or(id)];
    for (_, hija) in &tambien {
        cambiar(l, hija.id, &valores)?;
        hojas.extend(hija.hoja.filter(|hoja| !hojas.contains(hoja)));
    }
    for hoja in hojas {
        sincronia::reflejar(l, hoja)?;
    }
    Ok(tambien.len())
}

fn poner_fecha(l: &mut Libreta, id: Id, fecha: Fecha, hora: Option<NaiveTime>) -> Resultado<()> {
    let hora = hora.filter(|_| fecha != Fecha::Sin);
    cambiar(
        l,
        id,
        &[
            ("inicio", &fecha.inicio()),
            ("fin", &fecha.fin()),
            ("hora", &hora),
        ],
    )
}

impl Almacen {
    /// Todas las tareas y notas, en «Mi orden».
    pub fn elementos(&self) -> Resultado<Vec<Elemento>> {
        varios(&self.conexion, "1", [])
    }

    pub fn elemento(&self, id: Id) -> Resultado<Elemento> {
        uno(&self.conexion, id)
    }

    /// La agrega al final. Con estado en proceso cuenta para el límite.
    pub fn crear_tarea(
        &mut self,
        titulo: &str,
        detalles: Detalles,
        ahora: &Momento,
    ) -> Resultado<(Id, Deshacer)> {
        let titulo = nombre_limpio(titulo)?;
        self.anotar(ahora, |l| {
            let fecha = con_dia(detalles.fecha, detalles.hora, ahora.dia);
            let id = insertar(
                l,
                &titulo,
                &[
                    ("proyecto", &detalles.proyecto),
                    ("friccion", &detalles.friccion),
                    ("inicio", &fecha.inicio()),
                    ("fin", &fecha.fin()),
                    ("hora", &detalles.hora),
                ],
            )?;
            if detalles.estado != Estado::Pendiente {
                poner_estado(l, id, detalles.estado)?;
            }
            Ok(id)
        })
    }

    /// La agrega al final de la tarea, con su mismo proyecto.
    pub fn crear_subtarea(
        &mut self,
        madre: Id,
        titulo: &str,
        ahora: &Momento,
    ) -> Resultado<(Id, Deshacer)> {
        let titulo = nombre_limpio(titulo)?;
        self.anotar(ahora, |l| {
            let madre = uno(l.conexion, madre)?;
            if madre.es_nota {
                return Err(Error::NoExiste);
            }
            if madres(l.conexion, &madre)?.len() + 1 >= NIVELES {
                return Err(ultimo_nivel(&madre));
            }
            let hoja = hoja_para(l.conexion, &madre)?;
            let valores: [(&str, &dyn ToSql); 3] = [
                ("padre", &madre.id),
                ("hoja", &hoja),
                ("proyecto", &madre.proyecto),
            ];
            let id = insertar(l, &titulo, &valores)?;
            sincronia::reflejar(l, hoja)?;
            Ok(id)
        })
    }

    /// Puede nacer sin título.
    pub fn crear_nota(
        &mut self,
        titulo: &str,
        carpeta: Option<Id>,
        proyecto: Option<Id>,
        ahora: &Momento,
    ) -> Resultado<(Id, Deshacer)> {
        self.anotar(ahora, |l| {
            insertar(
                l,
                &en_una_linea(titulo),
                &[
                    ("es_nota", &true),
                    ("en_notas", &true),
                    ("carpeta", &carpeta),
                    ("proyecto", &proyecto),
                ],
            )
        })
    }

    /// El título puede quedar vacío mientras se escribe otro. El de una subtarea
    /// no: es el texto de su casilla.
    pub fn renombrar(&mut self, id: Id, titulo: &str, ahora: &Momento) -> Resultado<Deshacer> {
        let titulo = en_una_linea(titulo);
        self.solo(ahora, |l| {
            let elemento = uno(l.conexion, id)?;
            let Some(hoja) = elemento.hoja else {
                return cambiar(l, id, &[("titulo", &titulo)]);
            };
            if titulo.is_empty() {
                return Err(Error::TextoVacio);
            }
            cambiar(
                l,
                id,
                &[("titulo", &super::casillas::titulo_limpio(&titulo))],
            )?;
            sincronia::reflejar(l, hoja)
        })
    }

    /// Se puede llamar mientras se escribe. En una tarea, sus casillas pasan a
    /// ser sus subtareas.
    pub fn guardar_texto(&mut self, id: Id, texto: &str, ahora: &Momento) -> Resultado<()> {
        self.solo(ahora, |l| {
            cambiar(l, id, &[("texto", &texto)])?;
            sincronia::leer_casillas(l, id)
        })?;
        Ok(())
    }

    /// Guarda lo escrito. Cada subtarea que se marcó o se desmarcó en el texto
    /// arrastra lo de abajo, igual que en una lista. Devuelve cuántas cambiaron
    /// así y cómo devolver todas a como estaban, sin perder lo escrito.
    pub fn escribir_texto(
        &mut self,
        id: Id,
        texto: &str,
        ahora: &Momento,
    ) -> Resultado<(Arrastradas, Deshacer)> {
        let antes = de_la_hoja(&self.conexion, id)?;
        self.guardar_texto(id, texto, ahora)?;
        if self.elemento(id)?.padre.is_some() {
            self.abrir_nota(id, ahora)?;
        }
        let hecha = |e: &Elemento| e.estado == Estado::Hecha;
        let mut tocadas = Vec::new();
        for nueva in de_la_hoja(&self.conexion, id)? {
            let vieja = antes.iter().find(|e| e.id == nueva.id);
            if let Some(vieja) = vieja.filter(|e| hecha(e) != hecha(&nueva)) {
                let abajo = descendientes(&self.conexion, nueva.id)?;
                if abajo.iter().any(|(_, e)| hecha(e) != hecha(&nueva)) {
                    tocadas.push((vieja, nueva.estado));
                }
            }
        }
        if tocadas.is_empty() {
            return Ok(Default::default());
        }
        self.anotar(ahora, |l| {
            // Vuelven un momento a como estaban, para que deshacer las incluya.
            let mut previa = Libreta::nueva(l.conexion, ahora);
            for (vieja, _) in &tocadas {
                let valores: [(&str, &dyn ToSql); 3] = [
                    ("estado", &vieja.estado),
                    ("hecha_dia", &vieja.hecha_dia),
                    ("tomada_en", &vieja.tomada_en),
                ];
                cambiar(&mut previa, vieja.id, &valores)?;
            }
            sincronia::reflejar(&mut previa, id)?;
            let mut cuantas = Arrastradas::default();
            for (vieja, estado) in tocadas {
                let n = poner_estado(l, vieja.id, estado)?;
                match estado {
                    Estado::Hecha => cuantas.hechas += n,
                    _ => cuantas.pendientes += n,
                }
            }
            Ok(cuantas)
        })
    }

    /// Cuántas subtareas cambiaron con ella.
    pub fn cambiar_estado(
        &mut self,
        id: Id,
        estado: Estado,
        ahora: &Momento,
    ) -> Resultado<(usize, Deshacer)> {
        self.anotar(ahora, |l| poner_estado(l, id, estado))
    }

    pub fn poner_proyecto(
        &mut self,
        id: Id,
        proyecto: Option<Id>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| cambiar(l, id, &[("proyecto", &proyecto)]))
    }

    pub fn poner_carpeta(
        &mut self,
        id: Id,
        carpeta: Option<Id>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| cambiar(l, id, &[("carpeta", &carpeta)]))
    }

    pub fn poner_friccion(
        &mut self,
        id: Id,
        friccion: Option<Friccion>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| cambiar(l, id, &[("friccion", &friccion)]))
    }

    /// Quitar la fecha quita también la hora.
    pub fn poner_fecha(&mut self, id: Id, fecha: Fecha, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let hora = uno(l.conexion, id)?.hora;
            poner_fecha(l, id, fecha, hora)
        })
    }

    pub fn poner_hora(
        &mut self,
        id: Id,
        hora: Option<NaiveTime>,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let fecha = uno(l.conexion, id)?.fecha;
            poner_fecha(l, id, con_dia(fecha, hora, ahora.dia), hora)
        })
    }

    /// La lleva a otro día, o la deja sin fecha. De un rango se mueve entero lo
    /// que haya desde `tomada_de`, el día por el que se tomó. Si estaba en
    /// proceso y ya no toca hoy, vuelve a pendiente.
    pub fn mover_a_dia(
        &mut self,
        id: Id,
        dia: Option<NaiveDate>,
        tomada_de: NaiveDate,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let mut elemento = uno(l.conexion, id)?;
            elemento.fecha = dia.map_or(Fecha::Sin, |dia| elemento.fecha.mover(tomada_de, dia));
            poner_fecha(l, id, elemento.fecha, elemento.hora)?;
            if elemento.estado == Estado::Proceso && !elemento.toca(ahora.dia, ahora.dia) {
                poner_estado(l, id, Estado::Pendiente)?;
            }
            Ok(())
        })
    }

    /// La pone justo antes o después de otra en «Mi orden».
    pub fn ordenar(
        &mut self,
        id: Id,
        otra: Id,
        despues: bool,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            if id == otra {
                return Ok(());
            }
            let mut lista = varios(l.conexion, "1", [])?;
            let sitio = |lista: &[Elemento], id| {
                let posicion = lista.iter().position(|e| e.id == id);
                posicion.ok_or(Error::NoExiste)
            };
            let movida = lista.remove(sitio(&lista, id)?);
            let lugar = sitio(&lista, otra)? + usize::from(despues);
            let siguiente = lista.get(lugar).map(|e| e.orden);
            let anterior = lugar.checked_sub(1).map(|i| lista[i].orden);
            let orden = match (anterior, siguiente) {
                (Some(antes), Some(luego)) => antes + (luego - antes) / 2,
                (Some(antes), None) => antes + PASO_ORDEN,
                (None, luego) => luego.unwrap_or(0) - PASO_ORDEN,
            };
            if anterior.is_none_or(|antes| antes < orden) {
                return cambiar(l, id, &[("orden", &orden)]);
            }
            // Ya no cabe nada en medio: se reparten todas de nuevo.
            lista.insert(lugar, movida);
            for (i, elemento) in (1..).zip(&lista) {
                cambiar(l, elemento.id, &[("orden", &(i * PASO_ORDEN))])?;
            }
            Ok(())
        })
    }

    /// Une una tarea a otra, con sus subtareas si caben. Solo dice que es parte
    /// de ella: ningún texto cambia, ni su título, su estado, su proyecto o su
    /// fecha. Si estaba en el texto de otra, sale de ahí.
    pub fn meter(&mut self, id: Id, en: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let (tarea, madre) = (uno(l.conexion, id)?, uno(l.conexion, en)?);
            let arriba = madres(l.conexion, &madre)?;
            let suyas = descendientes(l.conexion, id)?;
            cabe_dentro(&tarea, &suyas, &madre, &arriba)?;
            sincronia::arrancar(l, &tarea)?;
            unir(l, id, Some(en))?;
            // En otro nivel, sus casillas pueden volverse subtareas.
            sincronia::leer_casillas(l, id)
        })
    }

    /// Saca una subtarea: queda como una tarea más, con sus subtareas. Si estaba
    /// en un texto, sale de ahí con lo que tenía escrito debajo.
    pub fn sacar(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let tarea = uno(l.conexion, id)?;
            if tarea.padre.is_none() {
                return Ok(());
            }
            sincronia::arrancar(l, &tarea)?;
            quedar_aparte(l, id)
        })
    }

    /// Una nota pasa a ser una tarea, y sus casillas, subtareas.
    pub fn volver_tarea(
        &mut self,
        id: Id,
        detalles: Detalles,
        ahora: &Momento,
    ) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            cambiar(
                l,
                id,
                &[
                    ("es_nota", &false),
                    ("en_notas", &true),
                    ("proyecto", &detalles.proyecto),
                    ("friccion", &detalles.friccion),
                ],
            )?;
            let fecha = con_dia(detalles.fecha, detalles.hora, ahora.dia);
            poner_fecha(l, id, fecha, detalles.hora)?;
            sincronia::leer_casillas(l, id)
        })
    }

    /// Deja una tarea solo como nota. Guarda su fecha, su fricción y las
    /// subtareas de su texto por si vuelve a ser una tarea. Las unidas no están
    /// en el texto y no se verían en ninguna parte: quedan por su cuenta.
    pub fn volver_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let tarea = uno(l.conexion, id)?;
            if tarea.padre.is_some() {
                return Err(Error::Invalido(format!(
                    "“{}” es una subtarea: sácala antes",
                    tarea.titulo
                )));
            }
            let (suyas, unidas) = lo_suyo(l.conexion, id, |e| e.hoja.is_none())?;
            for unida in unidas {
                quedar_aparte(l, unida)?;
            }
            for suya in suyas.iter().filter(|e| e.estado == Estado::Proceso) {
                curso::soltar(l, suya.id)?;
            }
            cambiar(l, id, &[("es_nota", &true)])
        })
    }

    /// Que salga también en Notas sin dejar de ser una tarea.
    pub fn mostrar_en_notas(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| cambiar(l, id, &[("en_notas", &true)]))
    }

    /// Se abre en Notas, y desde ahí sale en su lista. Una subtarea sin nada
    /// escrito no: entra cuando alguien le escribe.
    pub fn abrir_nota(&mut self, id: Id, ahora: &Momento) -> Resultado<()> {
        let elemento = self.elemento(id)?;
        let entra = elemento.padre.is_none() || elemento.tiene_nota();
        if entra && !elemento.es_nota && !elemento.en_notas {
            self.mostrar_en_notas(id, ahora)?;
        }
        Ok(())
    }

    /// Borra la tarea o la nota, con las casillas de su texto. Una nota nunca se
    /// pierde con otra: las subtareas que tienen la suya, y las unidas, quedan
    /// aparte con lo que cuelga de ellas.
    pub fn borrar(&mut self, id: Id, ahora: &Momento) -> Resultado<Deshacer> {
        self.solo(ahora, |l| {
            let aparte = |e: &Elemento| e.hoja.is_none() || e.tiene_nota();
            let (mut suyas, otras) = lo_suyo(l.conexion, id, aparte)?;
            for otra in otras {
                let otra = uno(l.conexion, otra)?;
                sincronia::arrancar(l, &otra)?;
                quedar_aparte(l, otra.id)?;
            }
            // Al salir aquellas de los textos, las casillas se corrieron.
            for suya in &mut suyas {
                *suya = uno(l.conexion, suya.id)?;
            }
            sincronia::quitar_lineas(l, &suyas)?;
            for suya in &suyas {
                cambiar(l, suya.id, &[("borrado", &true)])?;
            }
            Ok(())
        })
    }

    /// Quita las que quedaron sin título ni texto, al salir de la pantalla.
    /// `salvo` es la que se va a abrir: una nota nueva nace vacía.
    pub fn borrar_vacias(&mut self, salvo: Option<Id>, ahora: &Momento) -> Resultado<()> {
        let vacias = varios(
            &self.conexion,
            "titulo = '' AND trim(texto, char(9, 10, 13, 32)) = '' AND NOT EXISTS (
                SELECT 1 FROM elementos hija WHERE hija.padre = elementos.id AND hija.borrado = 0)",
            [],
        )?;
        for vacia in vacias.iter().filter(|e| Some(e.id) != salvo) {
            self.borrar(vacia.id, ahora)?;
        }
        Ok(())
    }

    /// Las notas que contienen ese texto, sin distinguir tildes ni mayúsculas.
    /// Primero las que lo tienen en el título.
    pub fn buscar_notas(&self, texto: &str) -> Resultado<Vec<Hallazgo>> {
        let busca = plegar(texto.trim());
        if busca.is_empty() {
            return Ok(Vec::new());
        }
        let elementos = self.elementos()?;
        let mut halladas: Vec<Hallazgo> = reglas::notas(&elementos)
            .filter_map(|nota| {
                let en_titulo = plegar(&nota.titulo).contains(&busca);
                let fragmento = super::casillas::fragmento(&nota.texto, &busca, en_titulo)?;
                Some(Hallazgo {
                    id: nota.id,
                    titulo: nota.titulo.clone(),
                    en_titulo,
                    fragmento,
                })
            })
            .collect();
        halladas.sort_by_key(|hallazgo| !hallazgo.en_titulo);
        Ok(halladas)
    }

    /// Un cambio que solo devuelve cómo deshacerlo.
    pub(crate) fn solo(
        &mut self,
        ahora: &Momento,
        cambio: impl FnOnce(&mut Libreta) -> Resultado<()>,
    ) -> Resultado<Deshacer> {
        self.anotar(ahora, cambio).map(|((), deshacer)| deshacer)
    }
}

fn ultimo_nivel(tarea: &Elemento) -> Error {
    Error::Invalido(format!(
        "“{}” ya está en el tercer nivel: no lleva subtareas",
        tarea.titulo
    ))
}

/// Falla, y dice por qué, si una tarea no puede ir dentro de otra. `suyas` son
/// sus subtareas y `arriba`, las tareas que contienen a la otra.
fn cabe_dentro(
    tarea: &Elemento,
    suyas: &[(usize, Elemento)],
    madre: &Elemento,
    arriba: &[Elemento],
) -> Resultado<()> {
    if tarea.id == madre.id || tarea.es_nota || madre.es_nota {
        return Err(Error::NoExiste);
    }
    if tarea.titulo.is_empty() {
        return Err(Error::TextoVacio);
    }
    let hecha = std::iter::once(madre)
        .chain(arriba)
        .find(|e| e.estado == Estado::Hecha);
    let niveles = arriba.len() + 2 + suyas.iter().map(|(abajo, _)| *abajo).max().unwrap_or(0);
    let error = if tarea.padre == Some(madre.id) {
        format!("Ya está dentro de “{}”", madre.titulo)
    } else if arriba.iter().any(|e| e.id == tarea.id) {
        format!("“{}” ya está dentro de “{}”", madre.titulo, tarea.titulo)
    } else if let Some(hecha) = hecha {
        format!("“{}” ya está hecha", hecha.titulo)
    } else if arriba.len() + 2 > NIVELES {
        return Err(ultimo_nivel(madre));
    } else if niveles > NIVELES {
        let cuantos = if niveles == 4 { "cuatro" } else { "cinco" };
        format!(
            "“{}” trae subtareas: dentro de “{}” serían {cuantos} niveles, y caben tres",
            tarea.titulo, madre.titulo
        )
    } else {
        return Ok(());
    };
    Err(Error::Invalido(error))
}

/// Si la fila existe y no está borrada.
pub(super) fn existe(conexion: &Connection, id: Id) -> Resultado<bool> {
    let fila = conexion
        .prepare_cached("SELECT 1 FROM elementos WHERE id = ?1 AND borrado = 0")?
        .query_row([id], |_| Ok(()))
        .optional()?;
    Ok(fila.is_some())
}
