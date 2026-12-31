//! El editor dentro de una ventana en memoria, con teclado y ratón.

use std::{cell::RefCell, rc::Rc, time::Duration};

use slint::{
    ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString,
    platform::{
        Clipboard, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        update_timers_and_animations,
    },
};

#[path = "../examples/comun/mod.rs"]
mod comun;

slint::slint! {
    #[edition = "1.19"]
    export { VentanaPrueba, AccionEditor, ClicEditor, Editores, FiguraEditor, HojaEditor, LetrasEditor, MarcaEditor, RectanguloEditor, TemaEditor, TonoEditor } from "ui/prueba.slint";
}

editor::puente!(VentanaPrueba);

const ANCHO: u32 = 700;
const ALTO: u32 = 600;

struct EnMemoria {
    ventana: Rc<MinimalSoftwareWindow>,
    copiado: Rc<RefCell<String>>,
    inicio: std::time::Instant,
}

impl Platform for EnMemoria {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.ventana.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.inicio.elapsed()
    }

    fn set_clipboard_text(&self, texto: &str, _: Clipboard) {
        *self.copiado.borrow_mut() = texto.to_owned();
    }

    fn clipboard_text(&self, _: Clipboard) -> Option<String> {
        Some(self.copiado.borrow().clone())
    }
}

struct Prueba {
    pantalla: Rc<MinimalSoftwareWindow>,
    copiado: Rc<RefCell<String>>,
    ventana: VentanaPrueba,
    hojas: editor::Hojas,
    avisos: Rc<RefCell<Vec<String>>>,
}

impl Prueba {
    /// Slint admite una plataforma por hilo, y cada prueba corre en el suyo.
    fn abrir(texto: &str) -> Self {
        let pantalla = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let copiado = Rc::new(RefCell::new(String::new()));
        slint::platform::set_platform(Box::new(EnMemoria {
            ventana: pantalla.clone(),
            copiado: copiado.clone(),
            inicio: std::time::Instant::now(),
        }))
        .unwrap();
        let ventana = VentanaPrueba::new().unwrap();
        comun::registrar_fuentes().unwrap();
        let hojas = conectar_editor(&ventana, 1);
        hojas.adelantar(Duration::ZERO);
        let avisos = Rc::new(RefCell::new(Vec::new()));
        let (a, h) = (avisos.clone(), hojas.clone());
        // Leer el texto desde el aviso no debe chocar con el cambio.
        hojas.al_cambiar(move |cual| a.borrow_mut().push(h.texto(cual)));
        let a = avisos.clone();
        hojas.al_abrir_enlace(move |enlace| a.borrow_mut().push(format!("abre {enlace}")));
        let a = avisos.clone();
        hojas.al_copiar_codigo(move || a.borrow_mut().push("copiado".into()));
        hojas.abrir(0, texto);
        ventana.show().unwrap();
        pantalla.set_size(PhysicalSize::new(ANCHO, ALTO));
        let prueba = Self {
            pantalla,
            copiado,
            ventana,
            hojas,
            avisos,
        };
        prueba.asentar();
        prueba
    }

    fn asentar(&self) {
        let mut imagen = vec![PremultipliedRgbaColor::default(); (ANCHO * ALTO) as usize];
        for _ in 0..2 {
            update_timers_and_animations();
            self.pantalla.request_redraw();
            self.pantalla.draw_if_needed(|dibujo| {
                dibujo.render(&mut imagen, ANCHO as usize);
            });
        }
    }

    fn evento(&self, evento: WindowEvent) {
        self.pantalla.window().dispatch_event(evento);
        self.asentar();
    }

    fn tecla(&self, texto: impl Into<SharedString>) {
        let text = texto.into();
        self.evento(WindowEvent::KeyPressed { text: text.clone() });
        self.evento(WindowEvent::KeyReleased { text });
    }

    fn con(&self, modificadores: &[Key], texto: impl Into<SharedString>) {
        for tecla in modificadores {
            let text = SharedString::from(*tecla);
            self.evento(WindowEvent::KeyPressed { text });
        }
        self.tecla(texto);
        for tecla in modificadores {
            let text = SharedString::from(*tecla);
            self.evento(WindowEvent::KeyReleased { text });
        }
    }

    fn escribir(&self, texto: &str) {
        for letra in texto.chars() {
            if letra == '\n' {
                self.tecla(Key::Return);
            } else {
                self.tecla(letra);
            }
        }
    }

    /// Coordenadas dentro de la hoja, que empieza en 20,20.
    fn raton(&self, x: f32, y: f32, pulsar: Option<bool>) {
        let y = y + 20.0 + self.ventana.get_contenido_y();
        let position = LogicalPosition::new(x + 20.0, y);
        let button = PointerEventButton::Left;
        self.evento(match pulsar {
            None => WindowEvent::PointerMoved { position },
            Some(true) => WindowEvent::PointerPressed { position, button },
            Some(false) => WindowEvent::PointerReleased { position, button },
        });
    }

    fn clic(&self, x: f32, y: f32) {
        self.raton(x, y, None);
        self.raton(x, y, Some(true));
        self.raton(x, y, Some(false));
        // Que el próximo no cuente como doble clic.
        self.hojas.adelantar(Duration::from_secs(1));
    }

    fn texto(&self) -> String {
        self.hojas.texto(0)
    }

    fn hoja(&self) -> HojaEditor {
        self.ventana
            .global::<Editores>()
            .get_hojas()
            .row_data(0)
            .unwrap()
    }

    fn letras(&self) -> Vec<LetrasEditor> {
        self.hoja().letras.iter().collect()
    }
}

#[test]
fn la_linea_crece_al_escribir_un_titulo() {
    let p = Prueba::abrir("");
    assert!(p.hoja().vacia);
    p.clic(5.0, 5.0);
    p.escribir("##");
    assert_eq!(p.letras()[0].tamano, 15.0);
    p.escribir(" Hola");
    let letras = p.letras();
    assert_eq!(letras[0].texto, "## ");
    assert_eq!(letras[0].tono, TonoEditor::Signo);
    assert_eq!(letras[1].texto, "Hola");
    assert_eq!(letras[1].tamano, 15.0 * 1.32);
    // Al salir de la línea se oculta el signo.
    p.escribir("\nmás **texto**\n");
    let textos: Vec<String> = p.letras().iter().map(|l| l.texto.to_string()).collect();
    assert_eq!(textos, ["Hola", "más ", "texto"]);
    assert_eq!(p.texto(), "## Hola\nmás **texto**\n");
    assert_eq!(p.avisos.borrow().last().unwrap(), &p.texto());
}

#[test]
fn teclado_en_espanol_y_listas() {
    let p = Prueba::abrir("");
    p.clic(5.0, 5.0);
    // Con teclas muertas Windows entrega la letra ya compuesta.
    p.escribir("- El niño comió ¿qué? @ € ü\nDos\n\n");
    // Una tilde que no se puede componer llega junto con su letra.
    p.tecla("´x");
    assert_eq!(p.texto(), "- El niño comió ¿qué? @ € ü\n- Dos\n´x");
    p.tecla(Key::Backspace);
    p.tecla(Key::Backspace);
    p.tecla(Key::Backspace);
    p.tecla(Key::Tab);
    assert_eq!(p.texto(), "- El niño comió ¿qué? @ € ü\n  - Dos");
    p.con(&[Key::Shift], Key::Backtab);
    p.con(&[Key::Control], 'l');
    p.con(&[Key::Control], 'l');
    assert_eq!(p.texto(), "- El niño comió ¿qué? @ € ü\n- [x] Dos");
    p.con(&[Key::Control], 'z');
    p.con(&[Key::Control], 'z');
    p.con(&[Key::Control], 'y');
    assert_eq!(p.texto(), "- El niño comió ¿qué? @ € ü\n- [ ] Dos");
    let casillas = p.hojas.casillas(0);
    assert_eq!((&*casillas[0].texto, casillas[0].linea), ("Dos", 1));
}

#[test]
fn copia_corta_y_pega_varias_lineas() {
    let p = Prueba::abrir("# Uno\n- **dos**\n\ntres");
    p.clic(5.0, 5.0);
    p.con(&[Key::Control], Key::Home);
    p.con(&[Key::Shift, Key::Control], Key::End);
    p.con(&[Key::Control], 'c');
    assert_eq!(*p.copiado.borrow(), "# Uno\n- **dos**\n\ntres");
    p.con(&[Key::Control], 'x');
    assert_eq!(p.texto(), "");
    *p.copiado.borrow_mut() = "uno\r\ndos\r\n".into();
    p.con(&[Key::Control], 'v');
    p.con(&[Key::Control], 'v');
    assert_eq!(p.texto(), "uno\ndos\nuno\ndos\n");
    p.con(&[Key::Control], 'z');
    assert_eq!(p.texto(), "uno\ndos\n");
    // Sin selección no se toca lo copiado.
    p.con(&[Key::Control], 'c');
    assert_eq!(*p.copiado.borrow(), "uno\r\ndos\r\n");
}

#[test]
fn el_raton_marca_abre_copia_y_selecciona() {
    let texto = "- [ ] tarea\n[web](https://slint.dev) y [mal](file:///c)\n```js\nlet a\n\nb\n```";
    let p = Prueba::abrir(texto);
    let y = |linea: usize| p.hojas.lugar(0, linea).0 + 10.0;
    p.clic(8.0, y(0));
    assert!(p.texto().starts_with("- [x] tarea"));
    assert_eq!(p.hoja().cursor_x, 24.0, "marcar no mueve el cursor");
    p.avisos.borrow_mut().clear();

    let control = SharedString::from(Key::Control);
    p.evento(WindowEvent::KeyPressed {
        text: control.clone(),
    });
    p.clic(8.0, y(1));
    p.clic(65.0, y(1));
    p.evento(WindowEvent::KeyReleased { text: control });
    p.clic(30.0, y(2));
    assert_eq!(*p.avisos.borrow(), ["abre https://slint.dev", "copiado"]);
    assert_eq!(*p.copiado.borrow(), "let a\n\nb");

    p.raton(24.0, y(0), None);
    p.raton(24.0, y(0), Some(true));
    p.raton(300.0, y(0), None);
    p.raton(300.0, y(0), Some(false));
    assert_eq!(p.hojas.seleccionado(0), "tarea");
    assert!(p.ventana.get_enfocado());
    p.escribir("ñ");
    assert!(p.texto().starts_with("- [x] ñ\n"));

    for _ in 0..2 {
        p.raton(10.0, y(1), Some(true));
        p.raton(10.0, y(1), Some(false));
    }
    assert_eq!(p.hojas.seleccionado(0), "web");
}

#[test]
fn las_flechas_pasan_por_lineas_de_distinto_alto() {
    let p = Prueba::abrir("# Un título grande\ncorta\n- una lista\n\núltima línea");
    // El primer clic muestra los signos y corre el texto.
    p.clic(120.0, 10.0);
    p.clic(120.0, 10.0);
    let x = p.hoja().cursor_x;
    let mut ys = vec![p.hoja().cursor_y];
    for _ in 0..4 {
        p.tecla(Key::DownArrow);
        ys.push(p.hoja().cursor_y);
    }
    assert!(ys.windows(2).all(|par| par[0] < par[1]), "{ys:?}");
    // Tras pasar por líneas cortas vuelve a la misma columna, o su final.
    let fin = p.hoja().cursor_x;
    p.con(&[Key::Control], Key::Home);
    p.clic(120.0, 10.0);
    assert!((p.hoja().cursor_x - x).abs() < 0.01);
    assert!(fin > 60.0, "{fin}");
    for _ in 0..9 {
        p.tecla(Key::UpArrow);
    }
    p.tecla(Key::Home);
    p.escribir("!");
    assert!(p.texto().starts_with("!# Un título"));
}

#[test]
fn se_desplaza_para_mostrar_el_cursor() {
    let nota: String = (0..200).map(|i| format!("línea {i}\n")).collect();
    let p = Prueba::abrir(&nota);
    p.clic(5.0, 5.0);
    assert_eq!(p.ventana.get_contenido_y(), 0.0);
    p.con(&[Key::Control], Key::End);
    p.asentar();
    let abajo = p.ventana.get_contenido_y();
    assert!(abajo < -4000.0, "{abajo}");
    let ultima = p.letras().last().unwrap().clone();
    assert_eq!(ultima.texto, "línea 199");
    assert!(p.letras().len() < 80, "solo se pinta lo que se ve");
    p.con(&[Key::Control], Key::Home);
    p.asentar();
    assert!(p.ventana.get_contenido_y() > -20.0);
    assert_eq!(p.letras()[0].texto, "línea 0");
}

#[test]
fn las_casillas_ocultas_no_se_ven_ni_se_pierden() {
    let p = Prueba::abrir("- [ ] subtarea\n\ntexto\n- [x] otra");
    p.hojas.configurar(0, 15.0, true);
    p.asentar();
    let textos: Vec<String> = p.letras().iter().map(|l| l.texto.to_string()).collect();
    assert_eq!(textos, ["texto"]);
    assert_eq!(p.hoja().marcas.row_count(), 0);
    p.clic(300.0, p.hojas.lugar(0, 2).0 + 8.0);
    p.escribir("!");
    assert_eq!(p.texto(), "- [ ] subtarea\n\ntexto!\n- [x] otra");
    assert_eq!(p.hojas.casillas(0).len(), 2);
}

#[test]
fn el_puntero_cambia_sobre_lo_que_se_pulsa() {
    let p = Prueba::abrir("[web](https://slint.dev)\n- [ ] tarea\n```js\na\n```");
    let y = |linea: usize| p.hojas.lugar(0, linea).0 + 10.0;
    p.raton(10.0, y(0), None);
    assert!(p.hoja().mano);
    let subrayado = p
        .hoja()
        .fondos
        .iter()
        .any(|f| f.figura == FiguraEditor::SubrayadoEncima);
    assert!(subrayado);
    p.raton(8.0, y(1), None);
    assert!(p.hoja().mano && p.hoja().marcas.row_data(0).unwrap().encima);
    p.raton(200.0, y(2), None);
    assert!(p.letras().iter().any(|l| l.texto == "Copiar"));
    p.raton(300.0, y(1), None);
    assert!(!p.hoja().mano);
    assert!(p.letras().iter().any(|l| l.texto == "js"));
    // En la línea del cursor un enlace es texto.
    p.clic(300.0, y(0));
    p.raton(10.0, y(0), None);
    assert!(!p.hoja().mano);
}

/// Lo que escribe el usuario: una tarea con una viñeta normal debajo, de varias
/// líneas. Marcar solo cambia cómo se ve, y desmarcar lo devuelve todo.
#[test]
fn marcar_una_casilla_tacha_lo_que_cuelga_de_ella() {
    let texto =
        "- [ ] Llamar al camión\n  - Preguntar por el horario\n    y por el precio\n- [ ] Cajas";
    let p = Prueba::abrir(texto);
    let tachados = |p: &Prueba| p.hoja().tachados.row_count();
    let antes = p.letras();
    assert_eq!(tachados(&p), 0);

    p.clic(8.0, 13.0);
    assert_eq!(p.texto(), texto.replacen("[ ]", "[x]", 1));
    assert_eq!(tachados(&p), 3);
    let grises = p.letras();
    let grises = grises.iter().filter(|l| l.tono == TonoEditor::Apagado);
    assert_eq!(grises.count(), 3);

    p.clic(8.0, 13.0);
    assert_eq!(p.texto(), texto);
    assert_eq!(tachados(&p), 0);
    assert_eq!(p.letras(), antes);
}
