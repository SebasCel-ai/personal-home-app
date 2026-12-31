//! Los textos con formato que se escriben en la app. El editor se conecta una
//! sola vez por ventana y tiene una hoja por cada sitio donde se escribe.
//!
//! Quien muestra un texto pone `Editor { cual: … }` con el número de su hoja y,
//! en cada refresco, llama a [`Papeles::poner`]. Guardarlo ocurre aquí, un
//! momento después de dejar de escribir.

use std::{cell::RefCell, rc::Rc, time::Duration};

use editor::Hojas;
use nucleo::{Almacen, Id, Momento};
use slint::{
    ComponentHandle, Timer,
    winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent as Evento},
};

use crate::{
    AccionEditor, ClicEditor, Editores, Enlaces, FiguraEditor, HojaEditor, LetrasEditor,
    MarcaEditor, RectanguloEditor, TemaEditor, TonoEditor, VentanaPrincipal,
    contexto::{Contexto, Escrito},
    formato, lateral,
};

editor::puente!(VentanaPrincipal);

/// La nota de la tarea elegida en Home.
pub const HOME: usize = 0;
/// La ficha de una tarea y la nota abierta en Notas, que nunca se ven a la vez.
#[allow(dead_code, reason = "la usan Tareas y Notas")]
pub const FICHA: usize = 1;
const TOTAL: usize = 2;

/// Lo que se muestra en una hoja.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Papel<'a> {
    pub id: Id,
    pub es_rutina: bool,
    pub texto: &'a str,
    /// Oculta las casillas, porque ya se ven como subtareas.
    pub sin_casillas: bool,
    pub tamano: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Abierto {
    id: Id,
    es_rutina: bool,
    sin_casillas: bool,
    tamano: f32,
}

/// Se puede clonar: todas las copias son las mismas hojas.
#[derive(Clone)]
pub struct Papeles {
    ctx: Contexto,
    hojas: Hojas,
    abiertos: Rc<RefCell<[Option<Abierto>; TOTAL]>>,
    /// El texto de cada hoja antes de la última tecla.
    textos: Rc<RefCell<[String; TOTAL]>>,
}

impl Papeles {
    pub fn conectar(ctx: &Contexto, ventana: &VentanaPrincipal) -> Self {
        let papeles = Self {
            ctx: ctx.clone(),
            hojas: conectar_editor(ventana, TOTAL),
            abiertos: Rc::default(),
            textos: Rc::default(),
        };
        // Al salir de la ventana, al minimizarla o al taparla se guarda sin esperar.
        let c = ctx.clone();
        let principal = ventana.as_weak();
        ventana.window().on_winit_window_event(move |v, evento| {
            if matches!(evento, Evento::Focused(false) | Evento::Occluded(true)) {
                c.guardar();
            }
            // Minimizar llega como un cambio de tamaño. Slint aún no lo atiende.
            if matches!(evento, Evento::Focused(_) | Evento::Resized(_)) {
                let c = c.clone();
                Timer::single_shot(Duration::ZERO, move || c.mirar_ventana());
            }
            if lateral::es_atajo(evento)
                && let Some(principal) = principal.upgrade()
            {
                lateral::atajo(&principal);
                return EventResult::PreventDefault;
            }
            editor::teclado::atender(v, evento)
        });
        let p = papeles.clone();
        papeles.hojas.al_cambiar(move |cual| p.guardar(cual));
        let c = ctx.clone();
        papeles
            .hojas
            .al_copiar_codigo(move || c.avisar("Código copiado"));
        let v = ventana.as_weak();
        papeles.hojas.al_abrir_enlace(move |enlace| {
            if let Some(ventana) = v.upgrade() {
                ventana.global::<Enlaces>().invoke_abrir(enlace.into());
            }
        });
        papeles
    }

    /// Muestra ese texto. Si ya estaba, conserva el cursor y solo cambia lo que
    /// se modificó fuera del editor.
    pub fn poner(&self, cual: usize, papel: Papel) {
        let abierto = Abierto {
            id: papel.id,
            es_rutina: papel.es_rutina,
            sin_casillas: papel.sin_casillas,
            tamano: papel.tamano,
        };
        let antes = self.abiertos.borrow_mut()[cual].replace(abierto);
        if antes != Some(abierto) {
            self.hojas
                .configurar(cual, papel.tamano, papel.sin_casillas);
        }
        // Si no se pudo guardar, vale lo escrito y no lo que hay en la base.
        let escrito = self.ctx.sin_guardar(papel.id, Escrito::Texto);
        let texto = escrito.as_deref().unwrap_or(papel.texto);
        if antes.map(|a| a.id) != Some(papel.id) {
            self.hojas.abrir(cual, texto);
        } else if self.hojas.texto(cual) != texto {
            self.hojas.reemplazar(cual, texto);
        }
        self.textos.borrow_mut()[cual] = self.hojas.texto(cual);
    }

    /// Para lo que no está aquí, como los títulos de una nota.
    pub fn hojas(&self) -> &Hojas {
        &self.hojas
    }

    fn guardar(&self, cual: usize) {
        let Some(abierto) = self.abiertos.borrow()[cual] else {
            return;
        };
        let texto = self.hojas.texto(cual);
        let antes = std::mem::replace(&mut self.textos.borrow_mut()[cual], texto.clone());
        let marcada = es_una_marca(&antes, &texto);
        let ctx = self.ctx.clone();
        let escribir = move |almacen: &mut Almacen, texto: &str, ahora: &Momento| {
            if abierto.es_rutina {
                return almacen.guardar_texto_rutina(abierto.id, texto, ahora);
            }
            let (tambien, cambio) = almacen.escribir_texto(abierto.id, texto, ahora)?;
            if let Some(dice) = formato::tambien(tambien.hechas, tambien.pendientes) {
                ctx.avisar_deshacer(dice, cambio);
            }
            Ok(())
        };
        self.ctx
            .escribir(abierto.id, Escrito::Texto, texto, escribir);
        if marcada {
            // Marcar aquí o en la lista de subtareas se ve igual de rápido.
            let ctx = self.ctx.clone();
            Timer::single_shot(Duration::ZERO, move || ctx.refrescar());
        }
    }
}

/// Si lo único que cambió es una casilla, que se marcó o se desmarcó.
fn es_una_marca(antes: &str, ahora: &str) -> bool {
    let (antes, ahora) = (antes.as_bytes(), ahora.as_bytes());
    if antes.len() != ahora.len() {
        return false;
    }
    let Some(i) = (0..ahora.len()).find(|&i| antes[i] != ahora[i]) else {
        return false;
    };
    let marca = |b: u8| matches!(b, b' ' | b'x' | b'X');
    let entre_corchetes = i > 0 && ahora[i - 1] == b'[' && ahora.get(i + 1) == Some(&b']');
    marca(antes[i]) && marca(ahora[i]) && entre_corchetes && antes[i + 1..] == ahora[i + 1..]
}

#[cfg(test)]
mod pruebas {
    use super::es_una_marca;

    #[test]
    fn una_marca_no_es_una_letra() {
        assert!(es_una_marca("a\n- [ ] ñ", "a\n- [x] ñ"));
        assert!(es_una_marca("- [X] b", "- [ ] b"));
        for (antes, ahora) in [
            ("- [ ] a", "- [ ] a"),
            ("- [ ] a", "- [ ] b"),
            ("- [ ] a", "- [x] b"),
            ("- [ ] ", "- [ ] a"),
            (" ", "x"),
        ] {
            assert!(!es_una_marca(antes, ahora), "{antes} {ahora}");
        }
    }
}
