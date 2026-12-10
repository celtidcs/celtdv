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
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use celtdv::instalador::ProbadorBinarios;
use celtdv::plataforma::{Componente, Plataforma};
use celtdv::proceso::ProbadorPorProceso;
use celtdv::servicio::Contexto;
use celtdv::sincronizacion::bloquear;
use celtdv::tiempo_maximo::con_tiempo_maximo;

use crate::empaquetar::{
    archivos_de, borrar_carpeta, carpeta_raiz_paquete, error_disco, nombre_ejecutable,
    ARCHIVOS_DEL_PROGRAMA, CARPETA_DOCUMENTACION, CARPETA_LICENCIAS,
};
use crate::enlaces::referencias_rotas;
use crate::{carpeta_target, escritorio, licencias, EnPaso, ErrorDeTarea, Resultado};

/// Guía de la documentación, que tiene que estar en su carpeta.
const GUIA_DE_LA_DOCUMENTACION: &str = "README.md";

/// Tiempo máximo del arranque en inspección: pedir el estado y salir
/// tarda menos de un segundo; con 60 s, un programa colgado no deja la
/// prueba esperando para siempre.
const TIEMPO_MAXIMO_DE_ARRANQUE: Duration = Duration::from_secs(60);

/// Peticiones de la prueba de arranque, una por línea.
const PETICIONES_DE_ARRANQUE: &str = "{\"accion\":\"estado\"}\n{\"accion\":\"salir\"}\n";

/// Prueba el paquete `paquete` (pasos en la documentación del módulo).
///
/// # Errores
/// El del primer paso que falle, con el nombre del paso.
pub fn ejecutar(raiz: &Path, paquete: &Path) -> Resultado<()> {
    let plataforma = Plataforma::actual()
        .map_err(|e| ErrorDeTarea::nuevo(e.to_string()))
        .en("plataforma")?;
    let prueba = carpeta_target(raiz).join("paquete").join("prueba");
    borrar_carpeta(&prueba).en("preparar")?;
    fs::create_dir_all(&prueba)
        .map_err(|e| error_disco(&prueba, &e))
        .en("preparar")?;
    extraer(paquete, &prueba).en("extraer")?;
    let base = prueba.join(carpeta_raiz_paquete());
    let ejecutable = base.join(nombre_ejecutable(plataforma));
    let contexto = comprobar_contenido(plataforma, &base, &ejecutable).en("contenido")?;
    probar_componentes(plataforma, &contexto).en("componentes")?;
    arrancar_en_inspeccion(&ejecutable, &prueba.join("inspeccion")).en("arranque")?;
    println!("paquete correcto: {}", paquete.display());
    Ok(())
}

/// Comprueba que el paquete extraído en `base` tiene sus archivos, sus
/// enlaces, sus componentes con su estado y las licencias fijadas.
fn comprobar_contenido(
    plataforma: Plataforma,
    base: &Path,
    ejecutable: &Path,
) -> Resultado<Contexto> {
    comprobar_que_existe(ejecutable)?;
    comprobar_que_existe(&base.join(celtdv::config::NOMBRE_ARCHIVO_CONFIGURACION))?;
    for (_, en_el_paquete) in ARCHIVOS_DEL_PROGRAMA {
        comprobar_que_existe(&base.join(en_el_paquete))?;
    }
    comprobar_que_existe(
        &base
            .join(CARPETA_DOCUMENTACION)
            .join(GUIA_DE_LA_DOCUMENTACION),
    )?;
    if plataforma == Plataforma::Linux {
        escritorio::comprobar(base)?;
    }
    let contexto =
        Contexto::desde_ejecutable(ejecutable).map_err(|e| ErrorDeTarea::nuevo(e.to_string()))?;
    comprobar_enlaces(base, contexto.carpetas().datos())?;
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
    Ok(contexto)
}

/// Ejecuta cada binario de cada componente con su opción de versión.
fn probar_componentes(plataforma: Plataforma, contexto: &Contexto) -> Resultado<()> {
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
                .map_err(|e| ErrorDeTarea::nuevo(e.to_string()))?;
            println!("ejecuta: {}", binario.nombre_instalado);
        }
    }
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
        )
        .into());
    }
    println!(
        "documentación: {} documentos, todos los archivos que nombran están en el paquete",
        documentos.len()
    );
    Ok(())
}

/// Lee las líneas de la salida de la inspección hasta que se cierre.
fn leer_respuestas(salida: Option<ChildStdout>) -> Resultado<Vec<String>> {
    let Some(salida) = salida else {
        return Ok(Vec::new());
    };
    BufReader::new(salida)
        .lines()
        .map(|linea| linea.map_err(|e| format!("salida de la inspección: {e}").into()))
        .collect()
}

fn comprobar_que_existe(ruta: &Path) -> Resultado<()> {
    if ruta.is_file() {
        Ok(())
    } else {
        Err(format!("falta en el paquete: {}", ruta.display()).into())
    }
}

fn extraer(paquete: &Path, destino: &Path) -> Resultado<()> {
    let archivo = File::open(paquete).map_err(|e| error_disco(paquete, &e))?;
    let nombre = paquete.to_string_lossy();
    if nombre.ends_with(".zip") {
        zip::ZipArchive::new(archivo)
            .and_then(|mut zip| zip.extract(destino))
            .map_err(|e| format!("zip: {e}").into())
    } else if nombre.ends_with(".tar.gz") {
        tar::Archive::new(flate2::read::GzDecoder::new(archivo))
            .unpack(destino)
            .map_err(|e| error_disco(destino, &e))
    } else {
        Err(format!("formato de paquete desconocido: {nombre}").into())
    }
}

/// Arranca CeltDV sin ventana, pide el estado y sale.
fn arrancar_en_inspeccion(ejecutable: &Path, carpeta: &Path) -> Resultado<()> {
    let hijo = lanzar_inspeccion(ejecutable, carpeta)?;
    let (estado, respuestas) = esperar_respuestas(hijo)?;
    let titulo = comprobar_arranque(estado, &respuestas)?;
    println!("arranca: inspección sin ventana, título «{titulo}»");
    Ok(())
}

/// Lanza CeltDV en modo de inspección sobre `carpeta` y le escribe las
/// peticiones del arranque.
fn lanzar_inspeccion(ejecutable: &Path, carpeta: &Path) -> Resultado<Child> {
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
    Ok(hijo)
}

/// Lee las respuestas de la inspección hasta que termina, con el tope de
/// [`TIEMPO_MAXIMO_DE_ARRANQUE`], y devuelve cómo acabó y lo que respondió.
fn esperar_respuestas(mut hijo: Child) -> Resultado<(ExitStatus, Vec<String>)> {
    let salida = hijo.stdout.take();
    let hijo = Mutex::new(hijo);
    // Se lee cada respuesta para que la tubería no se llene; si vence el
    // tiempo, se mata el programa, lo que cierra su salida y acaba la
    // lectura.
    let (respuestas, vencido) = con_tiempo_maximo(
        TIEMPO_MAXIMO_DE_ARRANQUE,
        || {
            let _ = bloquear(&hijo).kill();
        },
        || leer_respuestas(salida),
    );
    let estado = bloquear(&hijo)
        .wait()
        .map_err(|e| format!("inspección: {e}"))?;
    if vencido {
        return Err(format!(
            "la inspección no terminó en {} s",
            TIEMPO_MAXIMO_DE_ARRANQUE.as_secs()
        )
        .into());
    }
    Ok((estado, respuestas?))
}

/// Comprueba que la inspección salió bien y respondió al estado con el
/// título de la ventana; devuelve ese título.
fn comprobar_arranque(estado: ExitStatus, respuestas: &[String]) -> Resultado<String> {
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
        )
        .into());
    }
    Ok(titulo.to_string())
}
