//! Cálculo y comprobación de huellas sha256 mientras se escribe un archivo.

use std::io::{self, Write};

use sha2::{Digest, Sha256};

use crate::config::HuellaSha256;

/// Escritor que calcula la huella sha256 de todo lo que pasa por él.
///
/// Permite verificar un paquete mientras se descarga, sin volver a leerlo
/// del disco.
pub struct EscritorConHuella<W: Write> {
    interior: W,
    calculo: Sha256,
}

impl<W: Write> EscritorConHuella<W> {
    /// Envuelve `interior`.
    pub fn nuevo(interior: W) -> Self {
        Self {
            interior,
            calculo: Sha256::new(),
        }
    }

    /// Vacía el escritor interior y devuelve la huella en hexadecimal y
    /// minúsculas.
    ///
    /// # Errores
    /// El error de E/S de vaciar el escritor interior.
    pub fn terminar(mut self) -> io::Result<String> {
        self.interior.flush()?;
        Ok(hexadecimal(&self.calculo.finalize()))
    }
}

impl<W: Write> Write for EscritorConHuella<W> {
    fn write(&mut self, datos: &[u8]) -> io::Result<usize> {
        let escritos = self.interior.write(datos)?;
        // Solo se resume lo que realmente se ha escrito.
        self.calculo.update(&datos[..escritos]);
        Ok(escritos)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.interior.flush()
    }
}

/// Huella sha256 de `bytes` en hexadecimal y minúsculas.
#[must_use]
pub fn de_bytes(bytes: &[u8]) -> String {
    hexadecimal(&Sha256::digest(bytes))
}

/// Convierte bytes en texto hexadecimal en minúsculas.
#[must_use]
pub fn hexadecimal(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut texto = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        // Escribir en un String no puede fallar.
        let _ = write!(texto, "{b:02x}");
    }
    texto
}

/// Indica si la huella obtenida coincide con la esperada.
pub fn coincide(esperada: &HuellaSha256, obtenida: &str) -> bool {
    esperada.como_texto() == obtenida
}

#[cfg(test)]
mod pruebas;
