//! Copia una carpeta de Obsidian a las notas.
//!
//! Va en dos pasos: [`leer_carpeta`] solo lee archivos y puede tardar, así que
//! la ventana la ejecuta en otro hilo; [`Almacen::guardar_importacion`] guarda
//! todo de una vez.
//!
//! Los originales se abren solo para leer. No se siguen enlaces simbólicos ni
//! uniones de Windows, que podrían llevar fuera de la carpeta elegida, y se
//! saltan las carpetas ocultas (`.obsidian`, `.trash`).

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::{OptionalExtension, params};

use super::{
    datos::{carpeta_limpia, para_buscar},
    enlazadas::anotar_sin_tareas,
};
use crate::{Almacen, Id, Momento, Resultado};

/// Una nota más grande que esto no es algo que alguien haya escrito.
const MAXIMO_BYTES: u64 = 4 * 1024 * 1024;
const MAXIMO_NIVELES: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct Archivo {
    pub titulo: String,
    pub carpeta: String,
    pub cuerpo: String,
    origen: Id,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fallo {
    /// Ruta dentro de la carpeta elegida.
    pub archivo: String,
    pub motivo: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lectura {
    pub archivos: Vec<Archivo>,
    pub fallos: Vec<Fallo>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Importacion {
    pub importadas: usize,
    /// Las que ya se habían copiado antes. No se tocan.
    pub ya_estaban: usize,
    pub fallos: Vec<Fallo>,
}

/// Lee todos los `.md` de la carpeta. Un archivo que no se puede leer queda en
/// `fallos` y no detiene a los demás.
pub fn leer_carpeta(elegida: &Path) -> io::Result<Lectura> {
    let raiz = fs::canonicalize(elegida)?;
    let mut lectura = Lectura::default();
    let mut pendientes = vec![(raiz.clone(), 0)];
    // La carpeta elegida sí tiene que abrirse; las internas pueden fallar.
    fs::read_dir(&raiz)?;
    while let Some((carpeta, nivel)) = pendientes.pop() {
        let entradas =
            match fs::read_dir(&carpeta).and_then(Iterator::collect::<io::Result<Vec<_>>>) {
                Ok(entradas) => entradas,
                Err(error) => {
                    lectura.falla(&raiz, &carpeta, motivo(&error));
                    continue;
                }
            };
        for entrada in entradas {
            let ruta = entrada.path();
            let tipo = match entrada.file_type() {
                Ok(tipo) => tipo,
                Err(error) => {
                    lectura.falla(&raiz, &ruta, motivo(&error));
                    continue;
                }
            };
            let oculta = entrada.file_name().to_string_lossy().starts_with('.');
            // `file_type` no sigue enlaces, y en Windows cuenta las uniones.
            if tipo.is_symlink() || oculta {
                continue;
            }
            if tipo.is_dir() {
                if nivel < MAXIMO_NIVELES {
                    pendientes.push((ruta, nivel + 1));
                } else {
                    lectura.falla(&raiz, &ruta, "Hay demasiadas carpetas dentro de otras.");
                }
            } else if tipo.is_file() && es_markdown(&ruta) {
                match leer_archivo(&raiz, &ruta) {
                    Ok(archivo) => lectura.archivos.push(archivo),
                    Err(motivo) => lectura.falla(&raiz, &ruta, motivo),
                }
            }
        }
    }
    lectura
        .archivos
        .sort_by(|a, b| (&a.carpeta, &a.titulo).cmp(&(&b.carpeta, &b.titulo)));
    lectura.fallos.sort_by(|a, b| a.archivo.cmp(&b.archivo));
    Ok(lectura)
}

impl Lectura {
    fn falla(&mut self, raiz: &Path, ruta: &Path, motivo: impl Into<String>) {
        self.fallos.push(Fallo {
            archivo: relativa(raiz, ruta),
            motivo: motivo.into(),
        });
    }
}

fn es_markdown(ruta: &Path) -> bool {
    ruta.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn leer_archivo(raiz: &Path, ruta: &Path) -> Result<Archivo, String> {
    // Segunda barrera por si la carpeta cambió mientras se leía.
    let real = fs::canonicalize(ruta).map_err(|e| motivo(&e))?;
    if !real.starts_with(raiz) {
        return Err("Está fuera de la carpeta elegida.".into());
    }
    let tamano = fs::metadata(&real).map_err(|e| motivo(&e))?.len();
    if tamano > MAXIMO_BYTES {
        return Err("Es demasiado grande.".into());
    }
    let bytes = fs::read(&real).map_err(|e| motivo(&e))?;
    let texto = String::from_utf8(bytes).map_err(|_| "No es texto UTF-8.")?;
    if texto.contains('\0') {
        return Err("No es un archivo de texto.".into());
    }
    let titulo = ruta
        .file_stem()
        .map(|nombre| nombre.to_string_lossy().trim().to_owned())
        .filter(|titulo| !titulo.is_empty())
        .ok_or("No tiene nombre.")?;
    let carpeta = ruta.parent().map_or(String::new(), |c| relativa(raiz, c));
    Ok(Archivo {
        titulo,
        carpeta: carpeta_limpia(&carpeta),
        cuerpo: normalizar(&texto),
        origen: origen(&real),
    })
}

/// El mismo archivo da el mismo id aunque se elija una carpeta más arriba o más
/// abajo. Windows no distingue mayúsculas en las rutas.
fn origen(ruta: &PathBuf) -> Id {
    Id::de_clave(&format!("nota:{}", ruta.to_string_lossy().to_lowercase()))
}

fn relativa(raiz: &Path, ruta: &Path) -> String {
    ruta.strip_prefix(raiz)
        .unwrap_or(ruta)
        .to_string_lossy()
        .replace('\\', "/")
}

fn normalizar(texto: &str) -> String {
    texto
        .strip_prefix('\u{feff}')
        .unwrap_or(texto)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

fn motivo(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::PermissionDenied => "Windows no dejó leerlo.".into(),
        io::ErrorKind::NotFound => "Ya no está ahí.".into(),
        _ => format!("No se pudo leer: {error}"),
    }
}

impl Almacen {
    /// Guarda lo leído. Un archivo ya importado no se copia otra vez aunque la
    /// nota se haya editado, renombrado o movido aquí. Si se borró, vuelve.
    pub fn guardar_importacion(
        &mut self,
        lectura: Lectura,
        ahora: &Momento,
    ) -> Resultado<Importacion> {
        let mut resultado = Importacion {
            fallos: lectura.fallos,
            ..Importacion::default()
        };
        let tx = self.conexion.transaction()?;
        for archivo in lectura.archivos {
            // La segunda condición cubre una carpeta de Obsidian que se movió.
            let existe = tx
                .prepare_cached(
                    "SELECT 1 FROM notas WHERE borrado = 0 AND (origen = ?1
                        OR (titulo = ?2 AND carpeta = ?3 AND cuerpo = ?4)) LIMIT 1",
                )?
                .query_row(
                    params![
                        archivo.origen,
                        archivo.titulo,
                        archivo.carpeta,
                        archivo.cuerpo
                    ],
                    |_| Ok(()),
                )
                .optional()?;
            if existe.is_some() {
                resultado.ya_estaban += 1;
                continue;
            }
            let id = Id::nuevo();
            tx.prepare_cached(
                "INSERT INTO notas
                    (id, titulo, carpeta, cuerpo, busqueda, origen, creada_en, actualizado_en)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            )?
            .execute(params![
                id,
                archivo.titulo,
                archivo.carpeta,
                archivo.cuerpo,
                para_buscar(&archivo.titulo, &archivo.cuerpo),
                archivo.origen,
                ahora.utc
            ])?;
            anotar_sin_tareas(&tx, id, &archivo.cuerpo, ahora)?;
            resultado.importadas += 1;
        }
        tx.commit()?;
        Ok(resultado)
    }
}
