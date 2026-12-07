//! Plataformas soportadas y binarios que corresponden a cada una.
//!
//! Lógica pura: decide qué binarios forman cada componente, cómo viene
//! empaquetado y cómo se llama el binario en disco, sin tocar disco ni red.

use crate::errores::{Error, Resultado};

/// Sistema operativo soportado (siempre x86_64).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plataforma {
    /// Windows x86_64.
    Windows,
    /// Linux x86_64.
    Linux,
}

/// Dependencia externa que CeltDV descarga e instala junto al ejecutable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Componente {
    /// yt-dlp, el motor de descarga.
    YtDlp,
    /// ffmpeg y ffprobe, para mezclar y convertir.
    Ffmpeg,
    /// deno, motor de JavaScript que yt-dlp necesita para YouTube.
    Deno,
}

impl Componente {
    /// Todos los componentes, en el orden en que se instalan.
    pub const TODOS: [Componente; 3] = [Componente::YtDlp, Componente::Ffmpeg, Componente::Deno];

    /// Argumentos con los que cada binario del componente informa de su
    /// versión y termina; se usan para comprobar que un binario nuevo
    /// ejecuta antes de sustituir al anterior.
    pub fn argumentos_version(self) -> &'static [&'static str] {
        match self {
            Componente::YtDlp | Componente::Deno => &["--version"],
            Componente::Ffmpeg => &["-version"],
        }
    }

    /// Nombre corto del componente, para la marca de instalación.
    pub fn identificador(self) -> &'static str {
        match self {
            Componente::YtDlp => "yt-dlp",
            Componente::Ffmpeg => "ffmpeg",
            Componente::Deno => "deno",
        }
    }
}

/// Forma en que se publica un paquete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoPaquete {
    /// El archivo descargado es directamente el ejecutable.
    Ejecutable,
    /// Archivo ZIP que contiene los binarios.
    Zip,
    /// Archivo tar comprimido con xz que contiene los binarios.
    TarXz,
}

/// Binario que un paquete debe aportar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinarioEsperado {
    /// Nombre del archivo dentro del paquete (solo el último componente de
    /// la ruta; la carpeta interna se ignora).
    pub nombre_en_paquete: &'static str,
    /// Nombre fijo con el que se guarda en la carpeta de binarios.
    pub nombre_instalado: &'static str,
}

impl Plataforma {
    /// Detecta la plataforma de compilación.
    ///
    /// # Errores
    /// [`Error::PlataformaNoSoportada`] fuera de Windows o Linux en x86_64.
    pub fn actual() -> Resultado<Self> {
        Self::desde(std::env::consts::OS, std::env::consts::ARCH)
    }

    /// Traduce el nombre de sistema y arquitectura de
    /// [`std::env::consts`] a una plataforma soportada.
    ///
    /// # Errores
    /// [`Error::PlataformaNoSoportada`] si la combinación no está soportada.
    pub fn desde(sistema: &'static str, arquitectura: &'static str) -> Resultado<Self> {
        match (sistema, arquitectura) {
            ("windows", "x86_64") => Ok(Plataforma::Windows),
            ("linux", "x86_64") => Ok(Plataforma::Linux),
            _ => Err(Error::PlataformaNoSoportada {
                sistema,
                arquitectura,
            }),
        }
    }

    /// Formato en que se publica el paquete de `componente` para esta
    /// plataforma, según las páginas oficiales citadas en la configuración.
    pub fn formato_paquete(self, componente: Componente) -> FormatoPaquete {
        match (componente, self) {
            (Componente::YtDlp, _) => FormatoPaquete::Ejecutable,
            (Componente::Ffmpeg, Plataforma::Windows) => FormatoPaquete::Zip,
            (Componente::Ffmpeg, Plataforma::Linux) => FormatoPaquete::TarXz,
            (Componente::Deno, _) => FormatoPaquete::Zip,
        }
    }

    /// Binarios que aporta el paquete de `componente` en esta plataforma.
    pub fn binarios(self, componente: Componente) -> &'static [BinarioEsperado] {
        match (componente, self) {
            (Componente::YtDlp, Plataforma::Windows) => &[BinarioEsperado {
                nombre_en_paquete: "yt-dlp.exe",
                nombre_instalado: "yt-dlp.exe",
            }],
            (Componente::YtDlp, Plataforma::Linux) => &[BinarioEsperado {
                nombre_en_paquete: "yt-dlp_linux",
                nombre_instalado: "yt-dlp",
            }],
            (Componente::Ffmpeg, Plataforma::Windows) => &[
                BinarioEsperado {
                    nombre_en_paquete: "ffmpeg.exe",
                    nombre_instalado: "ffmpeg.exe",
                },
                BinarioEsperado {
                    nombre_en_paquete: "ffprobe.exe",
                    nombre_instalado: "ffprobe.exe",
                },
            ],
            (Componente::Ffmpeg, Plataforma::Linux) => &[
                BinarioEsperado {
                    nombre_en_paquete: "ffmpeg",
                    nombre_instalado: "ffmpeg",
                },
                BinarioEsperado {
                    nombre_en_paquete: "ffprobe",
                    nombre_instalado: "ffprobe",
                },
            ],
            (Componente::Deno, Plataforma::Windows) => &[BinarioEsperado {
                nombre_en_paquete: "deno.exe",
                nombre_instalado: "deno.exe",
            }],
            (Componente::Deno, Plataforma::Linux) => &[BinarioEsperado {
                nombre_en_paquete: "deno",
                nombre_instalado: "deno",
            }],
        }
    }

    /// Nombre instalado del binario principal de `componente` (el primero
    /// de [`Plataforma::binarios`]).
    pub fn binario_principal(self, componente: Componente) -> &'static str {
        // Cada lista de `binarios` tiene al menos un elemento por
        // construcción; el valor de reserva nunca se usa.
        self.binarios(componente)
            .first()
            .map_or("", |b| b.nombre_instalado)
    }
}

#[cfg(test)]
mod pruebas;
