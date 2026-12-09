//! Firma criptográfica de las listas oficiales de huellas.
//!
//! De los tres componentes, solo yt-dlp firma su lista de huellas: cada
//! publicación trae `SHA2-256SUMS.sig`, una firma OpenPGP de `SHA2-256SUMS`
//! con la clave publicada en su repositorio (apartado Release Files de
//! https://github.com/yt-dlp/yt-dlp/blob/master/README.md). ffmpeg (FFmpeg-Builds)
//! y deno no publican firma (ver documentation/features.md).
//!
//! La comprobación es lógica pura: recibe los bytes de la lista y de la
//! firma y la clave fijada, y no toca la red ni el disco. El lector del
//! formato está en [`lector`]; la operación RSA la hace la biblioteca rsa
//! 0.10 (https://crates.io/crates/rsa/0.10.0), la primera versión con la
//! corrección de RUSTSEC-2023-0071.
//!
//! Mensaje firmado de una firma v4, según RFC 9580, apartado 5.2.4
//! (https://www.rfc-editor.org/rfc/rfc9580): los datos, la parte con hash
//! del paquete de firma y un final de seis octetos, 0x04, 0xFF y la
//! longitud de esa parte en cuatro octetos.

pub mod lector;

use rsa::sha2::{Digest, Sha256, Sha512};
use rsa::{BoxedUint, PublicKey};

use crate::plataforma::Componente;
use lector::{ClaveRsa, FalloDeFirma, FirmaV4, ETIQUETA_FIRMA, HASH_SHA256, LONGITUD_HUELLA_V4};

/// Clave pública con que yt-dlp firma sus listas de huellas: copia byte a
/// byte de https://github.com/yt-dlp/yt-dlp/raw/master/public.key, enlazada
/// desde su README (sha256 45d6b415928b5f3e228b461fa9e6d7eb56a824931c785ece00279a06c7a6d6e5,
/// descargada el 2026-12-07).
pub const CLAVE_DE_YT_DLP: &str = include_str!("../../recursos/yt-dlp-public.key");

/// Huella v4 de [`CLAVE_DE_YT_DLP`] (RFC 9580, apartado 5.5.4.2): la que muestra
/// `gpg --verify` con la firma de 2026.12.06. Una prueba comprueba que es
/// la de la clave incluida.
pub const HUELLA_DE_YT_DLP: [u8; LONGITUD_HUELLA_V4] = [
    0xAC, 0x0C, 0xBB, 0xE6, 0x84, 0x8D, 0x6A, 0x87, 0x34, 0x64, 0xAF, 0x4E, 0x57, 0xCF, 0x65, 0x93,
    0x3B, 0x5A, 0x75, 0x81,
];

/// Sufijo con que yt-dlp publica la firma de cada lista de huellas
/// (`SHA2-256SUMS` → `SHA2-256SUMS.sig`, apartado Release Files de su README).
pub const SUFIJO_DE_FIRMA: &str = ".sig";

/// Final de seis octetos del mensaje firmado de una firma v4 (RFC 9580
/// apartado 5.2.4): versión 4 y 0xFF, seguidos de la longitud.
const FINAL_V4: [u8; 2] = [lector::VERSION_ADMITIDA, 0xFF];

/// Clave fijada: la armadura de la clave y la huella que tiene que traer la
/// firma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClaveFijada {
    /// Clave pública en armadura ASCII.
    pub armadura: &'static str,
    /// Huella v4 de la clave.
    pub huella: [u8; LONGITUD_HUELLA_V4],
}

/// La clave con que tiene que estar firmada la lista de huellas de
/// `componente`, o `None` si su publicador no firma. Es una decisión del
/// programa, no de la configuración: no se puede desactivar.
pub fn clave_exigida(componente: Componente) -> Option<ClaveFijada> {
    match componente {
        Componente::YtDlp => Some(ClaveFijada {
            armadura: CLAVE_DE_YT_DLP,
            huella: HUELLA_DE_YT_DLP,
        }),
        Componente::Ffmpeg | Componente::Deno => None,
    }
}

/// Comprueba la firma de una lista de huellas. El instalador la recibe
/// inyectada; en producción es [`FirmasOficiales`].
pub trait VerificadorDeFirmas {
    /// Comprueba que `firma` firma `lista` con `clave`.
    ///
    /// # Errores
    /// El [`FalloDeFirma`] que explica por qué no se acepta.
    fn verificar(
        &self,
        clave: &ClaveFijada,
        lista: &[u8],
        firma: &[u8],
    ) -> Result<(), FalloDeFirma>;
}

/// El verificador real: [`verificar`].
pub struct FirmasOficiales;

impl VerificadorDeFirmas for FirmasOficiales {
    fn verificar(
        &self,
        clave: &ClaveFijada,
        lista: &[u8],
        firma: &[u8],
    ) -> Result<(), FalloDeFirma> {
        verificar(datos_de_la_clave(clave)?, lista, firma, &clave.huella)
    }
}

/// Lee la clave RSA de una clave fijada.
fn datos_de_la_clave(clave: &ClaveFijada) -> Result<ClaveRsa, FalloDeFirma> {
    lector::clave_rsa(&lector::sin_armadura(clave.armadura)?)
}

/// Comprueba que `firma`, un paquete de firma OpenPGP v4 suelto, firma
/// `datos` con la clave RSA `clave`, cuya huella es `huella`.
///
/// Orden: forma del paquete, huella del emisor, 16 bits izquierdos del hash
/// y, por último, la operación RSA (PKCS #1 v1.5, RFC 9580, apartado 5.2.3.1).
///
/// # Errores
/// El primer [`FalloDeFirma`] encontrado.
pub fn verificar(
    clave: ClaveRsa,
    datos: &[u8],
    firma: &[u8],
    huella: &[u8; LONGITUD_HUELLA_V4],
) -> Result<(), FalloDeFirma> {
    let leida = lector::firma_v4(lector::unico_paquete(firma, ETIQUETA_FIRMA)?)?;
    if &leida.emisor != huella {
        return Err(FalloDeFirma::EmisorDistinto);
    }
    let resumen = resumen_firmado(&leida, datos)?;
    if resumen.get(..leida.prefijo.len()) != Some(&leida.prefijo[..]) {
        return Err(FalloDeFirma::PrefijoDistinto);
    }
    let publica = PublicKey::new(
        BoxedUint::from_be_slice_vartime(&clave.n),
        BoxedUint::from_be_slice_vartime(&clave.e),
    )
    .map_err(|_| FalloDeFirma::ClaveNoValida)?;
    let firma_completa = con_ceros_a_la_izquierda(leida.valor, clave.n.len())?;
    let comprobada = if leida.hash == HASH_SHA256 {
        publica.pkcs1v15_verify_prehash::<Sha256>(&resumen, &firma_completa)
    } else {
        publica.pkcs1v15_verify_prehash::<Sha512>(&resumen, &firma_completa)
    };
    comprobada.map_err(|_| FalloDeFirma::NoCoincide)
}

/// Hash del mensaje firmado (RFC 9580, apartado 5.2.4) con el algoritmo de la firma.
fn resumen_firmado(firma: &FirmaV4<'_>, datos: &[u8]) -> Result<Vec<u8>, FalloDeFirma> {
    let longitud = u32::try_from(firma.parte_con_hash.len())
        .map_err(|_| FalloDeFirma::DemasiadoGrande)?
        .to_be_bytes();
    let partes: [&[u8]; 4] = [datos, firma.parte_con_hash, &FINAL_V4, &longitud];
    Ok(if firma.hash == HASH_SHA256 {
        resumir::<Sha256>(&partes)
    } else {
        resumir::<Sha512>(&partes)
    })
}

fn resumir<D: Digest>(partes: &[&[u8]]) -> Vec<u8> {
    let mut hash = D::new();
    for parte in partes {
        hash.update(parte);
    }
    hash.finalize().to_vec()
}

/// La firma RSA ocupa tantos octetos como el módulo; el MPI la guarda sin
/// los ceros a la izquierda (RFC 9580, apartado 3.2), así que se rellenan.
fn con_ceros_a_la_izquierda(valor: &[u8], octetos: usize) -> Result<Vec<u8>, FalloDeFirma> {
    let ceros = octetos
        .checked_sub(valor.len())
        .ok_or(FalloDeFirma::NoCoincide)?;
    let mut completa = vec![0; ceros];
    completa.extend_from_slice(valor);
    Ok(completa)
}

#[cfg(test)]
mod pruebas;
