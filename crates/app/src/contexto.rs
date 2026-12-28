use std::{cell::RefCell, fmt::Display, rc::Rc};

use nucleo::{Almacen, Momento};
use slint::{ComponentHandle, Weak};

use crate::VentanaPrincipal;

type Refresco = Box<dyn Fn(&VentanaPrincipal, &mut Almacen, &Momento) -> nucleo::Resultado<()>>;

/// Lo que comparten las pantallas: los datos, la ventana y el aviso de error.
#[derive(Clone)]
pub struct Contexto(Rc<Interior>);

struct Interior {
    almacen: RefCell<Almacen>,
    ventana: Weak<VentanaPrincipal>,
    refrescos: RefCell<Vec<Refresco>>,
}

impl Contexto {
    pub fn nuevo(almacen: Almacen, ventana: &VentanaPrincipal) -> Self {
        Self(Rc::new(Interior {
            almacen: RefCell::new(almacen),
            ventana: ventana.as_weak(),
            refrescos: RefCell::default(),
        }))
    }

    /// Registra cómo pasar los datos a la ventana. Se llama al abrir, al
    /// cambiar de sección, tras cada cambio y cada 30 segundos.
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
        let ahora = Momento::ahora();
        for refresco in self.0.refrescos.borrow().iter() {
            let resultado = refresco(&ventana, &mut self.0.almacen.borrow_mut(), &ahora);
            if let Err(error) = resultado {
                self.mostrar_error(error);
            }
        }
    }

    /// Hace un cambio y refresca todas las pantallas. Si falla, muestra el
    /// error en la ventana y devuelve `None`.
    pub fn cambiar<T>(
        &self,
        cambio: impl FnOnce(&mut Almacen, &Momento) -> nucleo::Resultado<T>,
    ) -> Option<T> {
        let resultado = cambio(&mut self.0.almacen.borrow_mut(), &Momento::ahora());
        match resultado {
            Ok(valor) => {
                if let Some(ventana) = self.0.ventana.upgrade() {
                    ventana.set_error("".into());
                }
                self.refrescar();
                Some(valor)
            }
            Err(error) => {
                self.mostrar_error(error);
                None
            }
        }
    }

    pub fn mostrar_error(&self, error: impl Display) {
        if let Some(ventana) = self.0.ventana.upgrade() {
            ventana.set_error(error.to_string().into());
        }
    }
}
