//! Red: el descargador HTTPS de los componentes ([`descarga_https`]).
//!
//! Usa el cliente `ureq` que reexporta la biblioteca aviso-version-github,
//! para no llevar dos clientes HTTP en el programa. El aviso de versión
//! ([`crate::aviso_de_version`]) usa la misma biblioteca por su cuenta.

pub mod descarga_https;
