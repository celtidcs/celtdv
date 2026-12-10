//! Lo que el usuario escribe y elige en la ventana, y las decisiones que
//! salen de ello. Lógica pura: no dibuja ni lanza nada.

use crate::argumentos::{Calidad, Formato, Resolucion, UrlVideo};
use crate::errores::Error;
use crate::formatos::{EntradaLista, InfoConsulta};

use super::puerto::Trabajo;

/// Tipo de salida elegido en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EleccionFormato {
    /// Vídeo, en mkv.
    Video,
    /// Audio mp3.
    Audio,
}

/// Lo que se sabe de la URL escrita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoConsulta {
    /// No se ha consultado.
    Ninguna,
    /// Consulta en curso.
    Consultando,
    /// Un vídeo y sus resoluciones reales.
    Video {
        titulo: String,
        resoluciones: Vec<Resolucion>,
    },
    /// Una lista y sus vídeos, cada uno con su casilla.
    Lista {
        titulo: String,
        entradas: Vec<EntradaMarcable>,
    },
    /// La consulta falló.
    Fallida(String),
}

/// Un vídeo de una lista consultada y si está marcado para descargarlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaMarcable {
    pub entrada: EntradaLista,
    pub marcada: bool,
}

/// El formulario de la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Formulario {
    /// URL escrita.
    pub url: String,
    /// Carpeta de destino escrita (aún sin validar).
    pub carpeta_destino: String,
    /// Formato elegido.
    pub formato: EleccionFormato,
    /// Lo que se sabe de la URL consultada.
    pub consulta: EstadoConsulta,
    /// URL a la que corresponde `consulta`.
    pub url_consultada: String,
    /// Resolución exacta elegida para un vídeo; `None` es «Mejor».
    pub resolucion: Option<Resolucion>,
    /// Altura máxima para una lista; `None` es «Mejor».
    pub altura_maxima: Option<u32>,
}

impl Default for Formulario {
    fn default() -> Self {
        Self {
            url: String::new(),
            carpeta_destino: String::new(),
            formato: EleccionFormato::Video,
            consulta: EstadoConsulta::Ninguna,
            url_consultada: String::new(),
            resolucion: None,
            altura_maxima: None,
        }
    }
}

impl Formulario {
    /// Si la consulta corresponde a la URL que está escrita ahora.
    #[must_use]
    pub fn consulta_vigente(&self) -> bool {
        self.url.trim() == self.url_consultada
    }

    /// Calidad pedida para un vídeo suelto: la resolución elegida si la
    /// consulta es de esta URL; si no, la mejor.
    #[must_use]
    pub fn calidad_video(&self) -> Calidad {
        match (self.consulta_vigente(), self.resolucion) {
            (true, Some(r)) => Calidad::Exacta(r),
            _ => Calidad::Mejor,
        }
    }

    /// Si se puede pulsar Descargar: no hay otra descarga, la aplicación
    /// está en la pantalla principal, no se está consultando y hay URL.
    #[must_use]
    pub fn se_puede_descargar(&self, descargando: bool, en_pantalla_principal: bool) -> bool {
        !descargando
            && en_pantalla_principal
            && self.consulta != EstadoConsulta::Consultando
            && !self.url.trim().is_empty()
    }

    /// Los trabajos de descarga: los vídeos marcados de la lista consultada
    /// o la URL escrita.
    ///
    /// # Errores
    /// [`Error::ValorNoValido`] si la URL escrita no vale.
    pub fn trabajos(&self) -> Result<Vec<Trabajo>, Error> {
        let audio = self.formato == EleccionFormato::Audio;
        if let (EstadoConsulta::Lista { entradas, .. }, true) =
            (&self.consulta, self.consulta_vigente())
        {
            let formato = if audio {
                Formato::Audio
            } else {
                Formato::Video(self.altura_maxima.map_or(Calidad::Mejor, Calidad::Maxima))
            };
            return Ok(entradas
                .iter()
                .filter(|e| e.marcada)
                .map(|e| Trabajo {
                    url: e.entrada.url.clone(),
                    titulo: e.entrada.titulo.clone(),
                    formato,
                })
                .collect());
        }
        let url = UrlVideo::nueva(&self.url)?;
        // El título consultado solo vale si la URL es la que se consultó; si
        // se cambió después, el historial guarda la URL escrita.
        let titulo = match (&self.consulta, url.como_texto() == self.url_consultada) {
            (EstadoConsulta::Video { titulo, .. }, true) => titulo.clone(),
            _ => url.como_texto().to_string(),
        };
        let formato = if audio {
            Formato::Audio
        } else {
            Formato::Video(self.calidad_video())
        };
        Ok(vec![Trabajo {
            url,
            titulo,
            formato,
        }])
    }

    /// Empieza una consulta de la URL escrita: devuelve la URL que hay que
    /// consultar, o `None` si no vale (y la consulta queda fallida).
    pub fn empezar_consulta(&mut self) -> Option<UrlVideo> {
        match UrlVideo::nueva(&self.url) {
            Ok(url) => {
                self.consulta = EstadoConsulta::Consultando;
                self.url_consultada = url.como_texto().to_string();
                self.resolucion = None;
                Some(url)
            }
            Err(e) => {
                self.consulta = EstadoConsulta::Fallida(e.to_string());
                None
            }
        }
    }

    /// Recibe el resultado de la consulta de `url`. Si ya se consultó otra
    /// URL después, no interesa y se descarta.
    pub fn recibir_consulta(&mut self, url: &str, resultado: Result<InfoConsulta, String>) {
        if url != self.url_consultada {
            return;
        }
        self.consulta = match resultado {
            Ok(InfoConsulta::Video {
                titulo,
                resoluciones,
            }) => EstadoConsulta::Video {
                titulo,
                resoluciones,
            },
            Ok(InfoConsulta::Lista { titulo, entradas }) => EstadoConsulta::Lista {
                titulo,
                entradas: entradas
                    .into_iter()
                    .map(|entrada| EntradaMarcable {
                        entrada,
                        marcada: true,
                    })
                    .collect(),
            },
            Err(e) => EstadoConsulta::Fallida(e),
        };
    }
}

#[cfg(test)]
#[path = "formulario/pruebas.rs"]
mod pruebas;
