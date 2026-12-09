//! Pruebas de `firma` y de su lector, con datos reales fijados:
//! - `SHA2-256SUMS` y `SHA2-256SUMS.sig` de yt-dlp 2026.12.06
//!   (https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.06), sha256
//!   5c1fd3cea8ab22020eda0e5abc37167c7fe9a9c5c671be4eec066febf72bdb0f y
//!   28bb7b006735fead022ce8176ff255d6f76c994ab2e7b2d66dc87eb96faa45a3;
//!   `gpg --verify` la da por buena con la clave de yt-dlp.
//! - Una clave RSA 3072 ajena, creada solo para estas pruebas, y su firma
//!   SHA2-256 de la misma lista.

use sha1::{Digest as _, Sha1};

use super::lector::{self, FalloDeFirma, BITS_MAXIMOS_DE_MPI, TAMANO_MAXIMO_DE_PAQUETE};
use super::*;

const LISTA_EN_EL_REPOSITORIO: &[u8] =
    include_bytes!("../../../tests/datos/firma/yt-dlp-2026.12.06-SHA2-256SUMS");
const FIRMA: &[u8] =
    include_bytes!("../../../tests/datos/firma/yt-dlp-2026.12.06-SHA2-256SUMS.sig");
const CLAVE_AJENA: &str = include_str!("../../../tests/datos/firma/clave-ajena.asc");
const FIRMA_AJENA: &[u8] = include_bytes!("../../../tests/datos/firma/ajena-SHA2-256SUMS.sig");
/// Huella v4 de la clave ajena, según `gpg --list-keys`.
const HUELLA_AJENA: [u8; LONGITUD_HUELLA_V4] = [
    0x19, 0xDD, 0xF0, 0x45, 0x29, 0x11, 0x03, 0x46, 0xC5, 0x1F, 0xE4, 0x61, 0x76, 0xED, 0x61, 0x4D,
    0x76, 0x9C, 0x9B, 0x37,
];

/// La lista fijada tal como se firmó, con finales de línea LF: un clon de
/// git en Windows con `core.autocrlf` puede habérselos cambiado a CRLF.
fn lista() -> Vec<u8> {
    let mut lf = Vec::with_capacity(LISTA_EN_EL_REPOSITORIO.len());
    let mut octetos = LISTA_EN_EL_REPOSITORIO.iter().peekable();
    while let Some(&octeto) = octetos.next() {
        if octeto == b'\r' && octetos.peek() == Some(&&b'\n') {
            continue;
        }
        lf.push(octeto);
    }
    lf
}

/// Octetos de la cabecera del paquete de firma fijado (formato heredado,
/// longitud de dos octetos).
const CABECERA: usize = 3;
/// Posiciones dentro del cuerpo de la firma de yt-dlp, medidas en el
/// archivo fijado (RFC 9580, apartado 5.2.3).
const POS_VERSION: usize = 0;
const POS_TIPO: usize = 1;
const POS_ALGORITMO: usize = 2;
const POS_HASH: usize = 3;
const POS_LONGITUD_CON_HASH: usize = 4;
/// Tipo del subpaquete de huella del emisor y primer octeto de la huella.
const POS_TIPO_SUBPAQUETE_HUELLA: usize = 7;
const POS_HUELLA_DEL_EMISOR: usize = 9;
/// Tipo del subpaquete de fecha de creación.
const POS_TIPO_SUBPAQUETE_FECHA: usize = 30;
const POS_PREFIJO: usize = 47;
const POS_BITS_DEL_MPI: usize = 49;
const POS_VALOR_DEL_MPI: usize = 51;

fn clave_de_yt_dlp() -> ClaveRsa {
    let Ok(clave) = lector::sin_armadura(CLAVE_DE_YT_DLP).and_then(|b| lector::clave_rsa(&b))
    else {
        panic!("la clave de yt-dlp se tiene que poder leer");
    };
    clave
}

fn clave_ajena() -> ClaveRsa {
    let Ok(clave) = lector::sin_armadura(CLAVE_AJENA).and_then(|b| lector::clave_rsa(&b)) else {
        panic!("la clave ajena se tiene que poder leer");
    };
    clave
}

fn verificar_yt_dlp(lista: &[u8], firma: &[u8]) -> Result<(), FalloDeFirma> {
    verificar(clave_de_yt_dlp(), lista, firma, &HUELLA_DE_YT_DLP)
}

/// Cuerpo del paquete de firma fijado.
fn cuerpo() -> Vec<u8> {
    FIRMA
        .get(CABECERA..)
        .map(<[u8]>::to_vec)
        .unwrap_or_default()
}

/// Paquete de firma en formato OpenPGP con longitud de cinco octetos
/// (RFC 9580, apartado 4.2.1).
fn empaquetar(cuerpo: &[u8]) -> Vec<u8> {
    let Ok(longitud) = u32::try_from(cuerpo.len()) else {
        panic!("cuerpo demasiado largo");
    };
    let mut paquete = vec![0xC0 | lector::ETIQUETA_FIRMA, 0xFF];
    paquete.extend_from_slice(&longitud.to_be_bytes());
    paquete.extend_from_slice(cuerpo);
    paquete
}

/// La firma fijada con el octeto `posicion` de su cuerpo cambiado.
fn con_octeto(posicion: usize, valor: u8) -> Vec<u8> {
    let mut c = cuerpo();
    let Some(octeto) = c.get_mut(posicion) else {
        panic!("posición fuera del cuerpo");
    };
    *octeto = valor;
    empaquetar(&c)
}

fn con_bit_cambiado(datos: &[u8], posicion: usize) -> Vec<u8> {
    let mut copia = datos.to_vec();
    if let Some(octeto) = copia.get_mut(posicion) {
        *octeto ^= 1;
    }
    copia
}

#[test]
fn la_firma_real_de_yt_dlp_es_valida() {
    assert_eq!(verificar_yt_dlp(&lista(), FIRMA), Ok(()));
    assert_eq!(
        FirmasOficiales.verificar(
            &ClaveFijada {
                armadura: CLAVE_DE_YT_DLP,
                huella: HUELLA_DE_YT_DLP
            },
            &lista(),
            FIRMA
        ),
        Ok(())
    );
}

#[test]
fn el_reempaquetado_de_la_firma_real_sigue_siendo_valido() {
    // Control de las pruebas que cambian el cuerpo: sin cambios, vale.
    assert_eq!(verificar_yt_dlp(&lista(), &empaquetar(&cuerpo())), Ok(()));
}

#[test]
fn la_huella_fijada_es_la_de_la_clave_incluida() {
    // RFC 9580, apartado 5.5.4.2: SHA-1 de 0x99, la longitud en dos octetos y el
    // cuerpo del paquete de clave pública.
    let clave = clave_de_yt_dlp();
    let Ok(longitud) = u16::try_from(clave.cuerpo.len()) else {
        panic!("clave demasiado larga");
    };
    let mut hash = Sha1::new();
    hash.update([0x99]);
    hash.update(longitud.to_be_bytes());
    hash.update(&clave.cuerpo);
    assert_eq!(hash.finalize().as_slice(), HUELLA_DE_YT_DLP.as_slice());
}

#[test]
fn una_firma_con_un_solo_bit_cambiado_no_vale() {
    let ultimo = FIRMA.len() - 1;
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_bit_cambiado(FIRMA, ultimo)),
        Err(FalloDeFirma::NoCoincide)
    );
    assert_eq!(
        verificar_yt_dlp(
            &lista(),
            &con_bit_cambiado(FIRMA, CABECERA + POS_VALOR_DEL_MPI + 1)
        ),
        Err(FalloDeFirma::NoCoincide)
    );
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_bit_cambiado(FIRMA, CABECERA + POS_PREFIJO)),
        Err(FalloDeFirma::PrefijoDistinto)
    );
}

#[test]
fn ningun_bit_cambiado_provoca_un_panico() {
    for posicion in 0..FIRMA.len() {
        let _ = verificar_yt_dlp(&lista(), &con_bit_cambiado(FIRMA, posicion));
    }
}

#[test]
fn un_archivo_cambiado_no_vale() {
    for posicion in [0, lista().len() / 2, lista().len() - 1] {
        let resultado = verificar_yt_dlp(&con_bit_cambiado(&lista(), posicion), FIRMA);
        assert!(
            matches!(
                resultado,
                Err(FalloDeFirma::PrefijoDistinto | FalloDeFirma::NoCoincide)
            ),
            "{resultado:?}"
        );
    }
    let mut con_una_linea_mas = lista();
    con_una_linea_mas.extend_from_slice(b"0000  otro\n");
    assert!(verificar_yt_dlp(&con_una_linea_mas, FIRMA).is_err());
}

#[test]
fn la_firma_de_una_clave_ajena_no_vale() {
    assert_eq!(
        verificar_yt_dlp(&lista(), FIRMA_AJENA),
        Err(FalloDeFirma::EmisorDistinto)
    );
}

#[test]
fn una_clave_ajena_no_valida_la_firma_de_yt_dlp() {
    // La huella pedida es la de yt-dlp, pero la operación RSA se hace con
    // otra clave: no basta con que coincidan la huella y el prefijo.
    assert_eq!(
        verificar(clave_ajena(), &lista(), FIRMA, &HUELLA_DE_YT_DLP),
        Err(FalloDeFirma::NoCoincide)
    );
}

#[test]
fn una_firma_sha256_de_su_propia_clave_es_valida() {
    // Control del camino SHA2-256 con la clave ajena y su propia firma.
    assert_eq!(
        verificar(clave_ajena(), &lista(), FIRMA_AJENA, &HUELLA_AJENA),
        Ok(())
    );
}

#[test]
fn las_versiones_3_y_5_no_se_admiten() {
    for version in [3, 5, 6] {
        assert_eq!(
            verificar_yt_dlp(&lista(), &con_octeto(POS_VERSION, version)),
            Err(FalloDeFirma::VersionNoAdmitida(version))
        );
    }
}

#[test]
fn otros_tipos_y_algoritmos_no_se_admiten() {
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_octeto(POS_TIPO, 0x01)),
        Err(FalloDeFirma::TipoNoAdmitido(0x01))
    );
    // 17 DSA, 19 ECDSA, 22 EdDSA heredado, 27 Ed25519 (RFC 9580, apartado 9.1).
    for algoritmo in [17, 19, 22, 27] {
        assert_eq!(
            verificar_yt_dlp(&lista(), &con_octeto(POS_ALGORITMO, algoritmo)),
            Err(FalloDeFirma::AlgoritmoNoAdmitido(algoritmo))
        );
    }
    // 1 MD5, 2 SHA-1, 3 RIPEMD-160, 9 SHA2-384, 11 SHA2-224 (RFC 9580, apartado 9.5).
    for hash in [1, 2, 3, 9, 11] {
        assert_eq!(
            verificar_yt_dlp(&lista(), &con_octeto(POS_HASH, hash)),
            Err(FalloDeFirma::HashNoAdmitido(hash))
        );
    }
}

#[test]
fn la_firma_truncada_en_cualquier_punto_no_vale() {
    for longitud in 0..FIRMA.len() {
        let Some(truncada) = FIRMA.get(..longitud) else {
            panic!("longitud dentro de la firma");
        };
        assert!(
            verificar_yt_dlp(&lista(), truncada).is_err(),
            "truncada a {longitud}"
        );
    }
}

#[test]
fn longitudes_mayores_que_el_bufer_no_valen() {
    // Paquete que anuncia un octeto más de los que trae.
    let mut paquete = empaquetar(&cuerpo());
    paquete.pop();
    assert_eq!(
        lector::unico_paquete(&paquete, lector::ETIQUETA_FIRMA),
        Err(FalloDeFirma::Truncada)
    );
    // Subpaquetes con hash que dicen ocupar más que el cuerpo.
    let mut c = cuerpo();
    if let Some(alto) = c.get_mut(POS_LONGITUD_CON_HASH) {
        *alto = 0xFF;
    }
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::Truncada)
    );
    // MPI con más bits de los que trae.
    let bits = u16::try_from(BITS_MAXIMOS_DE_MPI).unwrap_or(u16::MAX);
    let mut c = cuerpo();
    c.splice(POS_BITS_DEL_MPI..POS_BITS_DEL_MPI + 2, bits.to_be_bytes());
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::Truncada)
    );
}

#[test]
fn longitudes_mayores_que_los_limites_no_valen() {
    // Paquete mayor que el máximo admitido.
    let mut grande = cuerpo();
    grande.resize(TAMANO_MAXIMO_DE_PAQUETE + 1, 0);
    assert_eq!(
        lector::unico_paquete(&empaquetar(&grande), lector::ETIQUETA_FIRMA),
        Err(FalloDeFirma::DemasiadoGrande)
    );
    // MPI de más bits que el máximo.
    let mut c = cuerpo();
    c.splice(POS_BITS_DEL_MPI..POS_BITS_DEL_MPI + 2, [0xFF, 0xFF]);
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::DemasiadoGrande)
    );
}

#[test]
fn un_mpi_con_ceros_a_la_izquierda_o_bits_mal_contados_no_vale() {
    let mut c = cuerpo();
    // La firma real tiene 4093 bits; anunciar 4094 no cuadra con el valor.
    c.splice(
        POS_BITS_DEL_MPI..POS_BITS_DEL_MPI + 2,
        4094u16.to_be_bytes(),
    );
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::MalFormada)
    );
    let mut c = cuerpo();
    c.splice(POS_BITS_DEL_MPI..POS_BITS_DEL_MPI + 2, [0, 0]);
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::MalFormada)
    );
}

#[test]
fn la_huella_del_emisor_que_no_coincide_no_vale() {
    let huella = cuerpo()
        .get(POS_HUELLA_DEL_EMISOR)
        .copied()
        .unwrap_or_default();
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_octeto(POS_HUELLA_DEL_EMISOR, huella ^ 1)),
        Err(FalloDeFirma::EmisorDistinto)
    );
}

#[test]
fn sin_huella_del_emisor_en_la_parte_firmada_no_vale() {
    // Tipo 99 sin el bit crítico: subpaquete desconocido que se ignora, así
    // que la parte firmada se queda sin huella del emisor.
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_octeto(POS_TIPO_SUBPAQUETE_HUELLA, 99)),
        Err(FalloDeFirma::SinHuellaDelEmisor)
    );
}

#[test]
fn un_subpaquete_critico_desconocido_no_vale() {
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_octeto(POS_TIPO_SUBPAQUETE_FECHA, 0x80 | 99)),
        Err(FalloDeFirma::SubpaqueteCriticoDesconocido(99))
    );
}

#[test]
fn datos_de_mas_o_paquete_equivocado_no_valen() {
    let mut con_cola = FIRMA.to_vec();
    con_cola.push(0);
    assert_eq!(
        verificar_yt_dlp(&lista(), &con_cola),
        Err(FalloDeFirma::DatosDeMas)
    );
    let Ok(clave) = lector::sin_armadura(CLAVE_DE_YT_DLP) else {
        panic!("armadura válida");
    };
    assert!(matches!(
        verificar_yt_dlp(&lista(), &clave),
        Err(FalloDeFirma::PaqueteInesperado(
            lector::ETIQUETA_CLAVE_PUBLICA
        ))
    ));
    assert_eq!(verificar_yt_dlp(&lista(), &[]), Err(FalloDeFirma::Truncada));
}

#[test]
fn las_longitudes_parciales_no_se_admiten() {
    // RFC 9580, apartado 4.2.1.4: 224 a 254 son longitudes parciales.
    let mut paquete = vec![0xC0 | lector::ETIQUETA_FIRMA, 224];
    paquete.extend_from_slice(&cuerpo());
    assert_eq!(
        lector::unico_paquete(&paquete, lector::ETIQUETA_FIRMA),
        Err(FalloDeFirma::MalFormada)
    );
}

#[test]
fn una_armadura_sin_inicio_no_es_una_clave() {
    // La clave real con una cabecera en lugar de la línea de inicio: todo
    // lo demás está, pero sin la línea de inicio no se acepta.
    let sin_inicio = CLAVE_DE_YT_DLP.replacen(
        "-----BEGIN PGP PUBLIC KEY BLOCK-----",
        "Comment: sin inicio",
        1,
    );
    assert_ne!(sin_inicio, CLAVE_DE_YT_DLP);
    assert_eq!(
        lector::sin_armadura(&sin_inicio),
        Err(FalloDeFirma::ClaveNoValida)
    );
    assert_eq!(
        lector::sin_armadura("no es una clave"),
        Err(FalloDeFirma::ClaveNoValida)
    );
}

#[test]
fn solo_yt_dlp_exige_firma() {
    assert!(clave_exigida(Componente::YtDlp).is_some());
    assert!(clave_exigida(Componente::Ffmpeg).is_none());
    assert!(clave_exigida(Componente::Deno).is_none());
}

/// Subpaquete de huella del emisor completo: su octeto de longitud, el
/// tipo, la versión y la huella (1 + 1 + 1 + 20 octetos).
const LONGITUD_DEL_SUBPAQUETE_HUELLA_ENTERO: usize = 1 + 1 + 1 + LONGITUD_HUELLA_V4;

#[test]
fn una_huella_del_emisor_repetida_en_la_parte_firmada_no_vale() {
    let original = cuerpo();
    let inicio = POS_TIPO_SUBPAQUETE_HUELLA - 1;
    let fin = inicio + LONGITUD_DEL_SUBPAQUETE_HUELLA_ENTERO;
    let Some(subpaquete) = original.get(inicio..fin) else {
        panic!("subpaquete de huella fuera del cuerpo");
    };
    let mut c = original[..fin].to_vec();
    c.extend_from_slice(subpaquete);
    c.extend_from_slice(&original[fin..]);
    let longitud = u16::from_be_bytes([
        original[POS_LONGITUD_CON_HASH],
        original[POS_LONGITUD_CON_HASH + 1],
    ]);
    let Ok(sumada) = u16::try_from(usize::from(longitud) + LONGITUD_DEL_SUBPAQUETE_HUELLA_ENTERO)
    else {
        panic!("longitud de la parte firmada");
    };
    c[POS_LONGITUD_CON_HASH..POS_LONGITUD_CON_HASH + 2].copy_from_slice(&sumada.to_be_bytes());
    // Se rechaza al leer, antes de comprobar la firma: con la huella repetida
    // aceptada, el fallo sería otro (la firma RSA ya no cuadra).
    assert_eq!(
        verificar_yt_dlp(&lista(), &empaquetar(&c)),
        Err(FalloDeFirma::SinHuellaDelEmisor)
    );
}
