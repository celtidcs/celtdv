//! Errores tipados de CeltDV.
//!
//! Todos los fallos del programa se representan con [`Error`], que conserva
//! el contexto (rutas, direcciones, huellas) y la causa de origen cuando la
//! hay. La capa exterior (la interfaz) decide cómo presentarlos; el texto
//! visible se compone en [`crate::textos`].

use std::fmt;
use std::io;
use std::path::PathBuf;

/// Gravedad de un error, para que la interfaz decida si el programa puede
/// seguir o tiene que detenerse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gravedad {
    /// El usuario puede corregir la causa y volver a intentarlo sin reiniciar
    /// (por ejemplo, una URL mal escrita o un vídeo que no existe).
    Recuperable,
    /// El programa no puede funcionar hasta que se corrija la causa y se
    /// reinicie (configuración inválida, dependencias sin instalar…).
    Fatal,
}

/// Causa por la que un valor de la configuración o de la entrada del usuario
/// no es válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MotivoInvalidez {
    /// La huella sha256 no tiene 64 cifras hexadecimales.
    HuellaMalFormada,
    /// La dirección no empieza por `https://`.
    UrlNoSegura,
    /// La URL del vídeo no empieza por `http://` ni `https://` o contiene
    /// espacios o caracteres de control.
    UrlVideoMalFormada,
    /// El nombre de carpeta está vacío, tiene separadores o es `.`/`..`.
    NombreCarpetaNoSimple,
    /// Un patrón o nombre de archivo no es un nombre simple o tiene más de
    /// un comodín.
    PatronNoValido,
    /// Un nombre que llega de GitHub (etiqueta o archivo de la lista de
    /// huellas) no es un nombre simple.
    NombreRemotoNoValido,
    /// La página de la última publicación no termina en `/releases/latest`.
    PaginaUltimaNoValida,
}

/// Causa por la que la carpeta de destino no vale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MotivoCarpeta {
    /// No se escribió ninguna carpeta.
    Vacia,
    /// La ruta no es absoluta.
    Relativa,
    /// La ruta no existe.
    NoExiste,
    /// La ruta existe pero no es una carpeta.
    NoEsCarpeta,
    /// No se puede escribir en ella, con el detalle del sistema.
    SinEscritura(String),
}

/// Error de CeltDV, con su contexto.
///
/// Invariante: cada variante lleva los datos necesarios para reproducir el
/// fallo (ruta, dirección o valor) y, si existe, la causa de origen.
#[derive(Debug)]
pub enum Error {
    /// No se pudo averiguar la ruta del ejecutable en curso.
    RutaEjecutable { origen: io::Error },
    /// La ruta del ejecutable no tiene carpeta padre.
    SinCarpetaPadre { ruta: PathBuf },
    /// El sistema operativo o la arquitectura no están soportados.
    PlataformaNoSoportada {
        sistema: &'static str,
        arquitectura: &'static str,
    },
    /// No se pudo leer el archivo de configuración.
    LeerConfiguracion { ruta: PathBuf, origen: io::Error },
    /// No se pudo crear el archivo de configuración por defecto.
    EscribirConfiguracion { ruta: PathBuf, origen: io::Error },
    /// El archivo de configuración no es TOML válido o le faltan campos.
    ConfiguracionMalFormada { ruta: PathBuf, detalle: String },
    /// Un valor concreto de la configuración o de la entrada no es válido.
    ValorNoValido {
        campo: String,
        valor: String,
        motivo: MotivoInvalidez,
    },
    /// No se pudo crear una carpeta.
    CrearCarpeta { ruta: PathBuf, origen: io::Error },
    /// Fallo de red al descargar un paquete.
    Red { url: String, detalle: String },
    /// No se pudo guardar en disco lo que llegó por la red.
    EscribirDescarga { url: String, origen: io::Error },
    /// El servidor respondió con un código HTTP de error.
    RespuestaHttp { url: String, estado: u16 },
    /// El paquete supera el tamaño máximo configurado.
    PaqueteDemasiadoGrande { url: String, limite_bytes: u64 },
    /// Fallo de lectura o escritura en disco.
    Disco { ruta: PathBuf, origen: io::Error },
    /// La huella sha256 del archivo descargado no coincide con la fijada.
    /// El archivo ya se ha borrado cuando se devuelve este error.
    HuellaNoCoincide {
        archivo: PathBuf,
        esperada: String,
        obtenida: String,
    },
    /// La lista oficial de huellas no contiene la del archivo (o, en formato
    /// de huella única, no contiene exactamente una).
    HuellaAusenteEnLista { lista: String, archivo: String },
    /// La respuesta de la API de publicaciones no se puede interpretar.
    RespuestaApiNoValida { url: String, detalle: String },
    /// Ninguna publicación reciente tiene un archivo que encaje con el
    /// patrón configurado.
    SinPublicacionCompatible { url: String, patron: String },
    /// La firma de la lista oficial de huellas no es válida. No se instala.
    FirmaNoValida {
        lista: String,
        motivo: crate::instalador::firma::lector::FalloDeFirma,
    },
    /// El binario nuevo dice una versión distinta de la etiqueta de la
    /// publicación que se pidió. No se instala.
    VersionDistinta {
        programa: PathBuf,
        esperada: String,
        obtenida: String,
    },
    /// La página de la última publicación no redirige a una publicación de
    /// su repositorio.
    RedireccionNoValida {
        url: String,
        destino: Option<String>,
    },
    /// El archivo comprimido está dañado o no se puede leer.
    ArchivoComprimido { ruta: PathBuf, detalle: String },
    /// Al paquete le falta un binario que debería contener.
    BinarioAusente { paquete: PathBuf, binario: String },
    /// No se pudo lanzar un programa externo.
    LanzarProceso {
        programa: PathBuf,
        origen: io::Error,
    },
    /// No hay ningún programa para abrir la carpeta en el explorador.
    SinExploradorDeArchivos {
        carpeta: PathBuf,
        probados: Vec<String>,
    },
    /// El archivo de historial está dañado o es de otra versión.
    HistorialDanado { ruta: PathBuf, detalle: String },
    /// El usuario detuvo la descarga.
    Cancelada,
    /// Se pidió otra descarga con una en curso.
    DescargaEnCurso,
    /// No hay ningún vídeo que descargar (lista sin vídeos marcados).
    NadaQueDescargar,
    /// La carpeta de destino no es válida.
    CarpetaDestinoNoValida { ruta: String, motivo: MotivoCarpeta },
    /// El programa externo terminó con un código de error.
    ProcesoFallido {
        programa: PathBuf,
        codigo: Option<i32>,
        /// Última línea de error que escribió el programa, si escribió alguna.
        ultimo_error: Option<String>,
    },
}

impl Error {
    /// Devuelve la gravedad del error.
    ///
    /// Los fallos de una descarga concreta de vídeo son recuperables; el
    /// resto impide que el programa funcione y son fatales.
    pub fn gravedad(&self) -> Gravedad {
        match self {
            Error::ProcesoFallido { .. }
            | Error::LanzarProceso { .. }
            | Error::SinExploradorDeArchivos { .. }
            | Error::Cancelada
            | Error::DescargaEnCurso
            | Error::NadaQueDescargar
            | Error::CarpetaDestinoNoValida { .. }
            | Error::HistorialDanado { .. } => Gravedad::Recuperable,
            Error::ValorNoValido {
                motivo: MotivoInvalidez::UrlVideoMalFormada,
                ..
            } => Gravedad::Recuperable,
            _ => Gravedad::Fatal,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::textos::describir_error(self))
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::RutaEjecutable { origen }
            | Error::LeerConfiguracion { origen, .. }
            | Error::EscribirConfiguracion { origen, .. }
            | Error::CrearCarpeta { origen, .. }
            | Error::Disco { origen, .. }
            | Error::EscribirDescarga { origen, .. }
            | Error::LanzarProceso { origen, .. } => Some(origen),
            _ => None,
        }
    }
}

/// Resultado con el error de CeltDV.
pub type Resultado<T> = std::result::Result<T, Error>;
