mod comun;

use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use comun::*;
use nucleo::{
    Almacen, Id,
    notas::importar::{Importacion, leer_carpeta},
};

/// Una carpeta temporal que se borra al terminar la prueba.
struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva() -> Self {
        let ruta = std::env::temp_dir().join(format!("quiet-home-{}", Id::nuevo()));
        fs::create_dir_all(&ruta).unwrap();
        Self(ruta)
    }

    fn escribir(&self, ruta: &str, texto: impl AsRef<[u8]>) -> PathBuf {
        let ruta = self.0.join(ruta);
        fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        fs::write(&ruta, texto).unwrap();
        ruta
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn importar(a: &mut Almacen, carpeta: &Path) -> Importacion {
    a.guardar_importacion(leer_carpeta(carpeta).unwrap(), &manana())
        .unwrap()
}

fn rutas(a: &Almacen) -> Vec<String> {
    let notas = a.notas().unwrap();
    notas
        .iter()
        .map(|n| format!("{}/{}", n.carpeta, n.titulo))
        .collect()
}

#[test]
fn copia_los_md_con_sus_carpetas_y_no_toca_nada() {
    let c = Carpeta::nueva();
    let original = c.escribir("Diario/2026/Enero.md", "\u{feff}# Año\r\nñandú\r\n");
    c.escribir("Raíz.MD", "hola");
    c.escribir("foto.png", [0, 1, 2]);
    c.escribir("nota.md.bak", "no");
    c.escribir(".obsidian/plantilla.md", "no");
    c.escribir(".trash/vieja.md", "no");
    let antes = fs::metadata(&original).unwrap().modified().unwrap();

    let mut a = almacen();
    let resultado = importar(&mut a, &c.0);
    assert_eq!((resultado.importadas, resultado.ya_estaban), (2, 0));
    assert!(resultado.fallos.is_empty());
    assert_eq!(rutas(&a), ["/Raíz", "Diario/2026/Enero"]);
    assert_eq!(a.notas().unwrap()[1].cuerpo, "# Año\nñandú\n");
    assert_eq!(a.buscar_notas("nandu").unwrap().len(), 1);

    assert_eq!(
        fs::read(&original).unwrap(),
        "\u{feff}# Año\r\nñandú\r\n".as_bytes()
    );
    let despues: SystemTime = fs::metadata(&original).unwrap().modified().unwrap();
    assert_eq!(antes, despues);
}

#[test]
fn repetir_no_duplica_aunque_la_nota_haya_cambiado_aqui() {
    let c = Carpeta::nueva();
    c.escribir("Casa/uno.md", "1");
    c.escribir("dos.md", "2");
    let mut a = almacen();
    importar(&mut a, &c.0);
    let uno = a.nota_enlazada("uno", "").unwrap().unwrap();
    a.guardar_cuerpo(uno, "cambiada", &noche()).unwrap();
    a.renombrar_nota(uno, "Primera", &noche()).unwrap();
    a.mover_nota(uno, "", &noche()).unwrap();

    c.escribir("tres.md", "3");
    let otra = importar(&mut a, &c.0);
    assert_eq!((otra.importadas, otra.ya_estaban), (1, 2));
    // Elegir solo una carpeta interna tampoco repite.
    let interna = importar(&mut a, &c.0.join("Casa"));
    assert_eq!((interna.importadas, interna.ya_estaban), (0, 1));
    assert_eq!(a.nota(uno).unwrap().cuerpo, "cambiada");
    assert_eq!(a.notas().unwrap().len(), 3);

    // Una borrada aquí sí vuelve si se importa de nuevo.
    a.borrar_nota(uno, &noche()).unwrap();
    assert_eq!(importar(&mut a, &c.0).importadas, 1);
}

#[test]
fn una_carpeta_copiada_a_otro_sitio_no_duplica() {
    let (c, d) = (Carpeta::nueva(), Carpeta::nueva());
    c.escribir("Casa/uno.md", "1");
    d.escribir("Casa/uno.md", "1");
    let mut a = almacen();
    importar(&mut a, &c.0);
    assert_eq!(importar(&mut a, &d.0).ya_estaban, 1);
}

#[test]
fn un_archivo_malo_se_informa_y_no_detiene_a_los_demas() {
    let c = Carpeta::nueva();
    c.escribir("bien.md", "ok");
    c.escribir("dentro/latin1.md", b"ma\xf1ana");
    c.escribir("nulo.md", "a\0b");
    c.escribir("enorme.md", vec![b'a'; 4 * 1024 * 1024 + 1]);
    let mut a = almacen();
    let resultado = importar(&mut a, &c.0);
    assert_eq!(resultado.importadas, 1);
    let fallos: Vec<&str> = resultado
        .fallos
        .iter()
        .map(|f| f.archivo.as_str())
        .collect();
    assert_eq!(fallos, ["dentro/latin1.md", "enorme.md", "nulo.md"]);
    assert!(resultado.fallos.iter().all(|f| !f.motivo.is_empty()));
    assert!(leer_carpeta(&c.0.join("no existe")).is_err());
}

#[test]
fn las_casillas_importadas_no_crean_tareas_hasta_que_se_tocan() {
    let c = Carpeta::nueva();
    let lineas: Vec<String> = (0..300).map(|i| format!("- [ ] pendiente {i}")).collect();
    c.escribir("lista.md", format!("{}\n- [x] vieja", lineas.join("\n")));
    let mut a = almacen();
    importar(&mut a, &c.0);
    let id = a.notas().unwrap()[0].id;
    a.sincronizar_nota(id, &manana()).unwrap();
    a.traer_marcas(&manana()).unwrap();
    assert!(a.tareas().unwrap().is_empty());

    // Escribir alrededor y marcar tampoco; corregir una, sí crea esa.
    let cuerpo = a.nota(id).unwrap().cuerpo;
    let cuerpo = cuerpo
        .replace("- [ ] pendiente 7\n", "- [x] pendiente 7\n")
        .replace("pendiente 42\n", "pendiente 42 urgente\n");
    a.guardar_cuerpo(id, &format!("hola\n{cuerpo}\n[ ] nueva"), &manana())
        .unwrap();
    a.sincronizar_nota(id, &manana()).unwrap();
    let mut titulos: Vec<String> = a.tareas().unwrap().into_iter().map(|t| t.titulo).collect();
    titulos.sort();
    assert_eq!(titulos, ["nueva", "pendiente 42 urgente"]);
}

#[cfg(windows)]
#[test]
fn no_sale_de_la_carpeta_por_una_union() {
    let (c, fuera) = (Carpeta::nueva(), Carpeta::nueva());
    c.escribir("dentro.md", "ok");
    let secreto = fuera.escribir("secreto.md", "no");
    let union = c.0.join("union");
    let hecha = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&union, &fuera.0])
        .output()
        .unwrap();
    assert!(hecha.status.success(), "no se pudo crear la unión");

    let mut a = almacen();
    let resultado = importar(&mut a, &c.0);
    assert_eq!(rutas(&a), ["/dentro"]);
    assert_eq!(resultado.importadas, 1);
    // Quita solo la unión, no lo que hay al otro lado.
    fs::remove_dir(&union).unwrap();
    assert!(secreto.exists());
}
