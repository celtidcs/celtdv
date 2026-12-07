//! Carpetas portables de CeltDV.
//!
//! Todo lo que el programa guarda (configuración, binarios, cachés,
//! temporales y registro) cuelga de la carpeta del ejecutable. Nunca se usa
//! APPDATA, HOME ni XDG, y no se toca el PATH.
//!
//! La resolución es pura: recibe la ruta del ejecutable inyectada, de modo
//! que se puede probar sin depender de dónde se ejecuten las pruebas.

use std::path::{Path, PathBuf};

use crate::config::{NombresCarpetas, NOMBRE_ARCHIVO_CONFIGURACION};
use crate::errores::{Error, Resultado};
use crate::plataforma::{Componente, Plataforma};

/// Devuelve la carpeta que contiene el ejecutable.
///
/// # Errores
/// [`Error::SinCarpetaPadre`] si la ruta no tiene carpeta padre.
pub fn carpeta_del_ejecutable(ruta_ejecutable: &Path) -> Resultado<PathBuf> {
    ruta_ejecutable
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .ok_or_else(|| Error::SinCarpetaPadre {
            ruta: ruta_ejecutable.to_path_buf(),
        })
}

/// Ruta del archivo de configuración junto al ejecutable.
///
/// # Errores
/// Los de [`carpeta_del_ejecutable`].
pub fn archivo_configuracion(ruta_ejecutable: &Path) -> Resultado<PathBuf> {
    Ok(carpeta_del_ejecutable(ruta_ejecutable)?.join(NOMBRE_ARCHIVO_CONFIGURACION))
}

/// Rutas absolutas de todas las carpetas portables.
///
/// Invariante: todas las rutas cuelgan de `base`, la carpeta del ejecutable,
/// porque se construyen con nombres de carpeta validados de un solo
/// componente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarpetasPortables {
    base: PathBuf,
    datos: PathBuf,
    binarios: PathBuf,
    cache_ytdlp: PathBuf,
    cache_deno: PathBuf,
    temporales: PathBuf,
    registro: PathBuf,
    cache_graficos: PathBuf,
}

impl CarpetasPortables {
    /// Resuelve las carpetas a partir de la ruta del ejecutable.
    ///
    /// # Parámetros
    /// - `ruta_ejecutable`: ruta absoluta del ejecutable (en producción,
    ///   [`std::env::current_exe`]).
    /// - `nombres`: nombres de carpeta de la configuración.
    ///
    /// # Errores
    /// Los de [`carpeta_del_ejecutable`].
    pub fn desde_ejecutable(ruta_ejecutable: &Path, nombres: &NombresCarpetas) -> Resultado<Self> {
        let base = carpeta_del_ejecutable(ruta_ejecutable)?;
        Ok(Self::desde_base(&base, nombres))
    }

    /// Resuelve las carpetas a partir de la carpeta base.
    pub fn desde_base(base: &Path, nombres: &NombresCarpetas) -> Self {
        let datos = base.join(nombres.datos.como_texto());
        Self {
            base: base.to_path_buf(),
            binarios: datos.join(nombres.binarios.como_texto()),
            cache_ytdlp: datos.join(nombres.cache_ytdlp.como_texto()),
            cache_deno: datos.join(nombres.cache_deno.como_texto()),
            temporales: datos.join(nombres.temporales.como_texto()),
            registro: datos.join(nombres.registro.como_texto()),
            cache_graficos: datos.join(nombres.cache_graficos.como_texto()),
            datos,
        }
    }

    /// Carpeta del ejecutable.
    pub fn base(&self) -> &Path {
        &self.base
    }

    /// Carpeta de datos.
    pub fn datos(&self) -> &Path {
        &self.datos
    }

    /// Carpeta de binarios.
    pub fn binarios(&self) -> &Path {
        &self.binarios
    }

    /// Caché de yt-dlp.
    pub fn cache_ytdlp(&self) -> &Path {
        &self.cache_ytdlp
    }

    /// Caché de deno.
    pub fn cache_deno(&self) -> &Path {
        &self.cache_deno
    }

    /// Carpeta de temporales.
    pub fn temporales(&self) -> &Path {
        &self.temporales
    }

    /// Carpeta del registro de errores.
    pub fn registro(&self) -> &Path {
        &self.registro
    }

    /// Caché del controlador gráfico.
    pub fn cache_graficos(&self) -> &Path {
        &self.cache_graficos
    }

    /// Todas las carpetas que el programa debe crear, de la más externa a la
    /// más interna.
    pub fn todas(&self) -> [&Path; 7] {
        [
            &self.datos,
            &self.binarios,
            &self.cache_ytdlp,
            &self.cache_deno,
            &self.temporales,
            &self.registro,
            &self.cache_graficos,
        ]
    }

    /// Ruta absoluta del binario principal de `componente`.
    pub fn binario(&self, plataforma: Plataforma, componente: Componente) -> PathBuf {
        self.binarios.join(plataforma.binario_principal(componente))
    }
}

#[cfg(test)]
mod pruebas;
