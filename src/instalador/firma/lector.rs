//! Lector OpenPGP mínimo y estricto: solo lo necesario para comprobar la
//! firma de una lista de huellas con una clave RSA fijada.
//!
//! Es la superficie de ataque de la firma, porque lee bytes que llegan de
//! la red. Es puro (bytes → resultado), no indexa sin comprobar y no puede
//! provocar un pánico: todo acceso pasa por [`Cursor`], que devuelve
//! [`FalloDeFirma::Truncada`] cuando faltan datos. Todo lo que no sea el
//! único caso admitido se rechaza.
//!
//! Formato según RFC 9580, OpenPGP (https://www.rfc-editor.org/rfc/rfc9580):
//! - apartado 3.2, enteros multiprecisión (MPI).
//! - apartado 4.2, cabeceras de paquete, en formato OpenPGP y en formato heredado.
//! - apartado 5.2.3, paquete de firma v4; apartado 5.2.3.7, formato de los subpaquetes;
//!   apartado 5.2.3.35, huella del emisor.
//! - apartado 5.5.2, paquete de clave pública v4.
//! - apartado 6.2, armadura ASCII de la clave.

use base64::Engine;

/// Etiqueta del paquete de firma (RFC 9580, apartado 5.2).
pub const ETIQUETA_FIRMA: u8 = 2;
/// Etiqueta del paquete de clave pública (RFC 9580, apartado 5.5.1.1).
pub const ETIQUETA_CLAVE_PUBLICA: u8 = 6;
/// Única versión admitida de firma y de clave (RFC 9580, apartado 5.2.3 y apartado 5.5.2.3).
pub const VERSION_ADMITIDA: u8 = 4;
/// Tipo de firma de un documento binario (RFC 9580, apartado 5.2.1.1).
pub const TIPO_DOCUMENTO_BINARIO: u8 = 0x00;
/// Algoritmo de clave pública RSA (RFC 9580, apartado 9.1).
pub const ALGORITMO_RSA: u8 = 1;
/// Algoritmo de hash SHA2-256 (RFC 9580, apartado 9.5).
pub const HASH_SHA256: u8 = 8;
/// Algoritmo de hash SHA2-512 (RFC 9580, apartado 9.5).
pub const HASH_SHA512: u8 = 10;
/// Subpaquete de fecha de creación de la firma (RFC 9580, apartado 5.2.3.11).
const SUBPAQUETE_FECHA_DE_CREACION: u8 = 2;
/// Subpaquete de identificador de clave del emisor (RFC 9580, apartado 5.2.3.12).
const SUBPAQUETE_ID_DEL_EMISOR: u8 = 16;
/// Subpaquete de huella del emisor (RFC 9580, apartado 5.2.3.35).
const SUBPAQUETE_HUELLA_DEL_EMISOR: u8 = 33;
/// Bit que marca un subpaquete como crítico (RFC 9580, apartado 5.2.3.7).
const BIT_CRITICO: u8 = 0x80;
/// Longitud de una huella v4 en octetos (RFC 9580, apartado 5.5.4.2).
pub const LONGITUD_HUELLA_V4: usize = 20;
/// Bits máximos de un MPI: 8192, el módulo RSA mayor que admite la
/// biblioteca rsa 0.10 (`MAX_SIZE`, https://docs.rs/rsa/0.10.0/rsa/struct.PublicKey.html).
pub const BITS_MAXIMOS_DE_MPI: usize = 8192;
/// Tamaño máximo de un paquete. La firma RSA mayor admitida ocupa 1024
/// octetos (8192 bits); 8 KiB deja sitio de sobra a los subpaquetes y
/// acota lo que se acepta de la red.
pub const TAMANO_MAXIMO_DE_PAQUETE: usize = 8 * 1024;
/// Octetos de una huella v4 dentro del subpaquete: versión de la clave
/// seguida de la huella (RFC 9580, apartado 5.2.3.35).
const LONGITUD_SUBPAQUETE_HUELLA_V4: usize = 1 + LONGITUD_HUELLA_V4;
/// Inicio y final de la armadura de una clave pública (RFC 9580, apartado 6.2).
const INICIO_DE_ARMADURA: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----";
const FINAL_DE_ARMADURA: &str = "-----END PGP PUBLIC KEY BLOCK-----";
/// Prefijo de la línea de suma de control de la armadura (RFC 9580, apartado 6.1).
const PREFIJO_SUMA_DE_ARMADURA: char = '=';
/// Bits por octeto.
const BITS_POR_OCTETO: usize = 8;
/// Primer octeto de las longitudes de dos octetos y límites de las de uno
/// y de las parciales (RFC 9580, apartado 4.2.1 y apartado 5.2.3.7).
const LONGITUD_DOS_OCTETOS_DESDE: u8 = 192;
const LONGITUD_DOS_OCTETOS_HASTA: u8 = 223;
const LONGITUD_PARCIAL_HASTA: u8 = 254;
const LONGITUD_CINCO_OCTETOS: u8 = 255;
/// Desplazamiento de las longitudes de dos octetos (RFC 9580, apartado 4.2.1).
const DESPLAZAMIENTO_DOS_OCTETOS: usize = 192;
/// Bits de la cabecera de paquete (RFC 9580, apartado 4.2): siempre a uno, formato
/// OpenPGP, y máscaras de etiqueta y de tipo de longitud.
const BIT_DE_CABECERA: u8 = 0x80;
const BIT_FORMATO_OPENPGP: u8 = 0x40;
const MASCARA_ETIQUETA_OPENPGP: u8 = 0x3F;
const MASCARA_ETIQUETA_HEREDADA: u8 = 0x0F;
const DESPLAZAMIENTO_ETIQUETA_HEREDADA: u8 = 2;
const MASCARA_TIPO_DE_LONGITUD: u8 = 0x03;

/// Por qué no se acepta una firma. Los textos están en el módulo de textos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FalloDeFirma {
    /// Faltan datos: paquete, campo o MPI cortados.
    Truncada,
    /// Una longitud supera el máximo admitido.
    DemasiadoGrande,
    /// Cabecera, longitud, subpaquete o MPI con una forma no admitida.
    MalFormada,
    /// Hay datos o paquetes de más.
    DatosDeMas,
    /// No es el paquete esperado.
    PaqueteInesperado(u8),
    /// Versión distinta de 4.
    VersionNoAdmitida(u8),
    /// Tipo de firma distinto de documento binario.
    TipoNoAdmitido(u8),
    /// Algoritmo de clave pública distinto de RSA.
    AlgoritmoNoAdmitido(u8),
    /// Algoritmo de hash distinto de SHA2-256 y SHA2-512.
    HashNoAdmitido(u8),
    /// Subpaquete crítico desconocido en la parte firmada.
    SubpaqueteCriticoDesconocido(u8),
    /// La parte firmada no trae la huella del emisor, o la trae repetida.
    SinHuellaDelEmisor,
    /// La huella del emisor no es la de la clave fijada.
    EmisorDistinto,
    /// Los 16 bits izquierdos del hash no coinciden.
    PrefijoDistinto,
    /// La firma RSA no corresponde a los datos y a la clave.
    NoCoincide,
    /// La clave fijada no se puede leer.
    ClaveNoValida,
}

type Resultado<T> = Result<T, FalloDeFirma>;

/// Cursor de lectura que nunca lee fuera de sus datos.
struct Cursor<'a> {
    resto: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn nuevo(datos: &'a [u8]) -> Self {
        Self { resto: datos }
    }

    fn vacio(&self) -> bool {
        self.resto.is_empty()
    }

    fn octeto(&mut self) -> Resultado<u8> {
        let (&primero, resto) = self.resto.split_first().ok_or(FalloDeFirma::Truncada)?;
        self.resto = resto;
        Ok(primero)
    }

    fn tomar(&mut self, cuantos: usize) -> Resultado<&'a [u8]> {
        if cuantos > self.resto.len() {
            return Err(FalloDeFirma::Truncada);
        }
        let (tomados, resto) = self.resto.split_at(cuantos);
        self.resto = resto;
        Ok(tomados)
    }

    fn fijo<const N: usize>(&mut self) -> Resultado<[u8; N]> {
        self.tomar(N)?
            .try_into()
            .map_err(|_| FalloDeFirma::Truncada)
    }

    fn u16(&mut self) -> Resultado<u16> {
        self.fijo::<2>().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> Resultado<u32> {
        self.fijo::<4>().map(u32::from_be_bytes)
    }
}

/// Convierte una longitud leída a `usize`, acotada por el máximo de paquete.
fn longitud_acotada(longitud: u64) -> Resultado<usize> {
    usize::try_from(longitud)
        .ok()
        .filter(|l| *l <= TAMANO_MAXIMO_DE_PAQUETE)
        .ok_or(FalloDeFirma::DemasiadoGrande)
}

/// Lee una cabecera de paquete (RFC 9580, apartado 4.2) y devuelve la etiqueta y el
/// cuerpo. Rechaza las longitudes parciales y las indeterminadas.
fn paquete<'a>(cursor: &mut Cursor<'a>) -> Resultado<(u8, &'a [u8])> {
    let cabecera = cursor.octeto()?;
    if cabecera & BIT_DE_CABECERA == 0 {
        return Err(FalloDeFirma::MalFormada);
    }
    let (etiqueta, longitud) = if cabecera & BIT_FORMATO_OPENPGP != 0 {
        let etiqueta = cabecera & MASCARA_ETIQUETA_OPENPGP;
        let primero = cursor.octeto()?;
        let longitud = match primero {
            0..LONGITUD_DOS_OCTETOS_DESDE => u64::from(primero),
            LONGITUD_DOS_OCTETOS_DESDE..=LONGITUD_DOS_OCTETOS_HASTA => {
                let segundo = cursor.octeto()?;
                let alto = usize::from(primero - LONGITUD_DOS_OCTETOS_DESDE) << BITS_POR_OCTETO;
                (alto + usize::from(segundo) + DESPLAZAMIENTO_DOS_OCTETOS) as u64
            }
            LONGITUD_CINCO_OCTETOS => u64::from(cursor.u32()?),
            _ => return Err(FalloDeFirma::MalFormada),
        };
        (etiqueta, longitud)
    } else {
        let etiqueta = (cabecera >> DESPLAZAMIENTO_ETIQUETA_HEREDADA) & MASCARA_ETIQUETA_HEREDADA;
        let longitud = match cabecera & MASCARA_TIPO_DE_LONGITUD {
            0 => u64::from(cursor.octeto()?),
            1 => u64::from(cursor.u16()?),
            2 => u64::from(cursor.u32()?),
            _ => return Err(FalloDeFirma::MalFormada),
        };
        (etiqueta, longitud)
    };
    let cuerpo = cursor.tomar(longitud_acotada(longitud)?)?;
    Ok((etiqueta, cuerpo))
}

/// El único paquete de `datos`, que tiene que llevar `etiqueta`.
pub fn unico_paquete(datos: &[u8], etiqueta: u8) -> Resultado<&[u8]> {
    let mut cursor = Cursor::nuevo(datos);
    let (leida, cuerpo) = paquete(&mut cursor)?;
    if leida != etiqueta {
        return Err(FalloDeFirma::PaqueteInesperado(leida));
    }
    if !cursor.vacio() {
        return Err(FalloDeFirma::DatosDeMas);
    }
    Ok(cuerpo)
}

/// El primer paquete de `datos`, que tiene que llevar `etiqueta`; los
/// demás (identidades y firmas de la clave) se ignoran.
fn primer_paquete(datos: &[u8], etiqueta: u8) -> Resultado<&[u8]> {
    let mut cursor = Cursor::nuevo(datos);
    let (leida, cuerpo) = paquete(&mut cursor)?;
    if leida != etiqueta {
        return Err(FalloDeFirma::PaqueteInesperado(leida));
    }
    Ok(cuerpo)
}

/// Lee un MPI (RFC 9580, apartado 3.2): dos octetos con el número de bits y el valor
/// en orden de red, sin ceros a la izquierda.
fn mpi<'a>(cursor: &mut Cursor<'a>) -> Resultado<&'a [u8]> {
    let bits = usize::from(cursor.u16()?);
    if bits == 0 {
        return Err(FalloDeFirma::MalFormada);
    }
    if bits > BITS_MAXIMOS_DE_MPI {
        return Err(FalloDeFirma::DemasiadoGrande);
    }
    let octetos = bits.div_ceil(BITS_POR_OCTETO);
    let valor = cursor.tomar(octetos)?;
    let primero = *valor.first().ok_or(FalloDeFirma::Truncada)?;
    let bits_del_primero = (u8::BITS - primero.leading_zeros()) as usize;
    if bits_del_primero + BITS_POR_OCTETO * (octetos - 1) != bits {
        return Err(FalloDeFirma::MalFormada);
    }
    Ok(valor)
}

/// Lee la longitud de un subpaquete (RFC 9580, apartado 5.2.3.7).
fn longitud_de_subpaquete(cursor: &mut Cursor<'_>) -> Resultado<usize> {
    let primero = cursor.octeto()?;
    let longitud = match primero {
        0..LONGITUD_DOS_OCTETOS_DESDE => u64::from(primero),
        LONGITUD_DOS_OCTETOS_DESDE..=LONGITUD_PARCIAL_HASTA => {
            let segundo = cursor.octeto()?;
            let alto = usize::from(primero - LONGITUD_DOS_OCTETOS_DESDE) << BITS_POR_OCTETO;
            (alto + usize::from(segundo) + DESPLAZAMIENTO_DOS_OCTETOS) as u64
        }
        LONGITUD_CINCO_OCTETOS => u64::from(cursor.u32()?),
    };
    longitud_acotada(longitud)
}

/// Recorre un área de subpaquetes y devuelve la huella del emisor, si
/// `firmada` (la parte con hash) la exige. En la parte firmada rechaza los
/// subpaquetes críticos desconocidos (RFC 9580, apartado 5.2.3.7) y una huella
/// repetida o con otra forma.
fn subpaquetes(area: &[u8], firmada: bool) -> Resultado<Option<[u8; LONGITUD_HUELLA_V4]>> {
    let mut cursor = Cursor::nuevo(area);
    let mut huella = None;
    while !cursor.vacio() {
        let longitud = longitud_de_subpaquete(&mut cursor)?;
        let contenido = cursor.tomar(longitud)?;
        let mut dentro = Cursor::nuevo(contenido);
        let tipo_con_bit = dentro.octeto().map_err(|_| FalloDeFirma::MalFormada)?;
        let tipo = tipo_con_bit & !BIT_CRITICO;
        if !firmada {
            continue;
        }
        match tipo {
            SUBPAQUETE_HUELLA_DEL_EMISOR => {
                if huella.is_some() || dentro.resto.len() != LONGITUD_SUBPAQUETE_HUELLA_V4 {
                    return Err(FalloDeFirma::SinHuellaDelEmisor);
                }
                if dentro.octeto()? != VERSION_ADMITIDA {
                    return Err(FalloDeFirma::SinHuellaDelEmisor);
                }
                huella = Some(dentro.fijo::<LONGITUD_HUELLA_V4>()?);
            }
            SUBPAQUETE_FECHA_DE_CREACION | SUBPAQUETE_ID_DEL_EMISOR => {}
            desconocido if tipo_con_bit & BIT_CRITICO != 0 => {
                return Err(FalloDeFirma::SubpaqueteCriticoDesconocido(desconocido));
            }
            _ => {}
        }
    }
    Ok(huella)
}

/// Lo que se usa de una firma v4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmaV4<'a> {
    /// Algoritmo de hash: [`HASH_SHA256`] o [`HASH_SHA512`].
    pub hash: u8,
    /// Parte del paquete que entra en el hash: de la versión al final de
    /// los subpaquetes con hash (RFC 9580, apartado 5.2.4).
    pub parte_con_hash: &'a [u8],
    /// Huella del emisor, de la parte con hash.
    pub emisor: [u8; LONGITUD_HUELLA_V4],
    /// Los 16 bits izquierdos del hash firmado.
    pub prefijo: [u8; 2],
    /// El MPI de la firma RSA, sin su longitud.
    pub valor: &'a [u8],
}

/// Lee el cuerpo de un paquete de firma v4 (RFC 9580, apartado 5.2.3): versión,
/// tipo, algoritmos, subpaquetes con hash y sin hash, los 16 bits del hash
/// y el MPI de la firma RSA. Solo admite un documento binario firmado con
/// RSA y SHA2-256 o SHA2-512, con la huella del emisor en la parte firmada.
pub fn firma_v4(cuerpo: &[u8]) -> Resultado<FirmaV4<'_>> {
    let mut cursor = Cursor::nuevo(cuerpo);
    let version = cursor.octeto()?;
    if version != VERSION_ADMITIDA {
        return Err(FalloDeFirma::VersionNoAdmitida(version));
    }
    let tipo = cursor.octeto()?;
    if tipo != TIPO_DOCUMENTO_BINARIO {
        return Err(FalloDeFirma::TipoNoAdmitido(tipo));
    }
    let algoritmo = cursor.octeto()?;
    if algoritmo != ALGORITMO_RSA {
        return Err(FalloDeFirma::AlgoritmoNoAdmitido(algoritmo));
    }
    let hash = cursor.octeto()?;
    if hash != HASH_SHA256 && hash != HASH_SHA512 {
        return Err(FalloDeFirma::HashNoAdmitido(hash));
    }
    let longitud_con_hash = usize::from(cursor.u16()?);
    let area_con_hash = cursor.tomar(longitud_con_hash)?;
    let leidos = cuerpo.len() - cursor.resto.len();
    let parte_con_hash = cuerpo.get(..leidos).ok_or(FalloDeFirma::Truncada)?;
    let emisor = subpaquetes(area_con_hash, true)?.ok_or(FalloDeFirma::SinHuellaDelEmisor)?;
    let longitud_sin_hash = usize::from(cursor.u16()?);
    subpaquetes(cursor.tomar(longitud_sin_hash)?, false)?;
    let prefijo = cursor.fijo::<2>()?;
    let valor = mpi(&mut cursor)?;
    if !cursor.vacio() {
        return Err(FalloDeFirma::DatosDeMas);
    }
    Ok(FirmaV4 {
        hash,
        parte_con_hash,
        emisor,
        prefijo,
        valor,
    })
}

/// Módulo y exponente de una clave pública RSA v4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaveRsa {
    /// Módulo n, en orden de red.
    pub n: Vec<u8>,
    /// Exponente e, en orden de red.
    pub e: Vec<u8>,
    /// Cuerpo del paquete de clave, para calcular su huella.
    pub cuerpo: Vec<u8>,
}

/// Lee la clave pública RSA v4 (RFC 9580, apartado 5.5.2) del primer paquete de una
/// clave en formato binario.
pub fn clave_rsa(datos: &[u8]) -> Resultado<ClaveRsa> {
    let cuerpo = primer_paquete(datos, ETIQUETA_CLAVE_PUBLICA)?;
    let mut cursor = Cursor::nuevo(cuerpo);
    let version = cursor.octeto()?;
    if version != VERSION_ADMITIDA {
        return Err(FalloDeFirma::VersionNoAdmitida(version));
    }
    let _creacion = cursor.u32()?;
    let algoritmo = cursor.octeto()?;
    if algoritmo != ALGORITMO_RSA {
        return Err(FalloDeFirma::AlgoritmoNoAdmitido(algoritmo));
    }
    let n = mpi(&mut cursor)?.to_vec();
    let e = mpi(&mut cursor)?.to_vec();
    if !cursor.vacio() {
        return Err(FalloDeFirma::DatosDeMas);
    }
    Ok(ClaveRsa {
        n,
        e,
        cuerpo: cuerpo.to_vec(),
    })
}

/// Quita la armadura ASCII de una clave pública (RFC 9580, apartado 6.2): toma las
/// líneas en base64 entre la línea en blanco que cierra las cabeceras y la
/// suma de control o el final. La suma de control no se comprueba: la
/// clave es un archivo fijado del programa, no un dato de la red.
pub fn sin_armadura(texto: &str) -> Resultado<Vec<u8>> {
    let mut lineas = texto.lines().map(str::trim);
    lineas
        .by_ref()
        .find(|l| *l == INICIO_DE_ARMADURA)
        .ok_or(FalloDeFirma::ClaveNoValida)?;
    lineas
        .by_ref()
        .find(|l| l.is_empty())
        .ok_or(FalloDeFirma::ClaveNoValida)?;
    let contenido: String = lineas
        .take_while(|l| !l.starts_with(PREFIJO_SUMA_DE_ARMADURA) && *l != FINAL_DE_ARMADURA)
        .collect();
    base64::engine::general_purpose::STANDARD
        .decode(contenido)
        .map_err(|_| FalloDeFirma::ClaveNoValida)
}
