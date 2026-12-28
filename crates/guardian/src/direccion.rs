//! Del texto de la barra de direcciones al dominio. La dirección completa no
//! sale de aquí.

/// El dominio en minúsculas y sin `www.`, o `None` si no es un sitio web: una
/// búsqueda a medias, una página interna del navegador, un archivo o una IP.
pub fn dominio(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let sin_vista = texto.strip_prefix("view-source:").unwrap_or(texto);
    let resto = match sin_vista.split_once("://") {
        Some((protocolo, resto)) => {
            let web = ["http", "https"]
                .iter()
                .any(|p| protocolo.eq_ignore_ascii_case(p));
            web.then_some(resto)?
        }
        None => sin_vista,
    };
    let autoridad = resto.split(['/', '?', '#', '\\']).next()?;
    // Lo que va antes de la arroba es un usuario, no el sitio.
    let anfitrion = autoridad.rsplit('@').next()?;
    let nombre = match anfitrion.split_once(':') {
        Some((nombre, puerto)) if puerto.bytes().all(|b| b.is_ascii_digit()) => nombre,
        Some(_) => return None,
        None => anfitrion,
    };
    let nombre = nombre.trim_end_matches('.').to_lowercase();
    let nombre = nombre.strip_prefix("www.").unwrap_or(&nombre);

    let parte_valida = |parte: &str| {
        !parte.is_empty()
            && parte
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    };
    let es_ip = nombre
        .rsplit('.')
        .next()
        .is_some_and(|fin| fin.bytes().all(|b| b.is_ascii_digit()));
    (nombre.contains('.') && !es_ip && nombre.split('.').all(parte_valida))
        .then(|| nombre.to_owned())
}

/// `dominio` es `sitio` o uno de sus subdominios.
pub fn pertenece(dominio: &str, sitio: &str) -> bool {
    dominio
        .strip_suffix(sitio)
        .is_some_and(|resto| resto.is_empty() || resto.ends_with('.'))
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

    #[test]
    fn pertenece_por_dominio_exacto_o_subdominio() {
        assert!(pertenece("youtube.com", "youtube.com"));
        assert!(pertenece("m.youtube.com", "youtube.com"));
        assert!(!pertenece("notyoutube.com", "youtube.com"));
        assert!(!pertenece("youtube.com.co", "youtube.com"));
        assert!(!pertenece("com", "youtube.com"));
    }
}
