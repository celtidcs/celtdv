//! Tabla de los componentes externos: todo lo que distingue a uno de otro
//! está en su descriptor. Añadir un componente es añadir una variante a
//! [`Componente`] y su fila a [`DESCRIPTORES`]; el resto del programa lee
//! la tabla.
//!
//! Lógica pura: no toca disco ni red.

use crate::instalador::firma::{ClaveFijada, CLAVE_DE_YT_DLP, HUELLA_DE_YT_DLP};
use crate::plataforma::{BinarioEsperado, Componente, FormatoPaquete, Plataforma};

/// Cómo viene un componente en una plataforma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnPlataforma {
    /// Plataforma de la fila.
    pub plataforma: Plataforma,
    /// Forma del paquete, según las páginas oficiales citadas en la
    /// configuración.
    pub formato: FormatoPaquete,
    /// Binarios que aporta el paquete; el primero es el principal.
    pub binarios: &'static [BinarioEsperado],
}

/// Todo lo que distingue a un componente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DescriptorDeComponente {
    /// Componente de la fila.
    pub componente: Componente,
    /// Nombre corto: el que se ve y el de su marca de instalación.
    pub identificador: &'static str,
    /// Nombre de su sección en `[componentes]` de `celtdv.toml`.
    pub clave_de_configuracion: &'static str,
    /// Argumentos con los que cada binario informa de su versión y termina.
    pub argumentos_version: &'static [&'static str],
    /// Clave con que tiene que estar firmada su lista de huellas, o `None`
    /// si su publicador no firma. Es una decisión del programa, no de la
    /// configuración: no se puede desactivar.
    pub clave_exigida: Option<ClaveFijada>,
    /// Paquete en cada plataforma, en el orden de [`Plataforma`].
    pub por_plataforma: [EnPlataforma; 2],
}

/// La tabla, en el orden de [`Componente`].
pub const DESCRIPTORES: [DescriptorDeComponente; 3] = [
    DescriptorDeComponente {
        componente: Componente::YtDlp,
        identificador: "yt-dlp",
        clave_de_configuracion: "yt_dlp",
        argumentos_version: &["--version"],
        clave_exigida: Some(ClaveFijada {
            armadura: CLAVE_DE_YT_DLP,
            huella: HUELLA_DE_YT_DLP,
        }),
        por_plataforma: [
            EnPlataforma {
                plataforma: Plataforma::Windows,
                formato: FormatoPaquete::Ejecutable,
                binarios: &[BinarioEsperado {
                    nombre_en_paquete: "yt-dlp.exe",
                    nombre_instalado: "yt-dlp.exe",
                }],
            },
            EnPlataforma {
                plataforma: Plataforma::Linux,
                formato: FormatoPaquete::Ejecutable,
                binarios: &[BinarioEsperado {
                    nombre_en_paquete: "yt-dlp_linux",
                    nombre_instalado: "yt-dlp",
                }],
            },
        ],
    },
    DescriptorDeComponente {
        componente: Componente::Ffmpeg,
        identificador: "ffmpeg",
        clave_de_configuracion: "ffmpeg",
        argumentos_version: &["-version"],
        clave_exigida: None,
        por_plataforma: [
            EnPlataforma {
                plataforma: Plataforma::Windows,
                formato: FormatoPaquete::Zip,
                binarios: &[
                    BinarioEsperado {
                        nombre_en_paquete: "ffmpeg.exe",
                        nombre_instalado: "ffmpeg.exe",
                    },
                    BinarioEsperado {
                        nombre_en_paquete: "ffprobe.exe",
                        nombre_instalado: "ffprobe.exe",
                    },
                ],
            },
            EnPlataforma {
                plataforma: Plataforma::Linux,
                formato: FormatoPaquete::TarXz,
                binarios: &[
                    BinarioEsperado {
                        nombre_en_paquete: "ffmpeg",
                        nombre_instalado: "ffmpeg",
                    },
                    BinarioEsperado {
                        nombre_en_paquete: "ffprobe",
                        nombre_instalado: "ffprobe",
                    },
                ],
            },
        ],
    },
    DescriptorDeComponente {
        componente: Componente::Deno,
        identificador: "deno",
        clave_de_configuracion: "deno",
        argumentos_version: &["--version"],
        clave_exigida: None,
        por_plataforma: [
            EnPlataforma {
                plataforma: Plataforma::Windows,
                formato: FormatoPaquete::Zip,
                binarios: &[BinarioEsperado {
                    nombre_en_paquete: "deno.exe",
                    nombre_instalado: "deno.exe",
                }],
            },
            EnPlataforma {
                plataforma: Plataforma::Linux,
                formato: FormatoPaquete::Zip,
                binarios: &[BinarioEsperado {
                    nombre_en_paquete: "deno",
                    nombre_instalado: "deno",
                }],
            },
        ],
    },
];

// La tabla está en el orden de `Componente` y de `Plataforma`, y cada
// paquete aporta al menos un binario: así se puede indexar sin buscar y
// el binario principal siempre existe. Se comprueba al compilar.
const _: () = {
    let mut i = 0;
    while i < DESCRIPTORES.len() {
        let fila = &DESCRIPTORES[i];
        assert!(fila.componente as usize == i);
        let mut j = 0;
        while j < fila.por_plataforma.len() {
            assert!(fila.por_plataforma[j].plataforma as usize == j);
            assert!(!matches!(fila.por_plataforma[j].binarios, []));
            j += 1;
        }
        i += 1;
    }
};

impl Componente {
    /// Su fila de [`DESCRIPTORES`].
    #[must_use]
    pub fn descriptor(self) -> &'static DescriptorDeComponente {
        &DESCRIPTORES[self as usize]
    }
}

impl DescriptorDeComponente {
    /// Su paquete en `plataforma`.
    #[must_use]
    pub fn en(&self, plataforma: Plataforma) -> &EnPlataforma {
        &self.por_plataforma[plataforma as usize]
    }
}

#[cfg(test)]
#[path = "componentes/pruebas.rs"]
mod pruebas;
