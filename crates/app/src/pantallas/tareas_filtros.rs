//! Qué tareas van en el tablero, en qué columna y en qué orden, y cuáles en
//! cada día del calendario.

use chrono::{Days, NaiveDate};
use nucleo::{
    Detalles, Elemento, Estado, Fecha, Friccion, Id, Proyecto,
    elementos::reglas::{self, Familia},
};

use super::tareas_selector::{
    esta_semana, lunes, nombre_estado, nombre_friccion, nombre_proyecto, proxima_semana,
};

/// Qué días muestra el tablero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rango {
    #[default]
    Hoy,
    Semana,
    Proxima,
    Todas,
    Sin,
}

impl Rango {
    pub const TODOS: [Self; 5] = [
        Self::Hoy,
        Self::Semana,
        Self::Proxima,
        Self::Todas,
        Self::Sin,
    ];

    pub fn clave(self) -> &'static str {
        match self {
            Self::Hoy => "hoy",
            Self::Semana => "semana",
            Self::Proxima => "proxima",
            Self::Todas => "todas",
            Self::Sin => "sin",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Hoy => "Hoy",
            Self::Semana => "Esta semana",
            Self::Proxima => "Próxima semana",
            Self::Todas => "Todas",
            Self::Sin => "Sin fecha",
        }
    }

    /// Las fechas con que nace una tarea al mirar esos días.
    pub fn fecha(self, hoy: NaiveDate) -> Fecha {
        match self {
            Self::Hoy => Fecha::Entrega(hoy),
            Self::Semana => esta_semana(hoy),
            Self::Proxima => proxima_semana(hoy),
            Self::Todas | Self::Sin => Fecha::Sin,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Grupo {
    #[default]
    Estado,
    Friccion,
    Proyecto,
}

impl Grupo {
    pub const TODOS: [Self; 3] = [Self::Estado, Self::Friccion, Self::Proyecto];

    pub fn clave(self) -> &'static str {
        match self {
            Self::Estado => "estado",
            Self::Friccion => "friccion",
            Self::Proyecto => "proyecto",
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Estado => "Por estado",
            Self::Friccion => "Por fricción",
            Self::Proyecto => "Por proyecto",
        }
    }
}

/// Lo que queda en una tarea al soltarla en una columna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Estado(Estado),
    Friccion(Option<Friccion>),
    Proyecto(Option<Id>),
    /// La columna de las que no tienen fecha, al lado de las demás.
    SinFecha,
}

impl Destino {
    pub fn clave(self) -> String {
        match self {
            Self::Estado(estado) => estado.clave().into(),
            Self::Friccion(friccion) => {
                format!("friccion-{}", friccion.map_or(0, Friccion::nivel))
            }
            Self::Proyecto(Some(id)) => format!("proyecto-{id}"),
            Self::Proyecto(None) => "sin-proyecto".into(),
            Self::SinFecha => "sin-fecha".into(),
        }
    }

    pub fn ya_es_de(self, tarea: &Elemento) -> bool {
        match self {
            Self::Estado(estado) => tarea.estado == estado,
            Self::Friccion(friccion) => tarea.friccion == friccion,
            Self::Proyecto(proyecto) => tarea.proyecto == proyecto,
            Self::SinFecha => tarea.fecha == Fecha::Sin,
        }
    }

    /// Con qué nace una tarea en esa columna.
    pub fn detalles(self, filtros: &Filtros, hoy: NaiveDate) -> Detalles {
        let mut detalles = Detalles {
            proyecto: filtros.proyecto,
            fecha: filtros.rango.fecha(hoy),
            ..Detalles::default()
        };
        match self {
            Self::Estado(estado) => {
                detalles.estado = estado;
                if estado == Estado::Hecha {
                    detalles.fecha = Fecha::Entrega(hoy);
                }
            }
            Self::Friccion(friccion) => detalles.friccion = friccion,
            Self::Proyecto(proyecto) => detalles.proyecto = proyecto,
            Self::SinFecha => detalles.fecha = Fecha::Sin,
        }
        detalles
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filtros {
    pub rango: Rango,
    pub grupo: Grupo,
    /// Solo las de ese proyecto.
    pub proyecto: Option<Id>,
    /// Que también se vean, aparte, las que no tienen fecha.
    pub sin_fecha: bool,
}

impl Filtros {
    /// En esos días no se ven ya las que no tienen fecha.
    pub fn puede_sin_fecha(&self) -> bool {
        !matches!(self.rango, Rango::Todas | Rango::Sin)
    }

    pub fn con_sin_fecha(&self) -> bool {
        self.sin_fecha && self.puede_sin_fecha()
    }

    /// La fecha que toma una tarea al pasar de la columna sin fecha a esa. En
    /// proceso y hecha se ven sin ella.
    pub fn fecha_al_pasar(&self, tarea: &Elemento, a: Destino, hoy: NaiveDate) -> Option<Fecha> {
        let sale =
            self.con_sin_fecha() && tarea.fecha == Fecha::Sin && tarea.estado == Estado::Pendiente;
        let sin_ella = matches!(
            a,
            Destino::SinFecha | Destino::Estado(Estado::Proceso | Estado::Hecha)
        );
        (sale && !sin_ella).then(|| self.rango.fecha(hoy))
    }
}

pub struct Columna<'a> {
    pub destino: Destino,
    pub nombre: String,
    pub tareas: Vec<&'a Elemento>,
}

/// Las tareas, con lo que hace falta para decidir dónde va cada una.
pub struct Lista<'a> {
    tareas: Vec<&'a Elemento>,
    familia: Familia<'a>,
    hoy: NaiveDate,
}

impl<'a> Lista<'a> {
    pub fn de(elementos: &'a [Elemento], hoy: NaiveDate) -> Self {
        Self {
            tareas: reglas::tareas(elementos).collect(),
            familia: Familia::de(elementos),
            hoy,
        }
    }

    pub fn madre(&self, tarea: &Elemento) -> Option<&'a Elemento> {
        self.familia.madre(tarea)
    }

    /// Le toca a esos días.
    fn en_rango(&self, tarea: &Elemento, rango: Rango) -> bool {
        let semana = |mas: u64| {
            let inicio = lunes(self.hoy) + Days::new(mas);
            (inicio, inicio + Days::new(6))
        };
        let entre = |(desde, hasta)| tarea.toca(desde, hasta);
        if tarea.estado == Estado::Hecha {
            let (desde, hasta) = semana(0);
            let dia = tarea.hecha_dia;
            return match rango {
                Rango::Todas => true,
                Rango::Semana => dia.is_some_and(|dia| desde <= dia && dia <= hasta),
                Rango::Proxima => false,
                Rango::Hoy | Rango::Sin => dia == Some(self.hoy),
            };
        }
        match rango {
            Rango::Hoy => tarea.vencida(self.hoy) || entre((self.hoy, self.hoy)),
            Rango::Semana => tarea.vencida(self.hoy) || entre(semana(0)),
            Rango::Proxima => entre(semana(7)),
            Rango::Todas => true,
            Rango::Sin => tarea.fecha == Fecha::Sin,
        }
    }

    fn se_ve(&self, tarea: &Elemento, rango: Rango) -> bool {
        tarea.estado == Estado::Proceso || self.en_rango(tarea, rango)
    }

    /// Una subtarea solo sale por su cuenta si está en proceso, si es de otro
    /// proyecto o si tiene fecha y no se ve ninguna de las que la contienen.
    fn en_tablero(&self, tarea: &Elemento, filtros: &Filtros) -> bool {
        let del_proyecto = filtros.proyecto.is_none() || tarea.proyecto == filtros.proyecto;
        if !del_proyecto || !self.se_ve(tarea, filtros.rango) {
            return false;
        }
        if tarea.padre.is_none() || tarea.estado == Estado::Proceso {
            return true;
        }
        if tarea.estado == Estado::Hecha {
            return false;
        }
        let por_proyecto = filtros.grupo == Grupo::Proyecto || filtros.proyecto.is_some();
        let mut madres = self.familia.madres(tarea);
        let de_otro = |madre: &Elemento| tarea.proyecto != madre.proyecto;
        if por_proyecto && madres.all(de_otro) {
            return true;
        }
        let escondida =
            |madre: &Elemento| madre.estado != Estado::Hecha && !self.se_ve(madre, filtros.rango);
        tarea.fecha != Fecha::Sin && self.familia.madres(tarea).all(escondida)
    }

    /// Primero lo que quedó de antes; luego, por fecha.
    fn ordenar(&self, mut tareas: Vec<&'a Elemento>) -> Vec<&'a Elemento> {
        tareas.sort_by_key(|t| {
            let dia = t.fecha.primer_dia().unwrap_or(NaiveDate::MAX);
            (!t.vencida(self.hoy), dia)
        });
        tareas
    }

    pub fn columnas(&self, filtros: &Filtros, proyectos: &[Proyecto]) -> Vec<Columna<'a>> {
        let destinos: Vec<(Destino, String)> = match filtros.grupo {
            Grupo::Estado => Estado::TODOS
                .into_iter()
                .map(|e| (Destino::Estado(e), nombre_estado(e).into()))
                .collect(),
            Grupo::Friccion => Friccion::TODAS
                .into_iter()
                .map(|f| (Destino::Friccion(Some(f)), nombre_friccion(f).into()))
                .chain([(Destino::Friccion(None), "Sin indicar".into())])
                .collect(),
            Grupo::Proyecto => proyectos
                .iter()
                .map(|p| (Destino::Proyecto(Some(p.id)), nombre_proyecto(p)))
                .chain([(Destino::Proyecto(None), "Sin proyecto".into())])
                .filter(|(destino, _)| {
                    filtros.proyecto.is_none() || *destino == Destino::Proyecto(filtros.proyecto)
                })
                .collect(),
        };
        let vistas: Vec<_> = self
            .tareas
            .iter()
            .copied()
            .filter(|t| self.en_tablero(t, filtros))
            .collect();
        let sueltas = filtros.con_sin_fecha().then(|| {
            let mut tareas = self.sin_fecha(filtros.proyecto);
            // Las que están en proceso ya se ven en las demás columnas.
            tareas.retain(|t| t.estado == Estado::Pendiente);
            Columna {
                destino: Destino::SinFecha,
                nombre: Rango::Sin.nombre().into(),
                tareas,
            }
        });
        let demas = destinos.into_iter().map(|(destino, nombre)| {
            let suyas = vistas.iter().copied().filter(|t| match destino {
                Destino::Estado(_) => destino.ya_es_de(t),
                Destino::Proyecto(None) => {
                    t.estado != Estado::Hecha && !proyectos.iter().any(|p| Some(p.id) == t.proyecto)
                }
                _ => t.estado != Estado::Hecha && destino.ya_es_de(t),
            });
            Columna {
                destino,
                nombre,
                tareas: self.ordenar(suyas.collect()),
            }
        });
        sueltas.into_iter().chain(demas).collect()
    }

    /// Cuántas pendientes hay en esos días, para el menú.
    pub fn cuenta_rango(&self, rango: Rango, proyecto: Option<Id>) -> usize {
        self.tareas
            .iter()
            .filter(|t| t.padre.is_none() && t.estado == Estado::Pendiente)
            .filter(|t| proyecto.is_none() || t.proyecto == proyecto)
            .filter(|t| self.en_rango(t, rango))
            .count()
    }

    /// Cuántas faltan en un proyecto, o en todos.
    pub fn cuenta_proyecto(&self, proyecto: Option<Id>) -> usize {
        self.tareas
            .iter()
            .filter(|t| t.padre.is_none() && t.estado != Estado::Hecha)
            .filter(|t| proyecto.is_none() || t.proyecto == proyecto)
            .count()
    }

    // Calendario

    /// Las que ocupan un sitio por su cuenta.
    fn del_calendario(&self, proyecto: Option<Id>) -> impl Iterator<Item = &'a Elemento> {
        self.tareas
            .iter()
            .copied()
            .filter(|t| t.padre.is_none() || t.fecha != Fecha::Sin)
            .filter(move |t| proyecto.is_none() || t.proyecto == proyecto)
    }

    /// Las de un solo día. Lo que quedó de antes va hoy; las hechas, al final.
    pub fn del_dia(&self, dia: NaiveDate, proyecto: Option<Id>) -> Vec<&'a Elemento> {
        let mut tareas: Vec<_> = self
            .del_calendario(proyecto)
            .filter(|t| !t.fecha.es_rango())
            .filter(|t| t.toca(dia, dia) || dia == self.hoy && t.vencida(self.hoy))
            .collect();
        tareas.sort_by_key(|t| (t.estado == Estado::Hecha, t.hora.is_none(), t.hora));
        tareas
    }

    pub fn sin_fecha(&self, proyecto: Option<Id>) -> Vec<&'a Elemento> {
        self.del_calendario(proyecto)
            .filter(|t| t.padre.is_none() && t.estado != Estado::Hecha && t.fecha == Fecha::Sin)
            .collect()
    }

    pub fn carga(&self, dia: NaiveDate) -> usize {
        let con_dia: Vec<_> = self.del_calendario(None).collect();
        reglas::carga(&con_dia, dia, self.hoy)
    }

    /// Las de varios días que pasan por esa semana, cada una en una fila donde
    /// no choca con otra.
    pub fn barras(&self, lunes: NaiveDate, proyecto: Option<Id>) -> Vec<Barra<'a>> {
        let domingo = lunes + Days::new(6);
        let mut tareas: Vec<_> = self
            .del_calendario(proyecto)
            .filter_map(|tarea| match tarea.fecha {
                Fecha::Rango { inicio, fin } if inicio <= domingo && fin >= lunes => {
                    Some((inicio, fin, tarea))
                }
                _ => None,
            })
            .collect();
        tareas.sort_by_key(|(inicio, fin, _)| (*inicio, std::cmp::Reverse(*fin)));
        let mut filas: Vec<NaiveDate> = Vec::new();
        tareas
            .into_iter()
            .map(|(inicio, fin, tarea)| {
                let (desde, hasta) = (inicio.max(lunes), fin.min(domingo));
                let libre = filas.iter().position(|ocupada| *ocupada < desde);
                let fila = libre.unwrap_or(filas.len());
                if fila == filas.len() {
                    filas.push(hasta);
                } else {
                    filas[fila] = hasta;
                }
                Barra {
                    tarea,
                    desde,
                    hasta,
                    fila,
                }
            })
            .collect()
    }
}

/// Una tarea de varios días en una semana.
#[derive(Debug, PartialEq)]
pub struct Barra<'a> {
    pub tarea: &'a Elemento,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    pub fila: usize,
}

pub fn filas(barras: &[Barra]) -> usize {
    barras.iter().map(|b| b.fila + 1).max().unwrap_or(0)
}

#[cfg(test)]
mod pruebas {
    use nucleo::{Almacen, Momento};

    use super::*;
    use crate::reloj;

    struct Mundo {
        almacen: Almacen,
        ahora: Momento,
    }

    impl Mundo {
        fn nuevo() -> Self {
            Self {
                almacen: Almacen::en_memoria().unwrap(),
                ahora: reloj::ahora(),
            }
        }

        /// Días desde el lunes de esta semana.
        fn dia(&self, mas: u64) -> NaiveDate {
            lunes(self.ahora.dia) + Days::new(mas)
        }

        fn crear(&mut self, titulo: &str, detalles: Detalles) -> Id {
            let creada = self.almacen.crear_tarea(titulo, detalles, &self.ahora);
            creada.unwrap().0
        }

        fn con_fecha(&mut self, titulo: &str, fecha: Fecha) -> Id {
            self.crear(
                titulo,
                Detalles {
                    fecha,
                    ..Detalles::default()
                },
            )
        }

        /// Los títulos de cada columna, mirando desde ese día.
        fn tablero(&self, filtros: Filtros, hoy: NaiveDate) -> Vec<Vec<String>> {
            let elementos = self.almacen.elementos().unwrap();
            let proyectos = self.almacen.proyectos().unwrap();
            let lista = Lista::de(&elementos, hoy);
            let titulos = |c: Columna| c.tareas.iter().map(|t| t.titulo.clone()).collect();
            let columnas = lista.columnas(&filtros, &proyectos);
            columnas.into_iter().map(titulos).collect()
        }
    }

    #[test]
    fn hoy_muestra_lo_de_antes_primero_y_lo_que_esta_en_proceso() {
        let mut m = Mundo::nuevo();
        let hoy = m.dia(2);
        m.con_fecha("Hoy", Fecha::Entrega(hoy));
        m.con_fecha("Mañana", Fecha::Entrega(m.dia(3)));
        m.con_fecha("De antes", Fecha::Entrega(m.dia(1)));
        m.con_fecha("Sin fecha", Fecha::Sin);
        let detalles = Detalles {
            estado: Estado::Proceso,
            fecha: Fecha::Entrega(m.dia(9)),
            ..Detalles::default()
        };
        m.crear("En curso", detalles);
        let columnas = m.tablero(Filtros::default(), hoy);
        assert_eq!(columnas[0], ["De antes", "Hoy"]);
        assert_eq!(columnas[1], ["En curso"]);
        assert!(columnas[2].is_empty());

        let ver = |rango| {
            let filtros = Filtros {
                rango,
                ..Filtros::default()
            };
            m.tablero(filtros, hoy)[0].clone()
        };
        assert_eq!(ver(Rango::Semana), ["De antes", "Hoy", "Mañana"]);
        assert!(ver(Rango::Proxima).is_empty());
        assert_eq!(ver(Rango::Sin), ["Sin fecha"]);
        assert_eq!(ver(Rango::Todas).len(), 4);
    }

    #[test]
    fn una_subtarea_sale_sola_solo_si_su_tarea_no_se_ve() {
        let mut m = Mundo::nuevo();
        let hoy = m.dia(0);
        let ahora = m.ahora;
        let madre = m.con_fecha("Madre", Fecha::Entrega(m.dia(20)));
        let (hija, _) = m.almacen.crear_subtarea(madre, "Hija", &ahora).unwrap();
        assert!(m.tablero(Filtros::default(), hoy)[0].is_empty());
        let entrega = Fecha::Entrega(hoy);
        m.almacen.poner_fecha(hija, entrega, &ahora).unwrap();
        assert_eq!(m.tablero(Filtros::default(), hoy)[0], ["Hija"]);
        m.almacen.poner_fecha(madre, entrega, &ahora).unwrap();
        assert_eq!(m.tablero(Filtros::default(), hoy)[0], ["Madre"]);

        // Y lo mismo la que está dentro de una subtarea.
        let (nieta, _) = m.almacen.crear_subtarea(hija, "Nieta", &ahora).unwrap();
        m.almacen.poner_fecha(nieta, entrega, &ahora).unwrap();
        m.almacen.poner_fecha(hija, Fecha::Sin, &ahora).unwrap();
        assert_eq!(m.tablero(Filtros::default(), hoy)[0], ["Madre"]);
        m.almacen.poner_fecha(madre, Fecha::Sin, &ahora).unwrap();
        assert_eq!(m.tablero(Filtros::default(), hoy)[0], ["Nieta"]);
    }

    #[test]
    fn las_que_no_tienen_fecha_van_aparte_y_al_salir_toman_la_que_se_mira() {
        let mut m = Mundo::nuevo();
        let hoy = m.dia(0);
        m.con_fecha("Hoy", Fecha::Entrega(hoy));
        let suelta = m.con_fecha("Suelta", Fecha::Sin);
        let proceso = Detalles {
            estado: Estado::Proceso,
            ..Detalles::default()
        };
        m.crear("En curso", proceso);
        let mut filtros = Filtros {
            sin_fecha: true,
            ..Filtros::default()
        };
        let columnas = m.tablero(filtros, hoy);
        assert_eq!(columnas.len(), 4);
        assert_eq!(columnas[..2], [["Suelta"], ["Hoy"]]);
        assert_eq!(columnas[2], ["En curso"]);
        let suelta = m.almacen.elemento(suelta).unwrap();
        let al_pasar = |a| filtros.fecha_al_pasar(&suelta, a, hoy);
        let pendiente = Destino::Estado(Estado::Pendiente);
        assert_eq!(al_pasar(pendiente), Some(Fecha::Entrega(hoy)));
        assert_eq!(al_pasar(Destino::Estado(Estado::Proceso)), None);
        assert_eq!(al_pasar(Destino::SinFecha), None);
        // Si ya se ven con las demás, no hacen falta aparte.
        for rango in [Rango::Todas, Rango::Sin] {
            filtros.rango = rango;
            assert_eq!(m.tablero(filtros, hoy).len(), 3);
            assert_eq!(filtros.fecha_al_pasar(&suelta, pendiente, hoy), None);
        }
    }

    #[test]
    fn por_proyecto_cada_una_va_en_la_suya_y_las_hechas_no_salen() {
        let mut m = Mundo::nuevo();
        let hoy = m.ahora.dia;
        let (moon, _) = m.almacen.crear_proyecto("Moon", &m.ahora).unwrap();
        let detalles = Detalles {
            proyecto: Some(moon),
            fecha: Fecha::Entrega(hoy),
            ..Detalles::default()
        };
        m.crear("Suya", detalles);
        m.con_fecha("Suelta", Fecha::Entrega(hoy));
        let hecha = Detalles {
            estado: Estado::Hecha,
            ..detalles
        };
        m.crear("Hecha", hecha);
        let mut filtros = Filtros {
            grupo: Grupo::Proyecto,
            ..Filtros::default()
        };
        assert_eq!(m.tablero(filtros, hoy), [["Suya"], ["Suelta"]]);
        filtros.proyecto = Some(moon);
        assert_eq!(m.tablero(filtros, hoy), [["Suya"]]);
        filtros.grupo = Grupo::Estado;
        let columnas = m.tablero(filtros, hoy);
        assert_eq!(
            (&columnas[0][0], &columnas[2][0]),
            (&"Suya".into(), &"Hecha".into())
        );
    }

    #[test]
    fn las_barras_que_chocan_van_en_filas_distintas() {
        let mut m = Mundo::nuevo();
        let (a, b, c) = (
            Fecha::rango(m.dia(0), m.dia(4)),
            Fecha::rango(m.dia(1), m.dia(3)),
            Fecha::rango(m.dia(5), m.dia(9)),
        );
        m.con_fecha("Tercera", c);
        m.con_fecha("Segunda", b);
        m.con_fecha("Primera", a);
        let elementos = m.almacen.elementos().unwrap();
        let lista = Lista::de(&elementos, m.ahora.dia);
        let semana = lista.barras(m.dia(0), None);
        let filas_de: Vec<_> = semana
            .iter()
            .map(|b| (b.tarea.titulo.as_str(), b.fila, b.hasta))
            .collect();
        let esperado = [
            ("Primera", 0, m.dia(4)),
            ("Segunda", 1, m.dia(3)),
            ("Tercera", 0, m.dia(6)),
        ];
        assert_eq!(filas_de, esperado);
        assert_eq!(filas(&semana), 2);
        let siguiente = lista.barras(m.dia(7), None);
        assert_eq!(
            (siguiente[0].desde, siguiente[0].hasta),
            (m.dia(7), m.dia(9))
        );
        // Un rango no es de un solo día.
        assert!(lista.del_dia(m.dia(1), None).is_empty());
    }
}
