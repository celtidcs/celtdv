//! Todos los textos que ve el usuario, en un solo sitio y en español.

use std::io;
use std::path::Path;

use crate::argumentos::{Calidad, Formato, Resolucion};
use crate::calendario::{fecha_civil, FechaUtc};
use crate::causa_de_ytdlp::{self, CausaConocida};
use crate::config::{
    AvisoDeConfiguracion, TipoDeAviso, NOMBRE_ARCHIVO_CONFIGURACION, SERVIDOR_OFICIAL,
};
use crate::errores::{Error, MotivoCarpeta, MotivoInvalidez};
use crate::estado_descarga::MotivoDelFallo;
use crate::historial::{EntradaHistorial, FormatoAnotado, ResultadoDescarga};
use crate::identidad::NOMBRE_VISIBLE;
use crate::instalador::firma::lector::FalloDeFirma;
use crate::instalador::ResultadoComprobacion;
use crate::instalador::{Avance, EventoPreparacion};
use crate::plataforma::Componente;
use crate::proceso::LineaSalida;
use crate::servicio::VersionInstalada;

/// Título de la ventana y de las pantallas.
pub const TITULO: &str = NOMBRE_VISIBLE;
/// Subtítulo de la pantalla principal.
pub const SUBTITULO: &str = "Descargador de vídeos portable";
/// Aviso de la pantalla de preparación.
pub const PREPARANDO: &str = "Preparando la aplicación: descargando y verificando los componentes…";
/// Primera línea del registro de preparación.
pub const COMPROBANDO_DEPENDENCIAS: &str = "Comprobando los componentes…";
/// Última línea del registro de preparación.
pub const TODO_LISTO: &str = "Todo listo.";
/// Título de la pantalla de error.
#[must_use]
pub fn titulo_error() -> String {
    format!("{NOMBRE_VISIBLE}: error de preparación")
}

/// Consejo de la pantalla de error.
#[must_use]
pub fn consejo_error() -> String {
    format!(
        "Revisa la conexión a internet y el archivo {NOMBRE_ARCHIVO_CONFIGURACION}, y vuelve a abrir la aplicación."
    )
}
/// Detalle del aviso de configuración cuando una sección aparece como
/// valor o un valor como sección.
pub const SECCION_Y_VALOR_CAMBIADOS: &str = "una sección y un valor no se pueden intercambiar";

/// Texto de un aviso de la lectura de `celtdv.toml`.
pub fn describir_aviso_de_configuracion(aviso: &AvisoDeConfiguracion) -> String {
    con_punto_final(aviso_de_configuracion_sin_punto(aviso))
}

/// Signos con que puede terminar ya una frase.
const FINALES_DE_FRASE: [char; 4] = ['.', '?', '!', '…'];

/// El texto con punto final si es una frase que aún no lo tiene. Así todos
/// los mensajes de error y de aviso terminan igual, sin repetir el punto en
/// cada uno ni ponerlo dos veces cuando el detalle del sistema ya lo trae.
#[must_use]
pub fn con_punto_final(texto: String) -> String {
    match texto.chars().last() {
        Some(ultimo) if !FINALES_DE_FRASE.contains(&ultimo) => format!("{texto}."),
        _ => texto,
    }
}

fn aviso_de_configuracion_sin_punto(aviso: &AvisoDeConfiguracion) -> String {
    let clave = &aviso.clave;
    match &aviso.tipo {
        TipoDeAviso::NoEsToml { detalle } => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION} no se puede leer ({detalle}): se usa la configuración por defecto y el archivo no se toca"
        ),
        TipoDeAviso::NoEsUtf8 => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION} no está guardado en UTF-8: se ha leído cambiando por «�» los caracteres que no se entienden, los valores que los tenían toman su valor por defecto y el archivo no se toca. Guárdalo en UTF-8 para que desaparezca este aviso"
        ),
        TipoDeAviso::ValorIlegible => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: el valor de «{clave}» tiene caracteres que no están en UTF-8; se usa su valor por defecto"
        ),
        TipoDeAviso::ClaveDesconocida => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: se ignora «{clave}», que el programa no conoce"
        ),
        TipoDeAviso::ClaveQueFalta => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: falta «{clave}»; se usa su valor por defecto"
        ),
        TipoDeAviso::SeccionYValorCambiados => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: el valor de «{clave}» no es válido ({SECCION_Y_VALOR_CAMBIADOS}); se usa el valor por defecto"
        ),
        TipoDeAviso::ValorNoValido { detalle } => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: el valor de «{clave}» no es válido ({detalle}); se usa el valor por defecto"
        ),
        TipoDeAviso::OrigenNoOficial { servidor } => format!(
            "{NOMBRE_ARCHIVO_CONFIGURACION}: «{clave}» descarga de {servidor}, que no es el origen oficial ({SERVIDOR_OFICIAL}); se usa, pero comprueba que es lo que quieres"
        ),
    }
}

/// El repositorio donde se publican las versiones de CeltDV no responde: la
/// última publicación y la lista dan 404 (GitHub responde así a un
/// repositorio que no existe o no es público).
pub fn repositorio_de_versiones_no_disponible(url: &str) -> String {
    format!(
        "el repositorio de versiones no existe o no es público ({url}): no se puede saber si hay una versión nueva de {NOMBRE_VISIBLE}"
    )
}

/// Título del diálogo del sistema cuando la ventana no se puede abrir.
#[must_use]
pub fn titulo_fallo_de_ventana() -> String {
    format!("{NOMBRE_VISIBLE} no puede abrir su ventana")
}

/// Texto de ese diálogo, con el detalle técnico al final.
pub fn fallo_de_la_ventana(detalle: &str) -> String {
    format!(
        "{NOMBRE_VISIBLE} no ha podido abrir su ventana. La causa más habitual es que el equipo no ofrece OpenGL 2.0 o posterior, que {NOMBRE_VISIBLE} necesita para dibujarla: actualiza el controlador de la tarjeta gráfica o, en una máquina virtual, activa la aceleración 3D. Detalle: {detalle}"
    )
}

/// Etiqueta del campo de URL.
pub const ETIQUETA_URL: &str =
    "Dirección (URL) del vídeo o de la lista de reproducción (YouTube y muchos otros sitios):";
/// Texto de ejemplo del campo de URL.
pub const EJEMPLO_URL: &str = "https://www.youtube.com/watch?v=…";
/// Botón que consulta las resoluciones o los vídeos de la URL.
pub const BOTON_CONSULTAR: &str = "Consultar formatos";

/// Botón que detiene la consulta en curso; ocupa el sitio de Consultar.
pub const BOTON_CANCELAR_CONSULTA: &str = "Cancelar consulta";

/// La consulta la detuvo el usuario.
pub const CONSULTA_CANCELADA: &str = "Consulta cancelada.";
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
/// Aviso cuando el sitio no dice las resoluciones del vídeo.
pub const SIN_RESOLUCIONES: &str =
    "Este sitio no dice qué resoluciones tiene este vídeo: se descargará la mejor calidad disponible.";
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
pub const ESTADO_COMPLETADO: &str = "Completada";
/// Estado: el archivo ya estaba en la carpeta y no se descargó otra vez.
pub const ESTADO_YA_DESCARGADO: &str = "Ya estaba descargado";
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
/// Última línea de una descarga cuyo archivo ya estaba hecho.
pub const DESCARGA_YA_EXISTIA: &str =
    "Ya estaba descargado: el archivo ya existía en la carpeta de destino y no se ha vuelto a descargar.";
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

/// Texto de un hito de la preparación.
pub fn describir_evento(evento: &EventoPreparacion) -> String {
    match evento {
        EventoPreparacion::Comprobando(c) => {
            format!("{}: buscando la última versión…", c.identificador())
        }
        EventoPreparacion::Descargando {
            componente,
            version,
        } => format!(
            "{}: descargando la versión {version}…",
            componente.identificador()
        ),
        EventoPreparacion::Progreso { componente, avance } => match avance {
            Avance::Porcentaje(p) => {
                format!("  {} … {p} %", componente.identificador())
            }
            Avance::Bytes(b) => {
                format!("  {} … {b} bytes", componente.identificador())
            }
        },
        EventoPreparacion::HuellaVerificada(c) => {
            format!("{}: huella sha256 verificada.", c.identificador())
        }
        EventoPreparacion::Extrayendo(c) => format!("{}: extrayendo…", c.identificador()),
        EventoPreparacion::Instalado(c) => format!("{}: instalado.", c.identificador()),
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
        describir_formato_anotado(&entrada.formato),
        describir_resultado(&entrada.resultado)
    )
}

/// Texto del formato de una entrada del historial.
#[must_use]
pub fn describir_formato_anotado(formato: &FormatoAnotado) -> String {
    match formato {
        FormatoAnotado::Pedido(formato) => describir_formato(formato),
        FormatoAnotado::DescritoEnVersion1(texto) => texto.clone(),
    }
}

/// Texto del motivo del fallo de una descarga.
#[must_use]
pub fn describir_fallo(motivo: &MotivoDelFallo) -> String {
    match motivo {
        MotivoDelFallo::Error(error) => estado_error(error),
        MotivoDelFallo::Lista {
            fallidos, total, ..
        } => lista_con_fallos(*fallidos, *total),
    }
}

/// Detalle del error de un historial con una versión de formato que este
/// programa no conoce.
pub fn version_de_historial_desconocida(version: u32) -> String {
    format!("versión de formato {version} desconocida")
}

/// Respuesta de la inspección a un formato que no es ninguno de los dos
/// admitidos (`video` o `audio`).
pub fn formato_de_inspeccion_no_valido(video: &str, audio: &str, otro: Option<&str>) -> String {
    format!(
        "formato debe ser «{video}» o «{audio}», no {}",
        otro.map_or_else(|| "ninguno".to_string(), |o| format!("«{o}»"))
    )
}

/// La inspección se pidió sin la carpeta autorizada.
#[must_use]
pub fn falta_la_carpeta_de_inspeccion(argumento: &str) -> String {
    format!("falta {argumento} <ruta>")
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
            v.componente.identificador(),
            fecha(s)
        ),
        None => format!("{}: {version}", v.componente.identificador()),
    }
}

/// Resultado de la comprobación de un componente.
pub fn describir_comprobacion(componente: Componente, r: &ResultadoComprobacion) -> String {
    let nombre = componente.identificador();
    match r {
        ResultadoComprobacion::NoTocaba => {
            format!(
                "{nombre}: no hace falta comprobarlo todavía; la última comprobación es reciente."
            )
        }
        ResultadoComprobacion::AlDia => format!("{nombre}: está al día."),
        // Una compilación nueva de la misma versión (ffmpeg publica cada día
        // con la misma versión) no dice «de n8.1.4 a n8.1.4».
        ResultadoComprobacion::Actualizado {
            anterior: Some(a),
            nueva,
        } if a == nueva => format!("{nombre}: instalada una compilación nueva de {nueva}."),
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
        ResultadoDescarga::YaDescargada => ESTADO_YA_DESCARGADO.to_string(),
        ResultadoDescarga::Cancelada => ESTADO_CANCELADA.to_string(),
        ResultadoDescarga::Fallida { mensaje } => format!("Error: {mensaje}"),
    }
}

/// Aviso de versión nueva de CeltDV.
pub fn version_nueva(version: &str) -> String {
    format!("Hay una versión nueva de {NOMBRE_VISIBLE}: {version}.")
}

/// Fecha y hora UTC de unos segundos Unix: «2026-12-06 10:30 UTC».
pub fn fecha(segundos_unix: u64) -> String {
    let FechaUtc {
        anio,
        mes,
        dia,
        hora,
        minuto,
    } = fecha_civil(segundos_unix);
    format!("{anio:04}-{mes:02}-{dia:02} {hora:02}:{minuto:02} UTC")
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

/// Explicación en español de una causa conocida de error de yt-dlp. La
/// línea original va debajo, tras [`DETALLE_TECNICO`], y en el registro.
#[must_use]
pub fn explicar_causa(causa: CausaConocida) -> String {
    let texto = match causa {
        CausaConocida::ProtegidoConDrm => {
            "Este vídeo está protegido contra copia (DRM) y no se puede descargar."
        }
        CausaConocida::ExigeSesion => {
            return format!("Este vídeo exige iniciar sesión o una contraseña en el sitio. {NOMBRE_VISIBLE} no inicia sesión ni usa las cookies del navegador, así que solo descarga lo que se puede ver sin cuenta.");
        }
        CausaConocida::BloqueadoEnElPais => "El sitio no deja ver este vídeo desde tu país.",
        CausaConocida::SitioNoAdmitido => {
            "Esta dirección no es de ningún sitio que yt-dlp sepa descargar. La lista de sitios admitidos está en https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md."
        }
        CausaConocida::Rechazada => {
            "El sitio ha rechazado la descarga. Algunos sitios bloquean las descargas automáticas desde ciertas conexiones; vuelve a intentarlo más tarde o desde otra red."
        }
        CausaConocida::NoDisponible => {
            "El vídeo no existe o el sitio ya no lo ofrece. Comprueba la dirección."
        }
        CausaConocida::SinConexion => {
            "No se pudo conectar con el sitio. Comprueba la conexión a internet y vuelve a intentarlo."
        }
        CausaConocida::Privado => {
            "Este vídeo es privado: solo pueden verlo su autor y las personas a las que él dé acceso."
        }
        CausaConocida::RestringidoPorEdad => {
            return format!("El sitio solo muestra este vídeo a quien demuestra su edad con una cuenta. {NOMBRE_VISIBLE} no inicia sesión, así que no puede descargarlo.");
        }
        CausaConocida::DirectoNoDisponible => {
            "Es una emisión en directo que todavía no ha empezado o que ya terminó sin dejar una grabación. Vuelve a intentarlo cuando se pueda ver."
        }
        CausaConocida::TiempoAgotado => {
            "El sitio tardó demasiado en responder y se agotó el tiempo de espera. Vuelve a intentarlo más tarde."
        }
    };
    texto.to_string()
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

/// Explicación de por qué no se acepta una firma.
fn describir_fallo_de_firma(fallo: FalloDeFirma) -> String {
    match fallo {
        FalloDeFirma::Truncada => "faltan datos".into(),
        FalloDeFirma::DemasiadoGrande => "una longitud supera el máximo admitido".into(),
        FalloDeFirma::MalFormada => "tiene una forma no admitida".into(),
        FalloDeFirma::DatosDeMas => "sobran datos".into(),
        FalloDeFirma::PaqueteInesperado(etiqueta) => {
            format!("contiene un paquete de tipo {etiqueta} en lugar de una firma")
        }
        FalloDeFirma::VersionNoAdmitida(version) => {
            format!("es de la versión {version} y solo se admite la 4")
        }
        FalloDeFirma::TipoNoAdmitido(tipo) => {
            format!("es de tipo {tipo} y solo se admite la firma de un documento binario")
        }
        FalloDeFirma::AlgoritmoNoAdmitido(algoritmo) => {
            format!("usa el algoritmo {algoritmo} y solo se admite RSA")
        }
        FalloDeFirma::HashNoAdmitido(hash) => {
            format!("usa la función de resumen {hash} y solo se admiten SHA2-256 y SHA2-512")
        }
        FalloDeFirma::SubpaqueteCriticoDesconocido(tipo) => {
            format!("contiene un dato obligatorio que el programa no conoce (tipo {tipo})")
        }
        FalloDeFirma::SinHuellaDelEmisor => "no indica bien la huella de quien firma".into(),
        FalloDeFirma::EmisorDistinto => "está hecha con otra clave".into(),
        FalloDeFirma::PrefijoDistinto | FalloDeFirma::NoCoincide => {
            "no corresponde a la lista descargada".into()
        }
        FalloDeFirma::ClaveNoValida => "la clave incluida en el programa no se puede leer".into(),
    }
}

/// Explicación de un motivo de invalidez.
fn describir_motivo(motivo: &MotivoInvalidez) -> &'static str {
    match motivo {
        MotivoInvalidez::HuellaMalFormada => "una huella sha256 debe tener 64 cifras hexadecimales",
        MotivoInvalidez::UrlNoSegura => {
            "la dirección de la configuración debe empezar por https:// y no tener espacios"
        }
        MotivoInvalidez::UrlVideoMalFormada => {
            "la dirección del vídeo debe empezar por http:// o https:// y no tener espacios"
        }
        MotivoInvalidez::NombreCarpetaNoSimple => {
            "debe ser un solo nombre de carpeta, sin separadores ni «..»"
        }
        MotivoInvalidez::PatronNoValido => {
            "debe ser un nombre de archivo sin separadores ni «..» y con un «*» como mucho"
        }
        MotivoInvalidez::NombreRemotoNoValido => {
            "GitHub devolvió una etiqueta o un nombre de archivo con separadores o «..»"
        }
        MotivoInvalidez::PaginaUltimaNoValida => {
            "debe ser la página de la última publicación, terminada en /releases/latest"
        }
        MotivoInvalidez::ComponentesIncompletos => {
            "debe tener una subsección por componente, las mismas de la configuración por defecto, ni más ni menos"
        }
    }
}

/// Aviso en el progreso cuando ya hay un archivo con el mismo nombre que
/// salió de otra fuente.
pub const MISMO_NOMBRE_DE_OTRA_FUENTE: &str = "Ya hay un archivo con este nombre que no salió de esta dirección: se descarga con el identificador del vídeo en el nombre.";

/// Comienzo de la línea con el texto original de un error de yt-dlp, que
/// va debajo de la explicación en español.
pub const DETALLE_TECNICO: &str = "Detalle técnico: ";

/// El programa que se quiso lanzar no existe.
pub const NO_SE_ENCUENTRA_EL_PROGRAMA: &str = "no se encuentra el programa";
/// No hay permiso para lanzar el programa.
pub const SIN_PERMISO_PARA_EJECUTAR: &str = "no hay permiso para ejecutarlo";

/// La ruta como la escribiría el usuario: sin el prefijo extendido de
/// Windows ([`crate::rutas::sin_prefijo_extendido`]).
pub fn ruta_legible(ruta: &Path) -> String {
    crate::rutas::sin_prefijo_extendido(ruta)
        .display()
        .to_string()
}

/// Nombre del programa, sin su carpeta.
fn nombre_de_programa(programa: &Path) -> String {
    programa.file_name().map_or_else(
        || ruta_legible(programa),
        |nombre| nombre.to_string_lossy().into_owned(),
    )
}

/// Por qué no se pudo lanzar un programa, en español en los casos
/// habituales.
fn describir_fallo_al_lanzar(origen: &io::Error) -> String {
    match origen.kind() {
        io::ErrorKind::NotFound => NO_SE_ENCUENTRA_EL_PROGRAMA.to_string(),
        io::ErrorKind::PermissionDenied => SIN_PERMISO_PARA_EJECUTAR.to_string(),
        _ => origen.to_string(),
    }
}

/// Texto de un error para el usuario.
pub fn describir_error(error: &Error) -> String {
    con_punto_final(error_sin_punto(error))
}

fn error_sin_punto(error: &Error) -> String {
    match error {
        Error::RutaEjecutable { origen } => {
            format!("No se pudo averiguar dónde está el ejecutable: {origen}")
        }
        Error::SinCarpetaPadre { ruta } => {
            format!("La ruta del ejecutable no tiene carpeta: {}", ruta_legible(ruta))
        }
        Error::PlataformaNoSoportada {
            sistema,
            arquitectura,
        } => format!(
            "Este sistema no es compatible: {sistema} {arquitectura}. {NOMBRE_VISIBLE} funciona en Windows y en Linux de 64 bits (x86_64)."
        ),
        Error::LeerConfiguracion { ruta, origen } => format!(
            "No se pudo leer la configuración {}: {origen}",
            ruta_legible(ruta)
        ),
        Error::EscribirConfiguracion { ruta, origen } => format!(
            "No se pudo crear la configuración {}: {origen}",
            ruta_legible(ruta)
        ),
        Error::ConfiguracionMalFormada { ruta, detalle } => format!(
            "La configuración {} no es válida: {detalle}",
            ruta_legible(ruta)
        ),
        Error::ValorNoValido {
            campo,
            valor,
            motivo,
        } => format!(
            "Valor no válido en «{campo}» («{valor}»): {}.",
            describir_motivo(motivo)
        ),
        Error::CrearCarpeta { ruta, origen } => {
            format!("No se pudo crear la carpeta {}: {origen}", ruta_legible(ruta))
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
            format!("Error de disco en {}: {origen}", ruta_legible(ruta))
        }
        Error::HuellaNoCoincide {
            archivo,
            esperada,
            obtenida,
        } => format!(
            "La huella sha256 de {} no coincide (esperada {esperada}, obtenida {obtenida}). El archivo se ha borrado por seguridad.",
            ruta_legible(archivo)
        ),
        Error::HuellaAusenteEnLista { lista, archivo } => format!(
            "La lista oficial de huellas {lista} no contiene la huella de {archivo}; no se instala"
        ),
        Error::RespuestaApiNoValida { url, detalle } => {
            format!("No se entiende la respuesta de {url}: {detalle}")
        }
        Error::SinPublicacionCompatible { url, patron } => format!(
            "La lista de huellas {url} no tiene exactamente un archivo «{patron}»"
        ),
        Error::FirmaNoValida { lista, motivo } => format!(
            "La firma de la lista oficial de huellas {lista} no es válida ({}); no se instala",
            describir_fallo_de_firma(*motivo)
        ),
        Error::VersionDistinta {
            programa,
            esperada,
            obtenida,
        } => format!(
            "{} dice ser la versión «{obtenida}» y se pidió la «{esperada}»; no se instala",
            nombre_de_programa(programa)
        ),
        Error::RedireccionNoValida { url, destino } => match destino {
            Some(destino) => format!(
                "{url} no lleva a una publicación de su repositorio, sino a {destino}"
            ),
            None => format!("{url} no redirige a ninguna publicación"),
        },
        Error::ArchivoComprimido { ruta, detalle } => format!(
            "No se pudo leer el archivo comprimido {}: {detalle}",
            ruta_legible(ruta)
        ),
        Error::BinarioAusente { paquete, binario } => format!(
            "El paquete {} no contiene {binario}",
            ruta_legible(paquete)
        ),
        Error::LanzarProceso { programa, origen } => format!(
            "No se pudo ejecutar {}: {}",
            nombre_de_programa(programa),
            describir_fallo_al_lanzar(origen)
        ),
        Error::SinExploradorDeArchivos { carpeta, probados } => format!(
            "No hay ningún programa para abrir carpetas (se han probado {}). Ábrela a mano; está en {}. Para que el botón funcione, instala xdg-utils.",
            probados.join(" y "),
            ruta_legible(carpeta)
        ),
        Error::HistorialDanado { ruta, detalle } => format!(
            "El historial {} estaba dañado ({detalle}); se ha apartado y se empieza uno nuevo",
            ruta_legible(ruta)
        ),
        Error::HistorialVersionDesconocida { ruta, version } => format!(
            "El historial {} no se puede leer ({}); se ha apartado y se empieza uno nuevo",
            ruta_legible(ruta),
            version_de_historial_desconocida(*version)
        ),
        Error::BinarioDemasiadoGrande {
            ruta,
            bytes_maximos,
        } => format!(
            "{} pasa de {} MB al descomprimirlo, el máximo de «megabytes_maximos_por_binario» en {NOMBRE_ARCHIVO_CONFIGURACION}; no se instala",
            ruta_legible(ruta),
            bytes_maximos / crate::config::BYTES_POR_MEGABYTE
        ),
        Error::ConsultaSinRespuesta { segundos } => format!(
            "yt-dlp no respondió en {segundos} segundos y se detuvo la consulta. Vuelve a intentarlo; si la lista es muy larga, sube «segundos_maximos_de_consulta» en {NOMBRE_ARCHIVO_CONFIGURACION}"
        ),
        Error::HistorialSinLeer { ruta } => format!(
            "El historial {} no se pudo leer al arrancar; para no perderlo, esta sesión no lo modifica",
            ruta_legible(ruta)
        ),
        Error::Cancelada => "Descarga cancelada".to_string(),
        Error::DescargaEnCurso => "Ya hay una descarga en curso".to_string(),
        Error::NadaQueDescargar => "No hay ningún vídeo marcado para descargar".to_string(),
        Error::CarpetaDestinoNoValida { ruta, motivo } => {
            format!("La carpeta de destino «{ruta}» no vale: {}", describir_motivo_carpeta(motivo))
        }
        Error::ProcesoFallido {
            programa,
            codigo,
            ultimo_error,
        } => proceso_fallido(programa, *codigo, ultimo_error.as_deref()),
    }
}

/// El fallo de un programa externo: la explicación en español de su última
/// línea de error (o, si no se reconoce, cómo terminó) y, debajo, esa
/// línea tal cual tras [`DETALLE_TECNICO`].
fn proceso_fallido(programa: &Path, codigo: Option<i32>, ultimo_error: Option<&str>) -> String {
    let nombre = nombre_de_programa(programa);
    let final_del_proceso = match codigo {
        Some(c) => format!("{nombre} terminó con el código {c}"),
        None => format!("{nombre} terminó por una señal"),
    };
    match ultimo_error {
        Some(causa) => {
            let explicacion = match causa_de_ytdlp::causa_conocida(causa) {
                Some(conocida) => explicar_causa(conocida),
                None => {
                    format!("{final_del_proceso} por un motivo que {NOMBRE_VISIBLE} no reconoce.")
                }
            };
            format!("{explicacion}\n{DETALLE_TECNICO}{causa}")
        }
        None => format!("{final_del_proceso}, sin decir la causa"),
    }
}

#[cfg(test)]
mod pruebas;
