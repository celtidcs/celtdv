//! Vigilancia de que lo que se publicará del programa no contiene datos
//! privados: rutas del equipo, carpetas personales, direcciones de redes
//! privadas, correos distintos del que asigna GitHub, referencias al método
//! de trabajo interno ni, si existe junto al
//! repositorio de bibliotecas, los fragmentos de su lista privada. Es la
//! misma vigilancia que llevan las bibliotecas copiadas en `bibliotecas/`,
//! que tienen su propia prueba; aquí se vigila además que lo que se publica
//! de ellas no tenga referencias al método de trabajo y que sus partes que
//! no se publican (documentación para quien las integra y la prueba que la
//! vigila) estén fuera del control de versiones.

use std::path::{Path, PathBuf};

/// Lo que se publica del programa, relativo a la raíz del crate.
const LO_QUE_SE_PUBLICA: [&str; 12] = [
    "README.md",
    "src",
    "tests",
    "documentation",
    "xtask",
    "recursos",
    ".cargo",
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "LICENSE",
    ".gitignore",
];

/// Lista privada de fragmentos prohibidos, junto al repositorio de las
/// bibliotecas. Solo existe en el equipo de desarrollo; nunca se copia al
/// programa. Donde no está, la prueba se queda con las formas genéricas.
const LISTA_PRIVADA: [&str; 2] = ["repositorio", "fragmentos-privados.txt"];

/// Carpeta con las copias de las bibliotecas propias, relativa a la raíz.
const CARPETA_DE_BIBLIOTECAS: &str = "bibliotecas";

/// Partes de cada biblioteca copiada que no se publican con el programa,
/// relativas a la carpeta de la biblioteca: su documentación para quien la
/// integra y la prueba que vigila esa documentación. Es el mismo criterio
/// con el que los demás programas del autor publican sus copias (registro
/// común de las bibliotecas). Las copias siguen íntegras en el equipo de
/// desarrollo; estas partes solo quedan fuera del control de versiones.
/// Una carpeta termina en `/`.
const NO_SE_PUBLICA_DE_CADA_BIBLIOTECA: [&str; 2] = [
    "documentacion/",
    "tests/documentacion_sin_rastros_internos.rs",
];

/// Exclusiones locales de git, relativas a la raíz: ahí van las de lo que
/// no se publica, y no en el `.gitignore` publicado (orden del autor del
/// 2026-12-06). Solo existe en el repositorio de desarrollo.
const EXCLUSIONES_LOCALES: [&str; 3] = [".git", "info", "exclude"];

/// Única forma admitida de una línea de exclusión de una parte de las
/// bibliotecas: atada a la raíz y válida para todas ellas.
fn patron_de_exclusion(parte: &str) -> String {
    format!("/{CARPETA_DE_BIBLIOTECAS}/*/{parte}")
}

/// Ruta de `archivo` relativa a `base`, con `/` como separador.
fn relativa(base: &Path, archivo: &Path) -> String {
    archivo
        .strip_prefix(base)
        .unwrap_or(archivo)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Si la ruta, relativa a la carpeta de una biblioteca, es de una parte
/// que no se publica.
fn no_se_publica(relativa_a_la_biblioteca: &str) -> bool {
    NO_SE_PUBLICA_DE_CADA_BIBLIOTECA
        .iter()
        .any(|parte| relativa_a_la_biblioteca.starts_with(parte))
}

/// Único dominio de correo admitido: el que asigna GitHub.
const DOMINIO_DE_CORREO_ADMITIDO: &str = "users.noreply.github.com";

/// Extensiones de los archivos de texto que se revisan.
/// `""` cubre los archivos sin extensión, como `LICENSE` o `.gitignore`.
const EXTENSIONES_DE_TEXTO: [&str; 10] = [
    "rs", "toml", "lock", "md", "json", "sh", "ps1", "rc", "txt", "",
];

fn archivos_de(carpeta: &Path, encontrados: &mut Vec<PathBuf>) {
    let Ok(entradas) = std::fs::read_dir(carpeta) else {
        return;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            archivos_de(&ruta, encontrados);
        } else {
            encontrados.push(ruta);
        }
    }
}

fn es_de_texto(ruta: &Path) -> bool {
    let extension = ruta
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    EXTENSIONES_DE_TEXTO.contains(&extension.as_str())
}

/// Una letra suelta, dos puntos y una barra.
fn tiene_letra_de_unidad(texto: &str) -> bool {
    let letras: Vec<char> = texto.chars().collect();
    letras.windows(3).enumerate().any(|(i, trozo)| {
        let suelta = i == 0 || !letras[i - 1].is_alphanumeric();
        suelta
            && trozo[0].is_ascii_alphabetic()
            && trozo[1] == ':'
            && matches!(trozo[2], '/' | '\\')
    })
}

/// Carpetas personales y redes privadas; las formas se componen aquí para
/// que este archivo no las contenga tal cual.
fn tiene_ruta_personal_o_red_privada(texto: &str) -> bool {
    let formas = [
        format!("{0}home{0}", '/'),
        format!("{0}users{0}", '/'),
        format!("{0}users{0}", '\\'),
        format!("{}.{}.", 192, 168),
    ];
    formas.iter().any(|forma| texto.contains(forma.as_str()))
}

/// Referencias al método de trabajo interno (carpeta de trabajo local,
/// archivos de instrucciones y asistentes), que no se publican. Las formas
/// se componen aquí para que este archivo no las contenga tal cual.
fn tiene_referencia_al_metodo(texto: &str) -> bool {
    let formas = [
        format!(".{}{}", "ges", "tor"),
        format!("{}{}", "cla", "ude"),
        format!("{}{}.md", "age", "nts"),
        format!("sub{}{}", "age", "nte"),
        format!("{}{}", "co", "dex"),
        format!("{}{}", "gem", "ini"),
        format!("{}{}", "anth", "ropic"),
    ];
    formas.iter().any(|forma| texto.contains(forma.as_str()))
}

/// Documento y apartado con el texto del autor del programa, que cuenta
/// cómo se hizo y lleva su nombre en el título (orden del autor del
/// 2026-12-06: el mismo apartado que los demás programas publicados del
/// autor). Es la única mención permitida del método de trabajo y el único
/// sitio donde puede aparecer el nombre del autor aunque esté en la lista
/// privada. Sus líneas se revisan igual que las demás salvo por esas dos
/// excepciones; ver [`motivos_de_la_linea`].
const DOCUMENTO_CON_TEXTO_DEL_AUTOR: &str = "README.md";
const TITULO_SIGUIENTE_AL_TEXTO_DEL_AUTOR: &str = "Licencia";

/// Título del apartado del autor. Se compone aquí para que este archivo,
/// que también se publica y se revisa, no lleve el nombre tal cual: si
/// la lista privada lo contiene, fuera del apartado tiene que saltar.
fn titulo_del_texto_del_autor() -> String {
    format!("Sobre {}{}", "Celti", "lander")
}

/// Para cada línea del texto, si pertenece al apartado del autor: desde su
/// título hasta el título siguiente, sin incluirlo. Si el apartado no está
/// cerrado por ese título, no se exime ninguna línea.
fn lineas_del_texto_del_autor(lineas: &[&str]) -> Vec<bool> {
    let titulo = titulo_del_texto_del_autor();
    let inicio = lineas.iter().position(|l| l.trim() == titulo);
    let fin = inicio.and_then(|i| {
        lineas[i..]
            .iter()
            .position(|l| l.trim() == TITULO_SIGUIENTE_AL_TEXTO_DEL_AUTOR)
            .map(|n| i + n)
    });
    (0..lineas.len())
        .map(|n| matches!((inicio, fin), (Some(i), Some(f)) if (i..f).contains(&n)))
        .collect()
}

fn correos_no_admitidos(texto: &str) -> Vec<String> {
    let de_correo = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+');
    let mut correos = Vec::new();
    for (posicion, _) in texto.match_indices('@') {
        let antes: String = texto[..posicion]
            .chars()
            .rev()
            .take_while(|c| de_correo(*c))
            .collect();
        let despues: String = texto[posicion + 1..]
            .chars()
            .take_while(|c| de_correo(*c))
            .collect();
        let despues = despues.trim_end_matches('.');
        if !antes.is_empty() && despues.contains('.') && despues != DOMINIO_DE_CORREO_ADMITIDO {
            correos.push(format!(
                "{}@{despues}",
                antes.chars().rev().collect::<String>()
            ));
        }
    }
    correos
}

/// El fragmento aparece como tal, sin ir pegado a letras o cifras.
fn contiene_fragmento(texto: &str, fragmento: &str) -> bool {
    let pegado = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    texto.match_indices(fragmento).any(|(posicion, _)| {
        let antes = texto[..posicion].chars().next_back();
        let despues = texto[posicion + fragmento.len()..].chars().next();
        let primera = fragmento.chars().next();
        let ultima = fragmento.chars().next_back();
        !(pegado(primera) && pegado(antes)) && !(pegado(ultima) && pegado(despues))
    })
}

/// Un fragmento de la lista privada que se admite dentro del apartado del
/// autor: solo el que forma parte de su título, es decir, su nombre. Los
/// demás fragmentos saltan también dentro del apartado.
fn fragmento_admitido_en_el_texto_del_autor(fragmento: &str) -> bool {
    titulo_del_texto_del_autor()
        .to_lowercase()
        .contains(fragmento)
}

/// Motivos de queja de una línea (ya en minúsculas). `del_autor` dice si
/// la línea es del apartado del autor, donde se admiten las referencias al
/// método y el nombre del autor, y nada más.
fn motivos_de_la_linea(minusculas: &str, privados: &[String], del_autor: bool) -> Vec<String> {
    let mut motivos = Vec::new();
    if tiene_letra_de_unidad(minusculas) {
        motivos.push("una ruta con letra de unidad".to_string());
    }
    if tiene_ruta_personal_o_red_privada(minusculas) {
        motivos.push("una carpeta personal o una red privada".to_string());
    }
    if !del_autor && tiene_referencia_al_metodo(minusculas) {
        motivos.push("una referencia al método de trabajo interno".to_string());
    }
    for correo in correos_no_admitidos(minusculas) {
        motivos.push(format!("el correo {correo}"));
    }
    for fragmento in privados
        .iter()
        .filter(|f| contiene_fragmento(minusculas, f))
        .filter(|f| !(del_autor && fragmento_admitido_en_el_texto_del_autor(f)))
    {
        motivos.push(format!("un fragmento de la lista privada («{fragmento}»)"));
    }
    motivos
}

fn fragmentos_privados(raiz: &Path) -> Vec<String> {
    let Some(carpeta) = raiz.parent() else {
        return Vec::new();
    };
    let ruta = LISTA_PRIVADA
        .iter()
        .fold(carpeta.to_path_buf(), |r, p| r.join(p));
    std::fs::read_to_string(ruta)
        .unwrap_or_default()
        .lines()
        .map(|linea| linea.trim().to_lowercase())
        .filter(|linea| !linea.is_empty() && !linea.starts_with('#'))
        .collect()
}

#[test]
fn el_programa_no_contiene_datos_privados() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let privados = fragmentos_privados(raiz);
    let mut archivos = Vec::new();
    for nombre in LO_QUE_SE_PUBLICA {
        let ruta = raiz.join(nombre);
        if ruta.is_dir() {
            archivos_de(&ruta, &mut archivos);
        } else if ruta.is_file() {
            archivos.push(ruta);
        }
    }
    archivos.retain(|a| es_de_texto(a));
    archivos.sort();
    assert!(archivos.len() >= 20, "faltan archivos: {archivos:?}");
    let mut quejas = Vec::new();
    for archivo in archivos {
        let Ok(texto) = std::fs::read_to_string(&archivo) else {
            continue;
        };
        let lineas: Vec<&str> = texto.lines().collect();
        let del_autor = if archivo == raiz.join(DOCUMENTO_CON_TEXTO_DEL_AUTOR) {
            lineas_del_texto_del_autor(&lineas)
        } else {
            vec![false; lineas.len()]
        };
        for (indice, linea) in lineas.iter().enumerate() {
            let minusculas = linea.to_lowercase();
            for motivo in motivos_de_la_linea(&minusculas, &privados, del_autor[indice]) {
                quejas.push(format!("{}:{}: {motivo}", archivo.display(), indice + 1));
            }
        }
    }
    assert!(
        quejas.is_empty(),
        "el programa no puede contener datos privados:\n  - {}",
        quejas.join("\n  - ")
    );
}

#[test]
fn las_formas_genericas_distinguen_lo_legitimo() {
    assert!(tiene_letra_de_unidad(&format!("en {}:{}x", 'm', '\\')));
    assert!(!tiene_letra_de_unidad("https://github.com/yt-dlp/yt-dlp"));
    assert!(tiene_ruta_personal_o_red_privada(&format!(
        "{0}home{0}x",
        '/'
    )));
    assert!(!tiene_ruta_personal_o_red_privada(
        "~/.cache/mesa_shader_cache"
    ));
    assert!(tiene_referencia_al_metodo(&format!(
        "ver {}{}/",
        ".ges", "tor"
    )));
    assert!(tiene_referencia_al_metodo(&format!(
        "/{}{}.md",
        "age", "nts"
    )));
    assert!(!tiene_referencia_al_metodo(
        "let agente = ureq::agent::new();"
    ));
    assert!(!tiene_referencia_al_metodo("user-agent: celtdv/0.3.0"));
    let ajeno = format!("alguien{}ejemplo.com", '@');
    assert_eq!(correos_no_admitidos(&ajeno), vec![ajeno]);
    let admitido = format!("celtidcs{}{DOMINIO_DE_CORREO_ADMITIDO}", '@');
    assert!(correos_no_admitidos(&admitido).is_empty());
}

#[test]
fn solo_se_exime_el_apartado_del_autor() {
    let metodo = format!("{}{}", "cla", "ude");
    let titulo = titulo_del_texto_del_autor();
    let lineas = [
        "Título",
        metodo.as_str(),
        titulo.as_str(),
        metodo.as_str(),
        "",
        TITULO_SIGUIENTE_AL_TEXTO_DEL_AUTOR,
        metodo.as_str(),
    ];
    assert_eq!(
        lineas_del_texto_del_autor(&lineas),
        vec![false, false, true, true, true, false, false]
    );
    // Sin el título que lo cierra, no se exime nada.
    let abierto = [titulo.as_str(), metodo.as_str()];
    assert_eq!(lineas_del_texto_del_autor(&abierto), vec![false, false]);
}

#[test]
fn en_el_apartado_del_autor_solo_se_admite_su_nombre_de_la_lista_privada() {
    // Lista privada de ejemplo: el nombre del autor (que la lista real
    // puede contener) y otro dato cualquiera.
    let nombre = format!("{}{}", "celti", "lander");
    let otro = "fulano de tal".to_string();
    let privados = vec![nombre.clone(), otro.clone()];
    let titulo = titulo_del_texto_del_autor().to_lowercase();
    // Dentro del apartado: el título con el nombre se admite...
    assert!(motivos_de_la_linea(&titulo, &privados, true).is_empty());
    // ...pero cualquier otro fragmento de la lista salta igual.
    let con_otro = format!("lo escribió {otro}.");
    assert_eq!(motivos_de_la_linea(&con_otro, &privados, true).len(), 1);
    // Fuera del apartado, el nombre también salta.
    assert_eq!(motivos_de_la_linea(&titulo, &privados, false).len(), 1);
    let suelto = format!("hecho por {nombre}");
    assert_eq!(motivos_de_la_linea(&suelto, &privados, false).len(), 1);
    // El apartado no exime de las formas genéricas.
    let ruta = format!("en {}:{}x", 'm', '\\');
    assert_eq!(motivos_de_la_linea(&ruta, &privados, true).len(), 1);
    // Y sí de las referencias al método, como antes.
    let metodo = format!("{}{}", "co", "dex");
    assert!(motivos_de_la_linea(&metodo, &privados, true).is_empty());
    assert_eq!(motivos_de_la_linea(&metodo, &privados, false).len(), 1);
}

#[test]
fn lo_que_se_publica_de_las_bibliotecas_no_nombra_el_metodo() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join(CARPETA_DE_BIBLIOTECAS);
    let mut archivos = Vec::new();
    archivos_de(&raiz, &mut archivos);
    archivos.retain(|a| es_de_texto(a));
    archivos.sort();
    let mut revisados = 0;
    let mut quejas = Vec::new();
    for archivo in archivos {
        let ruta = relativa(&raiz, &archivo);
        // La primera parte es el nombre de la biblioteca.
        let Some((_, dentro)) = ruta.split_once('/') else {
            continue;
        };
        if no_se_publica(dentro) {
            continue;
        }
        let Ok(texto) = std::fs::read_to_string(&archivo) else {
            continue;
        };
        revisados += 1;
        for (indice, linea) in texto.lines().enumerate() {
            if tiene_referencia_al_metodo(&linea.to_lowercase()) {
                quejas.push(format!("{ruta}:{}", indice + 1));
            }
        }
    }
    assert!(revisados >= 20, "faltan archivos: {revisados}");
    assert!(
        quejas.is_empty(),
        "lo que se publica de las bibliotecas no puede nombrar el método de trabajo:\n  - {}",
        quejas.join("\n  - ")
    );
}

#[test]
fn las_partes_de_las_bibliotecas_que_no_se_publican_se_reconocen() {
    assert!(no_se_publica("documentacion/indice.md"));
    assert!(no_se_publica("tests/documentacion_sin_rastros_internos.rs"));
    assert!(!no_se_publica("src/pruebas.rs"));
    assert!(!no_se_publica("tests/otra.rs"));
    assert!(!no_se_publica("README.md"));
    let raiz = Path::new("bibliotecas");
    assert_eq!(
        relativa(raiz, &raiz.join("b").join("documentacion").join("x.md")),
        "b/documentacion/x.md"
    );
}

#[test]
fn las_partes_de_las_bibliotecas_que_no_se_publican_estan_excluidas() {
    // Solo en el repositorio de desarrollo, que es el que se publica: una
    // copia sin git (como la de un paquete) no tiene nada que excluir.
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ruta = EXCLUSIONES_LOCALES
        .iter()
        .fold(raiz.to_path_buf(), |r, p| r.join(p));
    let Ok(exclusiones) = std::fs::read_to_string(&ruta) else {
        return;
    };
    let lineas: Vec<&str> = exclusiones.lines().map(str::trim).collect();
    for parte in NO_SE_PUBLICA_DE_CADA_BIBLIOTECA {
        let patron = patron_de_exclusion(parte);
        assert!(
            lineas.contains(&patron.as_str()),
            "falta la exclusión {patron} en {}",
            ruta.display()
        );
    }
}
