//! Todos los textos que ve el usuario, en un solo sitio y en español.

use crate::argumentos::{Calidad, Formato, Resolucion};
use crate::errores::{Error, MotivoCarpeta, MotivoInvalidez};
use crate::historial::{EntradaHistorial, ResultadoDescarga};
use crate::instalador::ResultadoComprobacion;
use crate::instalador::{Avance, EventoPreparacion};
use crate::plataforma::Componente;
use crate::proceso::LineaSalida;
use crate::servicio::VersionInstalada;

/// Título de la ventana y de las pantallas.
pub const TITULO: &str = "CeltDV";
/// Subtítulo de la pantalla principal.
pub const SUBTITULO: &str = "Descargador de vídeos portable";
/// Aviso de la pantalla de preparación.
pub const PREPARANDO: &str = "Preparando la aplicación: descargando y verificando los componentes…";
/// Primera línea del registro de preparación.
pub const COMPROBANDO_DEPENDENCIAS: &str = "Comprobando los componentes…";
/// Última línea del registro de preparación.
pub const TODO_LISTO: &str = "Todo listo.";
/// Título de la pantalla de error.
pub const TITULO_ERROR: &str = "CeltDV: error de preparación";
/// Consejo de la pantalla de error.
pub const CONSEJO_ERROR: &str =
    "Revisa la conexión a internet y el archivo celtdv.toml, y vuelve a abrir la aplicación.";
/// Etiqueta del campo de URL.
pub const ETIQUETA_URL: &str = "URL del vídeo o de la lista de reproducción:";
/// Texto de ejemplo del campo de URL.
pub const EJEMPLO_URL: &str = "https://www.youtube.com/watch?v=…";
/// Botón que consulta las resoluciones o los vídeos de la URL.
pub const BOTON_CONSULTAR: &str = "Consultar formatos";
/// Mientras se consulta.
pub const CONSULTANDO: &str = "Consultando…";
/// Etiqueta de la carpeta de destino.
pub const ETIQUETA_CARPETA: &str = "Carpeta de destino:";
/// Botón para elegir carpeta.
pub const BOTON_EXPLORAR: &str = "Explorar…";
/// Etiqueta del formato.
pub const ETIQUETA_FORMATO: &str = "Formato:";
/// Opción de vídeo.
pub const OPCION_VIDEO: &str = "Vídeo (mkv)";
/// Opción de audio.
pub const OPCION_AUDIO: &str = "Solo audio (mp3)";
/// Etiqueta de la resolución de un vídeo.
pub const ETIQUETA_RESOLUCION: &str = "resolución";
/// Etiqueta de la resolución máxima de una lista.
pub const ETIQUETA_RESOLUCION_MAXIMA: &str = "resolución máxima de cada vídeo";
/// Opción sin límite de resolución.
pub const CALIDAD_MEJOR: &str = "Mejor disponible";
/// Aviso cuando aún no se han consultado las resoluciones.
pub const SIN_CONSULTAR: &str =
    "Pulsa «Consultar formatos» para ver las resoluciones reales de este vídeo.";
/// Botones de la lista de reproducción.
pub const MARCAR_TODOS: &str = "Marcar todos";
/// Desmarca todos los vídeos de la lista.
pub const DESMARCAR_TODOS: &str = "Desmarcar todos";
/// Botón de descarga en reposo.
pub const BOTON_DESCARGAR: &str = "Descargar";
/// Botón de descarga mientras descarga.
pub const BOTON_DESCARGANDO: &str = "Descargando…";
/// Botón que detiene la descarga.
pub const BOTON_DETENER: &str = "Detener";
/// Estado: completado.
pub const ESTADO_COMPLETADO: &str = "Completado";
/// Estado: cancelada por el usuario.
pub const ESTADO_CANCELADA: &str = "Cancelada";
/// Estado: en curso.
pub const ESTADO_EN_CURSO: &str = "En curso…";
/// Estado mientras se detiene una descarga.
pub const ESTADO_DETENIENDO: &str = "Deteniendo…";
/// Etiqueta del registro de progreso.
pub const ETIQUETA_PROGRESO: &str = "Progreso:";
/// Primera línea del registro de una descarga.
pub const INICIANDO_DESCARGA: &str = "Iniciando la descarga…";
/// Última línea de una descarga correcta.
pub const DESCARGA_COMPLETADA: &str = "Descarga completada correctamente.";
/// Línea de una descarga detenida.
pub const DESCARGA_CANCELADA: &str =
    "Descarga cancelada. Se han borrado los archivos a medias de esta descarga.";
/// Título del apartado de componentes.
pub const TITULO_COMPONENTES: &str = "Componentes";
/// Botón de comprobación manual.
pub const BOTON_BUSCAR_ACTUALIZACIONES: &str = "Buscar actualizaciones";
/// Mientras se comprueba.
pub const COMPROBANDO: &str = "Comprobando actualizaciones…";
/// Versión desconocida.
pub const SIN_INSTALAR: &str = "sin instalar";
/// Etiqueta del resultado de la última comprobación.
pub const ETIQUETA_ULTIMA_COMPROBACION: &str = "Resultado de la última comprobación:";
/// Aún no se ha comprobado en esta sesión.
pub const SIN_COMPROBAR_EN_SESION: &str = "Aún no se ha comprobado en esta sesión.";
/// Título del historial.
pub const TITULO_HISTORIAL: &str = "Historial";
/// Historial vacío.
pub const HISTORIAL_VACIO: &str = "Todavía no hay descargas.";
/// Botón para abrir la carpeta de una descarga.
pub const BOTON_ABRIR_CARPETA: &str = "Abrir carpeta";
/// Botón para vaciar el historial.
pub const BOTON_BORRAR_HISTORIAL: &str = "Borrar historial";
/// Texto del enlace del aviso de versión nueva.
pub const VER_VERSION_NUEVA: &str = "Ver la versión nueva";
/// Descripción del formato audio en el historial.
pub const FORMATO_AUDIO: &str = "Audio mp3";
/// Prefijo de las líneas de error de yt-dlp.
const PREFIJO_AVISO: &str = "[!] ";

/// Nombre visible de un componente.
pub fn nombre_componente(componente: Componente) -> &'static str {
    match componente {
        Componente::YtDlp => "yt-dlp",
        Componente::Ffmpeg => "ffmpeg",
        Componente::Deno => "deno",
    }
}

/// Texto de un hito de la preparación.
pub fn describir_evento(evento: &EventoPreparacion) -> String {
    match evento {
        EventoPreparacion::Comprobando(c) => {
            format!("{}: buscando la última versión…", nombre_componente(*c))
        }
        EventoPreparacion::Descargando {
            componente,
            version,
        } => format!(
            "{}: descargando la versión {version}…",
            nombre_componente(*componente)
        ),
        EventoPreparacion::Progreso { componente, avance } => match avance {
            Avance::Porcentaje(p) => {
                format!("  {} … {p} %", nombre_componente(*componente))
            }
            Avance::Bytes(b) => {
                format!("  {} … {b} bytes", nombre_componente(*componente))
            }
        },
        EventoPreparacion::HuellaVerificada(c) => {
            format!("{}: huella sha256 verificada.", nombre_componente(*c))
        }
        EventoPreparacion::Extrayendo(c) => format!("{}: extrayendo…", nombre_componente(*c)),
        EventoPreparacion::Instalado(c) => format!("{}: instalado.", nombre_componente(*c)),
    }
}

/// Texto de una altura de vídeo: «720p».
pub fn altura(alto: u32) -> String {
    format!("{alto}p")
}

/// Texto de una resolución: «1080p 60 fps» o «1440p».
pub fn describir_resolucion(r: &Resolucion) -> String {
    match r.fps {
        Some(fps) => format!("{} {fps} fps", altura(r.alto)),
        None => altura(r.alto),
    }
}

/// Texto de un formato para el historial.
pub fn describir_formato(formato: &Formato) -> String {
    match formato {
        Formato::Audio => FORMATO_AUDIO.to_string(),
        Formato::Video(Calidad::Mejor) => format!("Vídeo, {}", CALIDAD_MEJOR.to_lowercase()),
        Formato::Video(Calidad::Exacta(r)) => format!("Vídeo, {}", describir_resolucion(r)),
        Formato::Video(Calidad::Maxima(alto)) => format!("Vídeo, hasta {}", altura(*alto)),
    }
}

/// Estado de una descarga de varios vídeos: «En curso… 2 / 5».
pub fn progreso_descarga(actual: usize, total: usize) -> String {
    format!("{ESTADO_EN_CURSO} {actual} / {total}")
}

/// Línea de una entrada del historial: fecha, título, formato y resultado,
/// separados por «·».
pub fn linea_historial(entrada: &EntradaHistorial) -> String {
    format!(
        "{} · {} · {} · {}",
        fecha(entrada.fecha),
        entrada.titulo,
        entrada.formato,
        describir_resultado(&entrada.resultado)
    )
}

/// Detalle del error de un historial con una versión de formato que este
/// programa no conoce.
pub fn version_de_historial_desconocida(version: u32) -> String {
    format!("versión de formato {version} desconocida")
}

/// Respuesta de la inspección a un formato que no es ninguno de los dos
/// admitidos (`video` o `audio`).
pub fn formato_de_inspeccion_no_valido(video: &str, audio: &str, otro: Option<&str>) -> String {
    format!("formato debe ser «{video}» o «{audio}», no {otro:?}")
}

/// Fallo de entrada o salida que corta la inspección.
pub fn fallo_de_la_inspeccion(error: &std::io::Error) -> String {
    format!("fallo de entrada o salida en la inspección: {error}")
}

/// Progreso de una lista: «Vídeo 2 de 5: título».
pub fn progreso_lista(actual: usize, total: usize, titulo: &str) -> String {
    format!("Vídeo {actual} de {total}: {titulo}")
}

/// Estado final de una lista con fallos.
pub fn lista_con_fallos(fallidos: usize, total: usize) -> String {
    format!("Terminada con errores: {fallidos} de {total} vídeos no se descargaron (ver progreso)")
}

/// Título de la lista consultada.
pub fn titulo_lista(titulo: &str, videos: usize) -> String {
    format!("Lista «{titulo}»: {videos} vídeos")
}

/// Línea de versión de un componente.
pub fn describir_version(v: &VersionInstalada) -> String {
    let version = v.version.as_deref().unwrap_or(SIN_INSTALAR);
    match v.ultima_comprobacion {
        Some(s) => format!(
            "{}: {version} (comprobado el {})",
            nombre_componente(v.componente),
            fecha(s)
        ),
        None => format!("{}: {version}", nombre_componente(v.componente)),
    }
}

/// Resultado de la comprobación de un componente.
pub fn describir_comprobacion(componente: Componente, r: &ResultadoComprobacion) -> String {
    let nombre = nombre_componente(componente);
    match r {
        ResultadoComprobacion::NoTocaba => {
            format!("{nombre}: no tocaba comprobar todavía.")
        }
        ResultadoComprobacion::AlDia => format!("{nombre}: está al día."),
        ResultadoComprobacion::Actualizado {
            anterior: Some(a),
            nueva,
        } => format!("{nombre}: actualizado de {a} a {nueva}."),
        ResultadoComprobacion::Actualizado {
            anterior: None,
            nueva,
        } => format!("{nombre}: instalada la versión {nueva}."),
        ResultadoComprobacion::Pospuesta => {
            format!("{nombre}: hay versión nueva; se instalará al terminar la descarga en curso.")
        }
        ResultadoComprobacion::Fallida(e) => {
            format!("{nombre}: no se pudo comprobar ({e}); se sigue con la versión instalada.")
        }
    }
}

/// Texto del resultado de una descarga en el historial.
pub fn describir_resultado(r: &ResultadoDescarga) -> String {
    match r {
        ResultadoDescarga::Completada => ESTADO_COMPLETADO.to_string(),
        ResultadoDescarga::Cancelada => ESTADO_CANCELADA.to_string(),
        ResultadoDescarga::Fallida(e) => format!("Error: {e}"),
    }
}

/// Aviso de versión nueva de CeltDV.
pub fn version_nueva(version: &str) -> String {
    format!("Hay una versión nueva de CeltDV: {version}.")
}

/// Segundos por día.
const SEGUNDOS_POR_DIA: u64 = 86_400;
/// Segundos por hora y por minuto.
const SEGUNDOS_POR_HORA: u64 = 3_600;
const SEGUNDOS_POR_MINUTO: u64 = 60;

/// Fecha y hora UTC de unos segundos Unix: «2026-12-06 10:30 UTC».
///
/// Lógica pura. Conversión de días a fecha civil del algoritmo
/// `civil_from_days` de Howard Hinnant
/// (https://howardhinnant.github.io/date_algorithms.html#civil_from_days).
pub fn fecha(segundos_unix: u64) -> String {
    let dias = segundos_unix / SEGUNDOS_POR_DIA;
    let resto = segundos_unix % SEGUNDOS_POR_DIA;
    let (anio, mes, dia) = civil_desde_dias(dias);
    format!(
        "{anio:04}-{mes:02}-{dia:02} {:02}:{:02} UTC",
        resto / SEGUNDOS_POR_HORA,
        (resto % SEGUNDOS_POR_HORA) / SEGUNDOS_POR_MINUTO
    )
}

fn civil_desde_dias(dias: u64) -> (u64, u64, u64) {
    // Constantes del algoritmo: 719468 días del 0000-03-01 al 1970-01-01;
    // eras de 146097 días (400 años).
    let z = dias + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let anio = yoe + era * 400 + u64::from(mes <= 2);
    (anio, mes, dia)
}

/// Texto de una línea de salida de yt-dlp.
pub fn describir_linea(linea: &LineaSalida) -> String {
    match linea {
        LineaSalida::Normal(texto) => texto.clone(),
        LineaSalida::Aviso(texto) => format!("{PREFIJO_AVISO}{texto}"),
    }
}

/// Texto del estado de error de una descarga.
pub fn estado_error(error: &Error) -> String {
    format!("Error: {error}")
}

/// Explicación de por qué no vale una carpeta de destino.
fn describir_motivo_carpeta(motivo: &MotivoCarpeta) -> String {
    match motivo {
        MotivoCarpeta::Vacia => "no se ha escrito ninguna carpeta".to_string(),
        MotivoCarpeta::Relativa => {
            "tiene que ser una ruta completa (absoluta), por ejemplo la que da «Explorar…»"
                .to_string()
        }
        MotivoCarpeta::NoExiste => "no existe".to_string(),
        MotivoCarpeta::NoEsCarpeta => "no es una carpeta".to_string(),
        MotivoCarpeta::SinEscritura(detalle) => format!("no se puede escribir en ella ({detalle})"),
    }
}

/// Explicación de un motivo de invalidez.
fn describir_motivo(motivo: &MotivoInvalidez) -> &'static str {
    match motivo {
        MotivoInvalidez::HuellaMalFormada => "una huella sha256 debe tener 64 cifras hexadecimales",
        MotivoInvalidez::UrlNoSegura => {
            "la dirección debe empezar por https:// y no tener espacios"
        }
        MotivoInvalidez::UrlVideoMalFormada => {
            "la URL debe empezar por http:// o https:// y no tener espacios"
        }
        MotivoInvalidez::NombreCarpetaNoSimple => {
            "debe ser un solo nombre de carpeta, sin separadores ni «..»"
        }
        MotivoInvalidez::PatronNoValido => {
            "debe ser un nombre de archivo sin separadores ni «..» y con un «*» como mucho"
        }
        MotivoInvalidez::NombreRemotoNoValido => {
            "la API de publicaciones devolvió un nombre con separadores o «..»"
        }
    }
}

/// Texto de un error para el usuario.
pub fn describir_error(error: &Error) -> String {
    match error {
        Error::RutaEjecutable { origen } => {
            format!("No se pudo averiguar dónde está el ejecutable: {origen}")
        }
        Error::SinCarpetaPadre { ruta } => {
            format!("La ruta del ejecutable no tiene carpeta: {}", ruta.display())
        }
        Error::PlataformaNoSoportada {
            sistema,
            arquitectura,
        } => format!(
            "Plataforma no soportada: {sistema} {arquitectura}. CeltDV funciona en Windows y Linux x86_64."
        ),
        Error::LeerConfiguracion { ruta, origen } => format!(
            "No se pudo leer la configuración {}: {origen}",
            ruta.display()
        ),
        Error::EscribirConfiguracion { ruta, origen } => format!(
            "No se pudo crear la configuración {}: {origen}",
            ruta.display()
        ),
        Error::ConfiguracionMalFormada { ruta, detalle } => format!(
            "La configuración {} no es válida: {detalle}",
            ruta.display()
        ),
        Error::ValorNoValido {
            campo,
            valor,
            motivo,
        } => format!(
            "Valor no válido en «{campo}» ({valor:?}): {}.",
            describir_motivo(motivo)
        ),
        Error::CrearCarpeta { ruta, origen } => {
            format!("No se pudo crear la carpeta {}: {origen}", ruta.display())
        }
        Error::Red { url, detalle } => format!("Error de red al descargar {url}: {detalle}"),
        Error::EscribirDescarga { url, origen } => {
            format!("No se pudo guardar en disco la descarga de {url}: {origen}")
        }
        Error::RespuestaHttp { url, estado } => {
            format!("El servidor respondió {estado} al pedir {url}")
        }
        Error::PaqueteDemasiadoGrande { url, limite_bytes } => format!(
            "El paquete {url} supera el tamaño máximo configurado ({limite_bytes} bytes)"
        ),
        Error::Disco { ruta, origen } => {
            format!("Error de disco en {}: {origen}", ruta.display())
        }
        Error::HuellaNoCoincide {
            archivo,
            esperada,
            obtenida,
        } => format!(
            "La huella sha256 de {} no coincide (esperada {esperada}, obtenida {obtenida}). El archivo se ha borrado por seguridad.",
            archivo.display()
        ),
        Error::HuellaAusenteEnLista { lista, archivo } => format!(
            "La lista oficial de huellas {lista} no contiene la huella de {archivo}; no se instala"
        ),
        Error::RespuestaApiNoValida { url, detalle } => {
            format!("No se entiende la respuesta de {url}: {detalle}")
        }
        Error::SinPublicacionCompatible { url, patron } => format!(
            "Ninguna publicación reciente de {url} tiene un archivo «{patron}»"
        ),
        Error::ArchivoComprimido { ruta, detalle } => format!(
            "No se pudo leer el archivo comprimido {}: {detalle}",
            ruta.display()
        ),
        Error::BinarioAusente { paquete, binario } => format!(
            "El paquete {} no contiene {binario}",
            paquete.display()
        ),
        Error::LanzarProceso { programa, origen } => format!(
            "No se pudo ejecutar {}: {origen}",
            programa.display()
        ),
        Error::HistorialDanado { ruta, detalle } => format!(
            "El historial {} estaba dañado ({detalle}); se ha apartado y se empieza uno nuevo",
            ruta.display()
        ),
        Error::Cancelada => "Descarga cancelada".to_string(),
        Error::DescargaEnCurso => "Ya hay una descarga en curso".to_string(),
        Error::NadaQueDescargar => "No hay ningún vídeo marcado para descargar".to_string(),
        Error::CarpetaDestinoNoValida { ruta, motivo } => {
            format!("La carpeta de destino «{ruta}» no vale: {}", describir_motivo_carpeta(motivo))
        }
        Error::ProcesoFallido { programa, codigo } => match codigo {
            Some(c) => format!("{} terminó con el código {c}", programa.display()),
            None => format!("{} terminó por una señal", programa.display()),
        },
    }
}

#[cfg(test)]
mod pruebas;
