//! `cargo xtask empaquetar`: crea el paquete portable de la plataforma
//! actual.
//!
//! Pasos:
//! 1. `cargo build --release --package celtdv`.
//! 2. Carpeta de montaje nueva en `<target>/paquete/celtdv-<versión>/` con
//!    el ejecutable, `celtdv.toml` por defecto, `LICENSE`, el `README.md` de
//!    la raíz y `documentation/` entera en su propia carpeta: así las rutas
//!    que nombra la documentación son las mismas en el repositorio y en el
//!    paquete.
//! 3. Instala yt-dlp, ffmpeg y deno con el mismo instalador del programa
//!    (huella sha256 de la lista oficial y prueba de ejecución).
//! 4. Descarga las licencias de los componentes (`xtask/empaquetado.toml`).
//! 5. Deja solo lo que se publica y lo comprime: zip en Windows, tar.gz en
//!    Linux. Muestra la ruta y la huella sha256 del paquete.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use celtdv::aviso_de_version::descarga_https::DescargadorHttps;
use celtdv::config::{
    self, UrlHttps, NOMBRE_ARCHIVO_CONFIGURACION, TEXTO_CONFIGURACION_POR_DEFECTO,
};
use celtdv::instalador::descarga::FuenteDePaquetes;
use celtdv::plataforma::Plataforma;
use celtdv::servicio::Contexto;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{carpeta_target, Resultado};

/// Nombre del programa en el paquete.
pub const NOMBRE: &str = "celtdv";

/// Versión del programa: la del crate celtdv, que la hereda del manifiesto
/// raíz. No se toma la de xtask.
pub const VERSION: &str = celtdv::VERSION;

/// Carpeta de licencias de los componentes, dentro de la carpeta de datos.
pub const CARPETA_LICENCIAS: &str = "licencias";

/// Archivos de la raíz del programa que viajan en el paquete:
/// (origen relativo a la raíz, nombre en el paquete).
const ARCHIVOS_DEL_PROGRAMA: [(&str, &str); 2] =
    [("LICENSE", "LICENSE"), ("README.md", "README.md")];

/// Carpeta de la documentación: se copia entera, con su mismo nombre y su
/// estructura, dentro del paquete.
pub const CARPETA_DOCUMENTACION: &str = "documentation";

/// Configuración del empaquetado.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Empaquetado {
    licencias: Vec<Licencia>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Licencia {
    archivo: String,
    url: UrlHttps,
}

/// Nombre del ejecutable en la plataforma.
pub fn nombre_ejecutable(plataforma: Plataforma) -> String {
    match plataforma {
        Plataforma::Windows => format!("{NOMBRE}.exe"),
        Plataforma::Linux => NOMBRE.to_string(),
    }
}

/// Nombre del archivo del paquete. Lógica pura.
pub fn nombre_paquete(plataforma: Plataforma) -> String {
    match plataforma {
        Plataforma::Windows => format!("{NOMBRE}-{VERSION}-windows-x86_64.zip"),
        Plataforma::Linux => format!("{NOMBRE}-{VERSION}-linux-x86_64.tar.gz"),
    }
}

/// Carpeta raíz dentro del paquete.
pub fn carpeta_raiz_paquete() -> String {
    format!("{NOMBRE}-{VERSION}")
}

pub fn ejecutar(raiz: &Path) -> Resultado<()> {
    let plataforma = Plataforma::actual().map_err(|e| e.to_string())?;
    compilar(raiz)?;
    let target = carpeta_target(raiz);
    let salida = target.join("paquete");
    let montaje = salida.join(carpeta_raiz_paquete());
    borrar_carpeta(&montaje)?;
    fs::create_dir_all(&montaje).map_err(|e| error_disco(&montaje, &e))?;

    let ejecutable = nombre_ejecutable(plataforma);
    copiar(
        &target.join("release").join(&ejecutable),
        &montaje.join(&ejecutable),
    )?;
    escribir(
        &montaje.join(NOMBRE_ARCHIVO_CONFIGURACION),
        TEXTO_CONFIGURACION_POR_DEFECTO.as_bytes(),
    )?;
    for (origen, destino) in ARCHIVOS_DEL_PROGRAMA {
        copiar(&raiz.join(origen), &montaje.join(destino))?;
    }
    copiar_documentacion(
        &raiz.join(CARPETA_DOCUMENTACION),
        &montaje.join(CARPETA_DOCUMENTACION),
    )?;

    let contexto =
        Contexto::desde_ejecutable(&montaje.join(&ejecutable)).map_err(|e| e.to_string())?;
    let resultados = contexto
        .comprobar_actualizaciones(true, &mut |evento| {
            println!("{}", celtdv::textos::describir_evento(&evento));
        })
        .map_err(|e| e.to_string())?;
    for (componente, resultado) in &resultados {
        println!(
            "{}",
            celtdv::textos::describir_comprobacion(*componente, resultado)
        );
        if let celtdv::instalador::ResultadoComprobacion::Fallida(e) = resultado {
            return Err(e.to_string());
        }
    }
    descargar_licencias(raiz, &contexto.carpetas().datos().join(CARPETA_LICENCIAS))?;
    dejar_solo_lo_publicable(contexto.carpetas())?;

    let paquete = salida.join(nombre_paquete(plataforma));
    match plataforma {
        Plataforma::Windows => comprimir_zip(&montaje, &paquete)?,
        Plataforma::Linux => comprimir_tar_gz(&montaje, &paquete)?,
    }
    println!("paquete: {}", paquete.display());
    println!("sha256: {}", huella(&paquete)?);
    Ok(())
}

/// Copia la documentación a la raíz del montaje, con sus subcarpetas.
fn copiar_documentacion(origen: &Path, montaje: &Path) -> Resultado<()> {
    for archivo in archivos_de(origen)? {
        let relativa = archivo
            .strip_prefix(origen)
            .map_err(|_| format!("{} no está en {}", archivo.display(), origen.display()))?;
        let destino = montaje.join(relativa);
        if let Some(padre) = destino.parent() {
            fs::create_dir_all(padre).map_err(|e| error_disco(padre, &e))?;
        }
        copiar(&archivo, &destino)?;
    }
    Ok(())
}

fn compilar(raiz: &Path) -> Resultado<()> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let estado = Command::new(cargo)
        .args(["build", "--release", "--package", NOMBRE])
        .current_dir(raiz)
        .status()
        .map_err(|e| format!("no se pudo lanzar cargo: {e}"))?;
    if estado.success() {
        Ok(())
    } else {
        Err(format!("cargo build terminó con {estado}"))
    }
}

fn descargar_licencias(raiz: &Path, destino: &Path) -> Resultado<()> {
    let ruta = raiz.join("xtask").join("empaquetado.toml");
    let texto = fs::read_to_string(&ruta).map_err(|e| error_disco(&ruta, &e))?;
    let empaquetado: Empaquetado =
        toml::from_str(&texto).map_err(|e| format!("{}: {e}", ruta.display()))?;
    let general = config::por_defecto().map_err(|e| e.to_string())?.general;
    let fuente = DescargadorHttps::nuevo(&general);
    fs::create_dir_all(destino).map_err(|e| error_disco(destino, &e))?;
    for licencia in &empaquetado.licencias {
        if !celtdv::config::es_nombre_simple(&licencia.archivo) {
            return Err(format!(
                "nombre de licencia no válido: {}",
                licencia.archivo
            ));
        }
        let mut bytes = Vec::new();
        fuente
            .descargar(&licencia.url, &mut bytes, &mut |_, _| {})
            .map_err(|e| e.to_string())?;
        escribir(&destino.join(&licencia.archivo), &bytes)?;
        println!("licencia: {}", licencia.archivo);
    }
    Ok(())
}

/// Borra de la carpeta de datos lo que no se publica: cachés, temporales y
/// registro (el programa los vuelve a crear vacíos).
fn dejar_solo_lo_publicable(carpetas: &celtdv::rutas::CarpetasPortables) -> Resultado<()> {
    for carpeta in [
        carpetas.cache_ytdlp(),
        carpetas.cache_deno(),
        carpetas.temporales(),
        carpetas.registro(),
        carpetas.cache_graficos(),
    ] {
        borrar_carpeta(carpeta)?;
    }
    Ok(())
}

/// Archivos de una carpeta, recorrida entera, en orden.
pub fn archivos_de(carpeta: &Path) -> Resultado<Vec<PathBuf>> {
    let mut encontrados = Vec::new();
    let mut pendientes = vec![carpeta.to_path_buf()];
    while let Some(actual) = pendientes.pop() {
        for entrada in fs::read_dir(&actual).map_err(|e| error_disco(&actual, &e))? {
            let ruta = entrada.map_err(|e| error_disco(&actual, &e))?.path();
            if ruta.is_dir() {
                pendientes.push(ruta);
            } else {
                encontrados.push(ruta);
            }
        }
    }
    encontrados.sort();
    Ok(encontrados)
}

/// Ruta dentro del paquete: la carpeta raíz y la relativa con barras.
fn nombre_en_paquete(montaje: &Path, archivo: &Path) -> Resultado<String> {
    let relativa = archivo
        .strip_prefix(montaje)
        .map_err(|_| format!("{} no está en el montaje", archivo.display()))?;
    let partes: Vec<String> = relativa
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Ok(format!("{}/{}", carpeta_raiz_paquete(), partes.join("/")))
}

fn comprimir_zip(montaje: &Path, paquete: &Path) -> Resultado<()> {
    let archivo = File::create(paquete).map_err(|e| error_disco(paquete, &e))?;
    let mut zip = zip::ZipWriter::new(archivo);
    let opciones = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for ruta in archivos_de(montaje)? {
        let nombre = nombre_en_paquete(montaje, &ruta)?;
        zip.start_file(nombre, opciones)
            .map_err(|e| format!("zip: {e}"))?;
        let mut origen = File::open(&ruta).map_err(|e| error_disco(&ruta, &e))?;
        io::copy(&mut origen, &mut zip).map_err(|e| error_disco(&ruta, &e))?;
    }
    zip.finish().map_err(|e| format!("zip: {e}"))?;
    Ok(())
}

fn comprimir_tar_gz(montaje: &Path, paquete: &Path) -> Resultado<()> {
    let archivo = File::create(paquete).map_err(|e| error_disco(paquete, &e))?;
    let gz = flate2::write::GzEncoder::new(archivo, flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    for ruta in archivos_de(montaje)? {
        // append_path_with_name conserva los permisos (los binarios siguen
        // siendo ejecutables al extraer).
        tar.append_path_with_name(&ruta, nombre_en_paquete(montaje, &ruta)?)
            .map_err(|e| error_disco(&ruta, &e))?;
    }
    let gz = tar.into_inner().map_err(|e| error_disco(paquete, &e))?;
    gz.finish()
        .and_then(|mut f| f.flush())
        .map_err(|e| error_disco(paquete, &e))
}

/// Huella sha256 de un archivo en hexadecimal.
pub fn huella(ruta: &Path) -> Resultado<String> {
    let mut archivo = File::open(ruta).map_err(|e| error_disco(ruta, &e))?;
    let mut calculo = Sha256::new();
    io::copy(&mut archivo, &mut calculo).map_err(|e| error_disco(ruta, &e))?;
    Ok(calculo
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub fn borrar_carpeta(carpeta: &Path) -> Resultado<()> {
    match fs::remove_dir_all(carpeta) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(error_disco(carpeta, &e)),
    }
}

fn copiar(origen: &Path, destino: &Path) -> Resultado<()> {
    fs::copy(origen, destino).map(|_| ()).map_err(|e| {
        format!(
            "no se pudo copiar {} a {}: {e}",
            origen.display(),
            destino.display()
        )
    })
}

fn escribir(ruta: &Path, bytes: &[u8]) -> Resultado<()> {
    fs::write(ruta, bytes).map_err(|e| error_disco(ruta, &e))
}

pub fn error_disco(ruta: &Path, error: &io::Error) -> String {
    format!("{}: {error}", ruta.display())
}

#[cfg(test)]
mod pruebas;
