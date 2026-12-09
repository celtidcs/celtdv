//! `cargo xtask probar-paquete <archivo>`: prueba un paquete portable.
//!
//! 1. Lo extrae en una carpeta nueva (`<target>/paquete/prueba/`), con la
//!    extracción segura de zip y tar (sin salir de la carpeta).
//! 2. Comprueba que están el ejecutable, la configuración, la licencia, el
//!    README, la guía de la documentación, las licencias de los componentes
//!    (exactamente las fijadas, cada una con su huella), en Linux la
//!    entrada de escritorio y el icono PNG,
//!    y el estado de cada uno, y que cada archivo que nombran el README y los
//!    demás documentos está dentro del paquete.
//! 3. Ejecuta cada componente con su opción de versión desde el paquete.
//! 4. Arranca CeltDV en modo de inspección (sin ventana), pide el estado y
//!    sale, y comprueba la respuesta y el código de salida.

use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use celtdv::instalador::ProbadorBinarios;
use celtdv::plataforma::{Componente, Plataforma};
use celtdv::proceso::ProbadorPorProceso;
use celtdv::servicio::Contexto;

use crate::empaquetar::{
    archivos_de, borrar_carpeta, carpeta_raiz_paquete, error_disco, nombre_ejecutable,
    CARPETA_DOCUMENTACION, CARPETA_LICENCIAS,
};
use crate::enlaces::referencias_rotas;
use crate::{carpeta_target, escritorio, licencias, Resultado};

/// Peticiones de la prueba de arranque, una por línea.
const PETICIONES_DE_ARRANQUE: &str = "{\"accion\":\"estado\"}\n{\"accion\":\"salir\"}\n";

pub fn ejecutar(raiz: &Path, paquete: &Path) -> Resultado<()> {
    let plataforma = Plataforma::actual().map_err(|e| e.to_string())?;
    let prueba = carpeta_target(raiz).join("paquete").join("prueba");
    borrar_carpeta(&prueba)?;
    fs::create_dir_all(&prueba).map_err(|e| error_disco(&prueba, &e))?;
    extraer(paquete, &prueba)?;
    let base = prueba.join(carpeta_raiz_paquete());
    let ejecutable = base.join(nombre_ejecutable(plataforma));

    for necesario in [
        ejecutable.clone(),
        base.join(celtdv::config::NOMBRE_ARCHIVO_CONFIGURACION),
        base.join("LICENSE"),
        base.join("README.md"),
        base.join(CARPETA_DOCUMENTACION).join("README.md"),
    ] {
        comprobar_que_existe(&necesario)?;
    }
    if plataforma == Plataforma::Linux {
        escritorio::comprobar(&base)?;
    }
    let contexto = Contexto::desde_ejecutable(&ejecutable).map_err(|e| e.to_string())?;
    comprobar_enlaces(&base, contexto.carpetas().datos())?;
    if contexto.faltan_componentes() {
        return Err("al paquete le falta algún componente o su estado".into());
    }
    let empaquetado = licencias::leer(licencias::TEXTO_DEL_EMPAQUETADO)?;
    licencias::comprobar_carpeta(
        &empaquetado,
        &contexto.carpetas().datos().join(CARPETA_LICENCIAS),
    )?;
    println!(
        "licencias: {} con su huella fijada",
        empaquetado.licencias.len()
    );
    for version in contexto.versiones() {
        println!("{}", celtdv::textos::describir_version(&version));
    }
    for componente in Componente::TODOS {
        for binario in plataforma.binarios(componente) {
            let ruta = contexto
                .carpetas()
                .binarios()
                .join(binario.nombre_instalado);
            ProbadorPorProceso
                .probar(&ruta, componente.argumentos_version())
                .map_err(|e| e.to_string())?;
            println!("ejecuta: {}", binario.nombre_instalado);
        }
    }
    arrancar_en_inspeccion(&ejecutable, &prueba.join("inspeccion"))?;
    println!("paquete correcto: {}", paquete.display());
    Ok(())
}

/// Cada enlace relativo de los documentos del programa (los `.md` fuera de
/// la carpeta de datos, donde están las licencias de terceros) debe llevar a
/// un archivo del paquete.
fn comprobar_enlaces(base: &Path, datos: &Path) -> Resultado<()> {
    let documentos: Vec<_> = archivos_de(base)?
        .into_iter()
        .filter(|ruta| !ruta.starts_with(datos))
        .filter(|ruta| ruta.extension().is_some_and(|e| e == "md"))
        .collect();
    let mut rotos = Vec::new();
    for documento in &documentos {
        rotos.extend(referencias_rotas(base, documento)?);
    }
    if !rotos.is_empty() {
        return Err(format!(
            "archivos que nombra la documentación y no están en el paquete:\n  {}",
            rotos.join("\n  ")
        ));
    }
    println!(
        "documentación: {} documentos, todos los archivos que nombran están en el paquete",
        documentos.len()
    );
    Ok(())
}

fn comprobar_que_existe(ruta: &Path) -> Resultado<()> {
    if ruta.is_file() {
        Ok(())
    } else {
        Err(format!("falta en el paquete: {}", ruta.display()))
    }
}

fn extraer(paquete: &Path, destino: &Path) -> Resultado<()> {
    let archivo = File::open(paquete).map_err(|e| error_disco(paquete, &e))?;
    let nombre = paquete.to_string_lossy();
    if nombre.ends_with(".zip") {
        zip::ZipArchive::new(archivo)
            .and_then(|mut zip| zip.extract(destino))
            .map_err(|e| format!("zip: {e}"))
    } else if nombre.ends_with(".tar.gz") {
        tar::Archive::new(flate2::read::GzDecoder::new(archivo))
            .unpack(destino)
            .map_err(|e| error_disco(destino, &e))
    } else {
        Err(format!("formato de paquete desconocido: {nombre}"))
    }
}

/// Arranca CeltDV sin ventana, pide el estado y sale.
fn arrancar_en_inspeccion(ejecutable: &Path, carpeta: &Path) -> Resultado<()> {
    fs::create_dir_all(carpeta).map_err(|e| error_disco(carpeta, &e))?;
    let mut hijo = Command::new(ejecutable)
        .arg(celtdv::inspeccion::ARGUMENTO_DE_INSPECCION)
        .arg(celtdv::inspeccion::ARGUMENTO_DE_LA_CARPETA)
        .arg(carpeta)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("no se pudo arrancar {}: {e}", ejecutable.display()))?;
    if let Some(mut entrada) = hijo.stdin.take() {
        entrada
            .write_all(PETICIONES_DE_ARRANQUE.as_bytes())
            .map_err(|e| format!("entrada de la inspección: {e}"))?;
    }
    // Se lee cada respuesta para que la tubería no se llene.
    let mut respuestas = Vec::new();
    if let Some(salida) = hijo.stdout.take() {
        for linea in BufReader::new(salida).lines() {
            respuestas.push(linea.map_err(|e| format!("salida de la inspección: {e}"))?);
        }
    }
    let estado = hijo.wait().map_err(|e| format!("inspección: {e}"))?;
    let primera: serde_json::Value = respuestas
        .first()
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or("la inspección no respondió al estado")?;
    let titulo = primera["estado"]["titulo_de_la_ventana"]
        .as_str()
        .unwrap_or_default();
    if !estado.success() || primera["ok"] != true || titulo != celtdv::textos::TITULO {
        return Err(format!(
            "la inspección no arrancó bien (salida {estado}, respuesta {primera})"
        ));
    }
    println!("arranca: inspección sin ventana, título «{titulo}»");
    Ok(())
}
