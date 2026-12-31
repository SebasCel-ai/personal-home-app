use std::{
    cell::{Cell, RefCell},
    fmt::Display,
    rc::Rc,
    time::Duration,
};

use nucleo::{Almacen, Deshacer, EnProceso, Error, Id, Momento};
use slint::{ComponentHandle, Timer, TimerMode, Weak};

use crate::{DatosAviso, Navegacion, Pulso, Seccion, VentanaPrincipal, bloqueo, movimiento, reloj};

type Refresco = Box<dyn Fn(&VentanaPrincipal, &mut Almacen, &Momento) -> nucleo::Resultado<()>>;
type Llegada = Rc<dyn Fn(&VentanaPrincipal, Option<Id>)>;
type Escribir = Box<dyn Fn(&mut Almacen, &str, &Momento) -> nucleo::Resultado<()>>;

const AVISO: Duration = Duration::from_millis(2600);
/// Con algo que tocar se queda más.
const AVISO_CON_ACCION: Duration = Duration::from_secs(6);
/// Lo escrito se guarda este rato después de la última tecla.
const PAUSA: Duration = Duration::from_millis(400);
/// Y, si no se deja de escribir, este rato después de la primera.
const TOPE: Duration = Duration::from_secs(2);
/// Cada cuánto se reintenta lo que no se pudo guardar.
const REINTENTO: Duration = Duration::from_secs(5);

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
    /// Cuánto se queda el aviso de ahora.
    dura: Cell<Duration>,
    /// La ventana no está minimizada ni oculta.
    se_ve: Cell<bool>,
    /// Lo que cada pantalla termina antes de cerrar.
    cierres: RefCell<Vec<Rc<dyn Fn()>>>,
    por_guardar: RefCell<Vec<PorGuardar>>,
    /// Se guardó algo que las pantallas aún no muestran.
    atrasada: Cell<bool>,
    /// Ya se dijo que cerrar otra vez descarta lo que no se pudo guardar.
    aviso_de_cierre: Cell<bool>,
    pausa: Timer,
    tope: Timer,
}

/// Algo que se está escribiendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escrito {
    Titulo,
    Texto,
}

struct PorGuardar {
    id: Id,
    que: Escrito,
    texto: String,
    escribir: Escribir,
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
            dura: Cell::default(),
            se_ve: Cell::new(true),
            cierres: RefCell::default(),
            por_guardar: RefCell::default(),
            atrasada: Cell::default(),
            aviso_de_cierre: Cell::default(),
            pausa: Timer::default(),
            tope: Timer::default(),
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
        movimiento::conectar(ventana);
        let c = ctx.clone();
        ventana.on_cerrando(move || {
            c.terminar_campos();
            c.guardar();
        });
        ctx
    }

    /// Cierra la base al salir. Las pantallas guardan copias del contexto y nunca
    /// se sueltan, así que no se cerraría sola. Después no hay que guardar nada.
    pub fn cerrar(&self) {
        if let (Ok(mut almacen), Ok(vacio)) =
            (self.0.almacen.try_borrow_mut(), Almacen::en_memoria())
        {
            // Si no puede, lo aparte se junta la próxima vez que abra.
            let _ = std::mem::replace(&mut *almacen, vacio).cerrar();
        }
    }

    // Ventana

    /// Si la ventana no está minimizada, oculta ni en otro escritorio.
    pub fn se_ve(&self) -> bool {
        self.0.se_ve.get()
    }

    /// Nota si la ventana se escondió o volvió. Se llama cada segundo y al
    /// minimizarla o darle el foco.
    pub fn mirar_ventana(&self) {
        movimiento::conservar();
        let Some(ventana) = self.0.ventana.upgrade() else {
            return;
        };
        let ventana = ventana.window();
        if !ventana.is_visible() {
            self.poner_a_la_vista(false);
        } else if let Some(suya) = bloqueo::numero(ventana) {
            self.poner_a_la_vista(suya.a_la_vista());
        }
    }

    pub fn poner_a_la_vista(&self, se_ve: bool) {
        if self.0.se_ve.replace(se_ve) == se_ve {
            return;
        }
        if let Some(ventana) = self.0.ventana.upgrade() {
            ventana.global::<Pulso>().set_a_la_vista(se_ve);
        }
        if se_ve {
            self.refrescar();
            self.contar_aviso();
        }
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
        self.guardar();
        self.0.atrasada.set(false);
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
        self.guardar();
        let resultado = lectura(&self.0.almacen.borrow(), &reloj::ahora());
        resultado.map_err(|error| self.avisar(error)).ok()
    }

    /// Hace un cambio y refresca todas las pantallas. Si falla, lo dice en el
    /// aviso y devuelve `None`. Antes guarda lo escrito; si no puede, no hace el
    /// cambio, porque el texto que falta lo borraría al guardarse después.
    pub fn cambiar<T>(
        &self,
        cambio: impl FnOnce(&mut Almacen, &Momento) -> nucleo::Resultado<T>,
    ) -> Option<T> {
        if !self.guardar() {
            return None;
        }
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

    // Lo que se está escribiendo

    /// Registra cómo guardar un campo que solo se guarda al dejarlo, para no
    /// perderlo si se cierra la app sin salir de él.
    pub fn al_cerrar(&self, terminar: impl Fn() + 'static) {
        self.0.cierres.borrow_mut().push(Rc::new(terminar));
    }

    fn terminar_campos(&self) {
        let cierres = self.0.cierres.borrow().clone();
        for terminar in cierres {
            terminar();
        }
    }

    /// Guarda dentro de un momento, para no trabar la escritura. Lo último que
    /// llega de un mismo título o texto reemplaza a lo anterior. Toda lectura,
    /// cambio o refresco lo guarda antes, así que nadie ve la base atrasada.
    pub fn escribir(
        &self,
        id: Id,
        que: Escrito,
        texto: String,
        escribir: impl Fn(&mut Almacen, &str, &Momento) -> nucleo::Resultado<()> + 'static,
    ) {
        let nuevo = PorGuardar {
            id,
            que,
            texto,
            escribir: Box::new(escribir),
        };
        {
            let mut por_guardar = self.0.por_guardar.borrow_mut();
            match por_guardar.iter_mut().find(|p| (p.id, p.que) == (id, que)) {
                Some(viejo) => *viejo = nuevo,
                None => por_guardar.push(nuevo),
            }
        }
        self.guardar_en(&self.0.pausa, PAUSA);
        if !self.0.tope.running() {
            self.guardar_en(&self.0.tope, TOPE);
        }
    }

    /// Lo escrito que todavía no está en la base. En un refresco solo hay algo
    /// si no se pudo guardar.
    pub fn sin_guardar(&self, id: Id, que: Escrito) -> Option<String> {
        let por_guardar = self.0.por_guardar.borrow();
        let suyo = por_guardar.iter().find(|p| (p.id, p.que) == (id, que));
        suyo.map(|p| p.texto.clone())
    }

    /// Guarda ya lo que falte. Lo que falla se conserva, se dice en el aviso y
    /// se reintenta; entonces devuelve falso.
    pub fn guardar(&self) -> bool {
        if self.0.por_guardar.borrow().is_empty() {
            return true;
        }
        // Si alguien está usando los datos, lo guardará la espera.
        let Ok(mut almacen) = self.0.almacen.try_borrow_mut() else {
            return false;
        };
        let ahora = reloj::ahora();
        let mut fallo = None;
        let mut quedan = self.0.por_guardar.take();
        quedan.retain(|p| match (p.escribir)(&mut almacen, &p.texto, &ahora) {
            Ok(()) => {
                self.0.atrasada.set(true);
                false
            }
            Err(error) => {
                // Si ya no existe, no hay dónde guardarlo.
                let queda = !matches!(error, Error::NoExiste);
                fallo = Some(error);
                queda
            }
        });
        drop(almacen);
        let guardado = quedan.is_empty();
        self.0.por_guardar.replace(quedan);
        if let Some(error) = fallo {
            self.avisar(format!("No se guardó lo último que escribiste. {error}"));
        }
        if guardado {
            self.0.aviso_de_cierre.set(false);
            self.0.tope.stop();
        } else {
            self.0.pausa.stop();
            self.guardar_en(&self.0.tope, REINTENTO);
        }
        guardado
    }

    /// Si la app se puede cerrar. Con algo sin guardar lo dice y no la deja,
    /// salvo que se insista.
    pub fn puede_cerrar(&self) -> bool {
        self.terminar_campos();
        if self.guardar() || self.0.aviso_de_cierre.replace(true) {
            return true;
        }
        self.avisar("No se guardó lo último que escribiste. Cierra otra vez para salir sin eso");
        false
    }

    fn guardar_en(&self, espera: &Timer, cuanto: Duration) {
        let ctx = self.clone();
        espera.start(TimerMode::SingleShot, cuanto, move || {
            ctx.guardar();
            if ctx.0.atrasada.get() {
                ctx.refrescar();
            }
        });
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
        // Las notas y tareas que quedaron sin nada escrito no se conservan. Si no
        // se pudo guardar lo escrito, no se sabe cuáles son.
        if self.guardar() {
            let limpieza = self
                .0
                .almacen
                .borrow_mut()
                .borrar_vacias(abrir, &reloj::ahora());
            if let Err(error) = limpieza {
                self.avisar(error);
            }
        }
        let llegadas = self.0.llegadas.borrow().clone();
        for (_, llegada) in llegadas.iter().filter(|(suya, _)| *suya == seccion) {
            llegada(&ventana, abrir);
        }
        let navegacion = ventana.global::<Navegacion>();
        let antes = navegacion.get_seccion();
        if antes != seccion {
            navegacion.set_baja(seccion as i32 > antes as i32);
        }
        navegacion.set_seccion(seccion);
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
        self.0.dura.set(dura);
        self.contar_aviso();
    }

    /// El aviso se va solo. Con la ventana escondida espera a que se vea.
    fn contar_aviso(&self) {
        if !self.se_ve() {
            return self.0.aviso.stop();
        }
        let (ctx, dura) = (self.clone(), self.0.dura.get());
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

    /// La base tal como está, sin guardar antes lo escrito.
    #[cfg(test)]
    pub fn base<T>(&self, lectura: impl FnOnce(&Almacen) -> T) -> T {
        lectura(&self.0.almacen.borrow())
    }

    pub fn tocar_accion(&self) {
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
