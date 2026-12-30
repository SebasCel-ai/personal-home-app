//! Del texto de la barra de direcciones al dominio. La dirección completa no
//! sale de aquí.

use nucleo::bloqueo::reglas::dominio_de;

/// El dominio, igual que se guarda en Ajustes, o `None` si no es un sitio web:
/// una búsqueda a medias, una página interna del navegador, un archivo o una IP.
pub fn dominio(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let sin_vista = texto.strip_prefix("view-source:").unwrap_or(texto);
    let protocolo = sin_vista.split_once("://").map_or("https", |(p, _)| p);
    let web = ["http", "https"]
        .iter()
        .any(|p| protocolo.eq_ignore_ascii_case(p));
    web.then(|| dominio_de(sin_vista))?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_solo_el_dominio() {
        for (texto, esperado) in [
            ("https://www.youtube.com/watch?v=abc#t=1", "youtube.com"),
            ("youtube.com", "youtube.com"),
            ("M.YouTube.com./shorts", "m.youtube.com"),
            ("http://ejemplo.com:8080/a", "ejemplo.com"),
            ("https://youtube.com@otro.com/", "otro.com"),
            ("https://otro.com/?u=https://youtube.com", "otro.com"),
            ("view-source:https://youtube.com/", "youtube.com"),
            ("ñandú.es/página", "ñandú.es"),
            ("https://xn--and-6ma2c.es/", "ñandú.es"),
        ] {
            assert_eq!(dominio(texto).as_deref(), Some(esperado), "{texto}");
        }
    }

    #[test]
    fn lo_que_no_es_un_sitio_no_cuenta() {
        for texto in [
            "",
            "youtube",
            "como hacer pan.com casero",
            "chrome://settings",
            "about:blank",
            "file:///C:/youtube.com/a.html",
            "192.168.0.1/panel",
            "localhost:3000",
            "https://[::1]/",
            "a..com",
        ] {
            assert_eq!(dominio(texto), None, "{texto}");
        }
    }
}
