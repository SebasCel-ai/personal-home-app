/// Minúsculas y sin tildes, para comparar. También acepta las tildes sueltas
/// de los archivos creados en macOS.
pub fn plegar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            otra => otra,
        })
        .collect()
}

/// Qué líneas están dentro de un bloque de código. Una cerca sin cerrar no
/// cuenta: al empezar a escribirla no debe tragarse el resto de la nota.
pub(super) fn lineas_de_codigo(lineas: &[&str]) -> Vec<bool> {
    let mut codigo = vec![false; lineas.len()];
    let mut i = 0;
    while i < lineas.len() {
        if let Some((signo, largo)) = cerca(lineas[i]) {
            let cierre = (i + 1..lineas.len()).find(|&j| {
                cerca(lineas[j]).is_some_and(|(otro, cuantos)| otro == signo && cuantos >= largo)
                    && lineas[j].trim().chars().all(|c| c == signo)
            });
            if let Some(cierre) = cierre {
                codigo[i..=cierre].fill(true);
                i = cierre;
            }
        }
        i += 1;
    }
    codigo
}

fn cerca(linea: &str) -> Option<(char, usize)> {
    let linea = linea.trim_start();
    let signo = linea.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let largo = linea.chars().take_while(|c| *c == signo).count();
    // "```hola```" en una sola línea es código corto, no una cerca.
    (largo >= 3 && !linea[largo..].contains('`')).then_some((signo, largo))
}
