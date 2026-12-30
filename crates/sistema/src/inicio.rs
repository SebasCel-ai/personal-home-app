//! El arranque con Windows, en la entrada normal del usuario. Sale en
//! Configuración > Aplicaciones > Inicio.
//!
//! Apagarlo ahí no borra la entrada: Windows lo anota en otra clave, que aquí
//! nunca se toca. Por eso corregir la ruta no lo vuelve a encender.

use std::path::Path;

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW,
        },
    },
    core::{Error, HRESULT, HSTRING, Result},
};

/// Con esto Moon arranca sin mostrar su ventana.
pub const ESCONDIDA: &str = "--escondida";

const NOMBRE: &str = "Moon";

/// Dónde se anota, dentro de la rama del usuario.
pub struct Inicio(HSTRING);

impl Default for Inicio {
    fn default() -> Self {
        Self(r"Software\Microsoft\Windows\CurrentVersion\Run".into())
    }
}

impl Inicio {
    /// Deja la entrada con la ruta de `programa`. Solo la crea si es `nueva`:
    /// si falta después de haberla creado, alguien la quitó y se respeta.
    pub fn poner(&self, programa: &Path, nueva: bool) -> Result<()> {
        let orden = format!("\"{}\" {ESCONDIDA}", programa.display());
        match self.leer()? {
            Some(actual) if actual == orden => Ok(()),
            None if !nueva => Ok(()),
            _ => self.escribir(&orden),
        }
    }

    fn leer(&self) -> Result<Option<String>> {
        // Una ruta larga llega a 32 767 letras.
        let mut texto = vec![0u16; 33_000];
        let mut bytes = (texto.len() * 2) as u32;
        let leido = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &self.0,
                &HSTRING::from(NOMBRE),
                RRF_RT_REG_SZ,
                None,
                Some(texto.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        match leido {
            // El largo incluye el cero final.
            ERROR_SUCCESS => {
                let largo = (bytes as usize / 2).saturating_sub(1);
                Ok(Some(String::from_utf16_lossy(&texto[..largo])))
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            error => Err(Error::from_hresult(HRESULT::from_win32(error.0))),
        }
    }

    fn escribir(&self, orden: &str) -> Result<()> {
        let texto: Vec<u16> = orden.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &self.0,
                &HSTRING::from(NOMBRE),
                REG_SZ.0,
                Some(texto.as_ptr().cast()),
                (texto.len() * 2) as u32,
            )
        }
        .ok()
    }
}

#[cfg(test)]
mod pruebas {
    use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegDeleteTreeW};

    use super::*;

    /// Una clave propia, que se borra al acabar aunque la prueba falle. La de
    /// verdad no se toca.
    struct DePrueba(Inicio);

    impl DePrueba {
        fn nueva(nombre: &str) -> Self {
            let clave = format!(r"Software\Moon-prueba-{nombre}-{}", std::process::id());
            Self(Inicio(clave.into()))
        }
    }

    impl Drop for DePrueba {
        fn drop(&mut self) {
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &self.0.0) };
        }
    }

    #[test]
    fn se_registra_escondida_y_sigue_al_ejecutable() {
        let prueba = DePrueba::nueva("ruta");
        let inicio = &prueba.0;
        assert_eq!(inicio.leer().unwrap(), None);
        inicio
            .poner(Path::new(r"C:\Mis cosas\Moon\moon.exe"), true)
            .unwrap();
        let esperado = r#""C:\Mis cosas\Moon\moon.exe" --escondida"#;
        assert_eq!(inicio.leer().unwrap().unwrap(), esperado);

        // Cambió de carpeta: ya no es la primera vez.
        inicio.poner(Path::new(r"D:\moon.exe"), false).unwrap();
        let esperado = r#""D:\moon.exe" --escondida"#;
        assert_eq!(inicio.leer().unwrap().unwrap(), esperado);
    }

    #[test]
    fn si_se_quito_no_vuelve() {
        let prueba = DePrueba::nueva("quitada");
        let inicio = &prueba.0;
        inicio.poner(Path::new(r"C:\moon.exe"), true).unwrap();
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &inicio.0, &HSTRING::from(NOMBRE)) }
            .ok()
            .unwrap();
        inicio.poner(Path::new(r"C:\moon.exe"), false).unwrap();
        assert_eq!(inicio.leer().unwrap(), None);
    }
}
