//! CeltDV: descargador de vídeos portable para Windows y Linux.
//!
//! Todo lo que el programa necesita (yt-dlp, ffmpeg, deno y su
//! configuración) se guarda en una carpeta junto al ejecutable. Nada se
//! instala en el sistema, no se usa APPDATA, HOME ni XDG y no se modifica el
//! PATH.
//!
//! Módulos, cada uno con una sola responsabilidad:
//! - [`config`]: lectura y validación de `celtdv.toml`.
//! - [`plataforma`]: qué binarios corresponden a cada sistema (lógica pura).
//! - [`rutas`]: carpetas portables a partir del ejecutable (lógica pura).
//! - [`instalador`]: instalación y actualización verificada de los
//!   componentes.
//! - [`argumentos`]: argumentos de yt-dlp (lógica pura).
//! - [`carpeta_destino`]: validación de la carpeta de destino.
//! - [`estado_descarga`]: estado de la descarga y sus transiciones (lógica
//!   de dominio).
//! - [`descarga_en_curso`]: la descarga de la interfaz junto con el control
//!   de su proceso, para que Detener detenga siempre ese proceso (lógica de
//!   dominio).
//! - [`lista_descargas`]: recorrido de una lista de descargas: cuándo se
//!   para y cómo termina (lógica de dominio).
//! - [`formatos`]: resoluciones reales y listas de reproducción a partir
//!   del JSON de yt-dlp (lógica pura).
//! - [`proceso`]: ejecución y detención de yt-dlp y otros programas.
//! - [`parciales`]: archivos a medias de una descarga detenida.
//! - [`historial`]: historial persistente de descargas.
//! - [`servicio`]: contrato que usa la interfaz.
//! - [`aviso_de_version`]: único módulo que usa aviso-version-github.
//! - [`inspeccion`]: único módulo que usa inspeccion-egui.
//! - [`icono`]: icono del programa, dibujado por código.
//! - [`registro`]: registro de errores.
//! - [`textos`]: todos los textos visibles.
//! - [`errores`]: errores tipados.
//! - [`ui`]: interfaz egui.
//! - [`ventana_fallida`]: aviso cuando la ventana no se puede abrir.

pub mod argumentos;
pub mod aviso_de_version;
pub mod carpeta_destino;
pub mod config;
pub mod descarga_en_curso;
pub mod errores;
pub mod estado_descarga;
pub mod formatos;
pub mod historial;
pub mod icono;
pub mod inspeccion;
pub mod instalador;
pub mod lista_descargas;
pub mod parciales;
pub mod plataforma;
pub mod proceso;
pub mod registro;
pub mod rutas;
pub mod servicio;
pub mod textos;
pub mod ui;
pub mod ventana_fallida;

/// Versión del programa: la del manifiesto raíz (`[workspace.package]`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod privacidad;
#[cfg(test)]
mod prosa;
