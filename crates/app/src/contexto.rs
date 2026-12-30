use std::{
    cell::{Cell, RefCell},
    fmt::Display,
    rc::Rc,
    time::Duration,
};

use nucleo::{Almacen, Deshacer, EnProceso, Id, Momento};
use slint::{ComponentHandle, Timer, TimerMode, Weak};

use crate::{DatosAviso, Navegacion, Seccion, VentanaPrincipal, reloj};

type Refresco = Box<dyn Fn(&VentanaPrincipal, &mut Almacen, &Momento) -> nucleo::Resultado<()>>;
type Llegada = Rc<dyn Fn(&VentanaPrincipal, Option<Id>)>;

const AVISO: Duration = Duration::from_millis(2600);
/// Con algo que tocar se queda más.
const AVISO_CON_ACCION: Duration = Duration::from_secs(6);

/// Lo que comparten las pantallas: los datos, la ventana, la navegación y el
/// aviso.
#[derive(Clone)]
pub struct Contexto(Rc<Interior>);

struct Interior {
    almacen: RefCell<Almacen>,
    ventana: Weak<VentanaPrincipal>,
    refrescos: RefCell<Vec<Refresco>>,
    llegadas: RefCell<Vec<(Seccion, Llegada)>>,
    /// La que se mira de las que están en proceso.
    elegida: Cell<Option<Id>>,
    accion: RefCell<Option<Accion>>,
    aviso: Timer,
}

enum Accion {
    Deshacer(Deshacer),
    Ver(Box<dyn FnOnce()>),
}

impl Contexto {
    pub fn nuevo(almacen: Almacen, ventana: &VentanaPrincipal) -> Self {
        let ctx = Self(Rc::new(Interior {
            almacen: RefCell::new(almacen),
            ventana: ventana.as_weak(),
            refrescos: RefCell::default(),
            llegadas: RefCell::default(),
            elegida: Cell::default(),
            accion: RefCell::default(),
            aviso: Timer::default(),
        }));
        let navegacion = ventana.global::<Navegacion>();
        let c = ctx.clone();
        navegacion.on_ir(move |seccion| c.ir(seccion, None));
        let c = ctx.clone();
        navegacion.on_abrir(move |seccion, id| c.ir(seccion, id.parse().ok()));
        let c = ctx.clone();
        ventana
            .global::<DatosAviso>()
            .on_tocar_accion(move || c.tocar_accion());
        ctx
    }

    // Datos

    /// Registra cómo pasar los datos a la ventana. Se llama al abrir, al
    /// cambiar de pantalla, tras cada cambio y cada 30 segundos, así que no debe
    /// pisar lo que se está escribiendo.
    pub fn al_refrescar(
        &self,
        refresco: impl Fn(&VentanaPrincipal, &mut Almacen, &Momento) -> nucleo::Resultado<()> + 'static,
    ) {
        self.0.refrescos.borrow_mut().push(Box::new(refresco));
    }

    pub fn refrescar(&self) {
        let Some(ventana) = self.0.ventana.upgrade() else {
            return;
        };
        let ahora = reloj::ahora();
        for refresco in self.0.refrescos.borrow().iter() {
            let resultado = refresco(&ventana, &mut self.0.almacen.borrow_mut(), &ahora);
            if let Err(error) = resultado {
                self.avisar(error);
            }
        }
    }

    /// Solo lee. Si falla, lo dice en el aviso y devuelve `None`.
    pub fn leer<T>(
        &self,
        lectura: impl FnOnce(&Almacen, &Momento) -> nucleo::Resultado<T>,
    ) -> Option<T> {
        let resultado = lectura(&self.0.almacen.borrow(), &reloj::ahora());
        resultado.map_err(|error| self.avisar(error)).ok()
    }

    /// Hace un cambio y refresca todas las pantallas. Si falla, lo dice en el
    /// aviso y devuelve `None`.
    pub fn cambiar<T>(
        &self,
        cambio: impl FnOnce(&mut Almacen, &Momento) -> nucleo::Resultado<T>,
    ) -> Option<T> {
        let resultado = cambio(&mut self.0.almacen.borrow_mut(), &reloj::ahora());
        match resultado {
            Ok(valor) => {
                self.refrescar();
                Some(valor)
            }
            Err(error) => {
                self.avisar(error);
                None
            }
        }
    }

    // En proceso

    /// Pone algo en proceso y lo deja elegido. Falso si ya no cabe.
    pub fn tomar(&self, id: Id) -> bool {
        let anterior = self.0.elegida.replace(Some(id));
        let cabe = self.cambiar(|almacen, ahora| almacen.tomar(id, ahora));
        if cabe.is_none() {
            self.0.elegida.set(anterior);
        }
        cabe.is_some()
    }

    /// La que se mira: la última que se eligió o, si ya no está, la primera.
    pub fn elegida<'a>(&self, en_proceso: &'a [EnProceso]) -> Option<&'a EnProceso> {
        let elegida = self.0.elegida.get();
        en_proceso
            .iter()
            .find(|una| Some(una.id) == elegida)
            .or(en_proceso.first())
    }

    // Navegación

    /// Registra qué hace una pantalla cuando se llega a ella, con el elemento
    /// que debe abrir. También se llama si ya se estaba ahí.
    pub fn al_llegar(
        &self,
        seccion: Seccion,
        llegada: impl Fn(&VentanaPrincipal, Option<Id>) + 'static,
    ) {
        self.0
            .llegadas
            .borrow_mut()
            .push((seccion, Rc::new(llegada)));
    }

    pub fn ir(&self, seccion: Seccion, abrir: Option<Id>) {
        let Some(ventana) = self.0.ventana.upgrade() else {
            return;
        };
        // Las notas y tareas que quedaron sin nada escrito no se conservan.
        let limpieza = self
            .0
            .almacen
            .borrow_mut()
            .borrar_vacias(abrir, &reloj::ahora());
        if let Err(error) = limpieza {
            self.avisar(error);
        }
        let llegadas = self.0.llegadas.borrow().clone();
        for (_, llegada) in llegadas.iter().filter(|(suya, _)| *suya == seccion) {
            llegada(&ventana, abrir);
        }
        ventana.global::<Navegacion>().set_seccion(seccion);
        self.refrescar();
    }

    // Aviso

    pub fn avisar(&self, texto: impl Display) {
        self.mostrar(texto, None);
    }

    /// Un aviso con «Deshacer». Sin nada que deshacer, queda en aviso simple.
    #[allow(dead_code, reason = "lo usan las pantallas")]
    pub fn avisar_deshacer(&self, texto: impl Display, cambio: Deshacer) {
        let accion = (!cambio.vacio()).then_some(Accion::Deshacer(cambio));
        self.mostrar(texto, accion);
    }

    /// Un aviso con «Ver», que lleva a lo que cambió.
    #[allow(dead_code, reason = "lo usan las pantallas")]
    pub fn avisar_ver(&self, texto: impl Display, ver: impl FnOnce() + 'static) {
        self.mostrar(texto, Some(Accion::Ver(Box::new(ver))));
    }

    fn mostrar(&self, texto: impl Display, accion: Option<Accion>) {
        let Some(ventana) = self.0.ventana.upgrade() else {
            return;
        };
        let (nombre, dura) = match accion {
            None => ("", AVISO),
            Some(Accion::Deshacer(_)) => ("Deshacer", AVISO_CON_ACCION),
            Some(Accion::Ver(_)) => ("Ver", AVISO_CON_ACCION),
        };
        self.0.accion.replace(accion);
        let datos = ventana.global::<DatosAviso>();
        datos.set_texto(texto.to_string().into());
        datos.set_accion(nombre.into());
        datos.set_visto(true);
        let ctx = self.clone();
        self.0
            .aviso
            .start(TimerMode::SingleShot, dura, move || ctx.callar());
    }

    fn callar(&self) {
        self.0.accion.take();
        if let Some(ventana) = self.0.ventana.upgrade() {
            ventana.global::<DatosAviso>().set_visto(false);
        }
    }

    fn tocar_accion(&self) {
        let accion = self.0.accion.take();
        self.callar();
        match accion {
            Some(Accion::Deshacer(cambio)) => {
                self.cambiar(|almacen, ahora| almacen.deshacer(&cambio, ahora));
            }
            Some(Accion::Ver(ver)) => ver(),
            None => {}
        }
    }
}
