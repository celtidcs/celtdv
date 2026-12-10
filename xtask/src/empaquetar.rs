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
//!    En Linux, además, la entrada de escritorio y el icono PNG
//!    (`escritorio`).
//! 3. Instala yt-dlp, ffmpeg y deno con el mismo instalador del programa
//!    (huella sha256 de la lista oficial y prueba de ejecución).
//! 4. Copia las licencias de los componentes desde el repositorio y
//!    comprueba la huella fijada de cada una (`xtask/empaquetado.toml`), sin
//!    usar la red.
//! 5. Deja solo lo que se publica y lo comprime: zip en Windows, tar.gz en
//!    Linux. Muestra la ruta y la huella sha256 del paquete.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use celtdv::config::{NOMBRE_ARCHIVO_CONFIGURACION, TEXTO_CONFIGURACION_POR_DEFECTO};
use celtdv::instalador::huella::EscritorConHuella;
use celtdv::instalador::{ModoDeComprobacion, ResultadoComprobacion};
use celtdv::plataforma::Plataforma;
use celtdv::rutas::CarpetasPortables;
use celtdv::servicio::Contexto;

use crate::{carpeta_target, escritorio, licencias, EnPaso, ErrorDeTarea, Resultado};

/// Nombre del programa en el paquete.
pub const NOMBRE: &str = celtdv::identidad::NOMBRE_TECNICO;

/// Versión del programa: la del crate celtdv, que la hereda del manifiesto
/// raíz. No se toma la de xtask.
pub const VERSION: &str = celtdv::VERSION;

/// Carpeta de licencias de los componentes, dentro de la carpeta de datos.
pub const CARPETA_LICENCIAS: &str = "licencias";

/// Archivos de la raíz del programa que viajan en el paquete:
/// (origen relativo a la raíz, nombre en el paquete). `probar-paquete`
/// comprueba que están.
pub const ARCHIVOS_DEL_PROGRAMA: [(&str, &str); 2] =
    [("LICENSE", "LICENSE"), ("README.md", "README.md")];

/// Carpeta de la documentación: se copia entera, con su mismo nombre y su
/// estructura, dentro del paquete.
pub const CARPETA_DOCUMENTACION: &str = "documentation";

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

/// Crea el paquete portable de la plataforma actual (pasos en la
/// documentación del módulo).
///
/// # Errores
/// El del primer paso que falle, con el nombre del paso.
pub fn ejecutar(raiz: &Path) -> Resultado<()> {
    let plataforma = Plataforma::actual()
        .map_err(|e| ErrorDeTarea::nuevo(e.to_string()))
        .en("plataforma")?;
    compilar(raiz).en("compilar")?;
    let salida = carpeta_target(raiz).join("paquete");
    let montaje = salida.join(carpeta_raiz_paquete());
    let ejecutable = montar(raiz, plataforma, &montaje).en("montar")?;
    let contexto = instalar_componentes(&ejecutable).en("instalar componentes")?;
    copiar_licencias(raiz, contexto.carpetas()).en("copiar licencias")?;
    dejar_solo_lo_publicable(contexto.carpetas()).en("limpiar")?;
    let paquete = salida.join(nombre_paquete(plataforma));
    comprimir(plataforma, &montaje, &paquete).en("comprimir")?;
    println!("paquete: {}", paquete.display());
    println!("sha256: {}", huella(&paquete).en("huella")?);
    Ok(())
}

/// Monta en `montaje`, vacía, el ejecutable, la configuración por defecto,
/// los archivos del programa, la documentación y, en Linux, la entrada de
/// escritorio. Devuelve la ruta del ejecutable montado.
fn montar(raiz: &Path, plataforma: Plataforma, montaje: &Path) -> Resultado<PathBuf> {
    borrar_carpeta(montaje)?;
    fs::create_dir_all(montaje).map_err(|e| error_disco(montaje, &e))?;
    let nombre = nombre_ejecutable(plataforma);
    let ejecutable = montaje.join(&nombre);
    copiar(
        &carpeta_target(raiz).join("release").join(&nombre),
        &ejecutable,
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
    if plataforma == Plataforma::Linux {
        escritorio::escribir(montaje)?;
    }
    Ok(ejecutable)
}

/// Instala yt-dlp, ffmpeg y deno junto a `ejecutable` con el instalador
/// del programa, mostrando el avance.
fn instalar_componentes(ejecutable: &Path) -> Resultado<Contexto> {
    let contexto =
        Contexto::desde_ejecutable(ejecutable).map_err(|e| ErrorDeTarea::nuevo(e.to_string()))?;
    let resultados = contexto
        .comprobar_actualizaciones(ModoDeComprobacion::Forzada, &mut |evento| {
            println!("{}", celtdv::textos::describir_evento(&evento));
        })
        .map_err(|e| ErrorDeTarea::nuevo(e.to_string()))?;
    for (componente, resultado) in &resultados {
        println!(
            "{}",
            celtdv::textos::describir_comprobacion(*componente, resultado)
        );
        if let ResultadoComprobacion::Fallida(e) = resultado {
            return Err(ErrorDeTarea::nuevo(e.to_string()));
        }
    }
    Ok(contexto)
}

/// Copia las licencias fijadas de los componentes a la carpeta de datos.
fn copiar_licencias(raiz: &Path, carpetas: &CarpetasPortables) -> Resultado<()> {
    let empaquetado = licencias::leer(licencias::TEXTO_DEL_EMPAQUETADO)?;
    licencias::copiar(
        raiz,
        &empaquetado,
        &carpetas.datos().join(CARPETA_LICENCIAS),
    )
}

/// Comprime el montaje: zip en Windows, tar.gz en Linux.
fn comprimir(plataforma: Plataforma, montaje: &Path, paquete: &Path) -> Resultado<()> {
    match plataforma {
        Plataforma::Windows => comprimir_zip(montaje, paquete),
        Plataforma::Linux => comprimir_tar_gz(montaje, paquete),
    }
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
        Err(format!("cargo build terminó con {estado}").into())
    }
}

/// Borra de la carpeta de datos lo que no se publica: cachés, temporales y
/// registro (el programa los vuelve a crear vacíos).
fn dejar_solo_lo_publicable(carpetas: &CarpetasPortables) -> Resultado<()> {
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

/// Huella sha256 de un archivo en hexadecimal, con el mismo cálculo que
/// el instalador.
pub fn huella(ruta: &Path) -> Resultado<String> {
    let mut archivo = File::open(ruta).map_err(|e| error_disco(ruta, &e))?;
    let mut calculo = EscritorConHuella::nuevo(io::sink());
    io::copy(&mut archivo, &mut calculo).map_err(|e| error_disco(ruta, &e))?;
    calculo.terminar().map_err(|e| error_disco(ruta, &e))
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
        ErrorDeTarea::nuevo(format!(
            "no se pudo copiar {} a {}: {e}",
            origen.display(),
            destino.display()
        ))
    })
}

fn escribir(ruta: &Path, bytes: &[u8]) -> Resultado<()> {
    fs::write(ruta, bytes).map_err(|e| error_disco(ruta, &e))
}

pub fn error_disco(ruta: &Path, error: &io::Error) -> ErrorDeTarea {
    ErrorDeTarea::disco(ruta, error)
}

#[cfg(test)]
mod pruebas;
