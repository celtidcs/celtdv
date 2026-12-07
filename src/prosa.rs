//! Vigilancia de que la documentación del usuario está escrita en prosa,
//! sin marcas de Markdown (orden del autor del 2026-12-06): sin títulos con
//! almohadilla, listas, tablas, citas, negritas, código ni enlaces. Los
//! títulos de apartado son una línea de texto sola.

use std::path::{Path, PathBuf};

/// Documentos del usuario, relativos a la raíz del crate: el README y toda
/// la carpeta de documentación.
const DOCUMENTO_PRINCIPAL: &str = "README.md";
const CARPETA_DOCUMENTACION: &str = "documentation";

/// Terminación de los documentos que se revisan.
const TERMINACION_DOCUMENTO: &str = "md";

/// Comienzos de línea que son marcas de Markdown: títulos, listas, citas y
/// tablas.
const COMIENZOS_PROHIBIDOS: [&str; 6] = ["#", "- ", "* ", "+ ", "> ", "|"];

/// Marcas de Markdown en cualquier lugar de la línea: código, negrita,
/// enlaces e imágenes.
const MARCAS_PROHIBIDAS: [&str; 5] = ["`", "**", "__", "](", "!["];

fn documentos(carpeta: &Path, encontrados: &mut Vec<PathBuf>) {
    let Ok(entradas) = std::fs::read_dir(carpeta) else {
        return;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            documentos(&ruta, encontrados);
        } else if ruta.extension().is_some_and(|e| e == TERMINACION_DOCUMENTO) {
            encontrados.push(ruta);
        }
    }
}

/// Indica si la línea empieza como un elemento de lista numerada: cifras
/// seguidas de punto o paréntesis y un espacio.
fn es_lista_numerada(linea: &str) -> bool {
    let cifras = linea.chars().take_while(char::is_ascii_digit).count();
    cifras > 0 && (linea[cifras..].starts_with(". ") || linea[cifras..].starts_with(") "))
}

/// Marcas de Markdown que tiene una línea.
fn marcas(linea: &str) -> Vec<&'static str> {
    let recortada = linea.trim_start();
    let mut encontradas: Vec<&'static str> = COMIENZOS_PROHIBIDOS
        .iter()
        .filter(|c| recortada.starts_with(*c))
        .copied()
        .collect();
    if es_lista_numerada(recortada) {
        encontradas.push("lista numerada");
    }
    encontradas.extend(MARCAS_PROHIBIDAS.iter().filter(|m| linea.contains(*m)));
    encontradas
}

#[test]
fn la_documentacion_del_usuario_esta_en_prosa() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut archivos = vec![raiz.join(DOCUMENTO_PRINCIPAL)];
    documentos(&raiz.join(CARPETA_DOCUMENTACION), &mut archivos);
    assert!(archivos.len() >= 10, "faltan documentos: {archivos:?}");
    let mut quejas = Vec::new();
    for archivo in &archivos {
        let Ok(texto) = std::fs::read_to_string(archivo) else {
            quejas.push(format!("{}: no se puede leer", archivo.display()));
            continue;
        };
        for (indice, linea) in texto.lines().enumerate() {
            for marca in marcas(linea) {
                quejas.push(format!("{}:{}: «{marca}»", archivo.display(), indice + 1));
            }
        }
    }
    assert!(
        quejas.is_empty(),
        "la documentación lleva marcas de Markdown:\n  - {}",
        quejas.join("\n  - ")
    );
}

#[test]
fn las_marcas_se_distinguen_de_la_prosa() {
    for con_marca in [
        "# Título",
        "## Apartado",
        "- elemento",
        "* elemento",
        "1. paso",
        "| a | b |",
        "> cita",
        "usa `cargo`",
        "**negrita**",
        "[texto](a.md)",
    ] {
        assert!(!marcas(con_marca).is_empty(), "{con_marca}");
    }
    for prosa in [
        "Licencia",
        "El valor comprobar_version_nueva se pone a false.",
        "La regla mp4>mp4/webm>webm/mkv y la marca [!] de los errores.",
        "En 2026 salió la versión 0.3.0 (https://github.com/celtidcs/celtdv).",
        "Se usa -P con la carpeta y -o con la plantilla.",
    ] {
        assert!(marcas(prosa).is_empty(), "{prosa}: {:?}", marcas(prosa));
    }
}
