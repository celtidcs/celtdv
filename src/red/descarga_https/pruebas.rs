//! Pruebas de `descarga_https` sin red: la copia acotada.

use std::io::Cursor;

use super::*;

fn copiar(
    datos: &[u8],
    limite: u64,
    total: Option<u64>,
) -> (Result<u64, FalloDeCopia>, Vec<u8>, Vec<u64>) {
    let mut destino = Vec::new();
    let mut avances = Vec::new();
    let resultado = copiar_acotado(
        &mut Cursor::new(datos),
        &mut destino,
        limite,
        total,
        &mut |recibidos, _| avances.push(recibidos),
    );
    (resultado, destino, avances)
}

#[test]
fn justo_en_el_limite_se_copia_entero() {
    let (resultado, destino, avances) = copiar(b"abcde", 5, Some(5));
    assert!(matches!(resultado, Ok(5)));
    assert_eq!(destino, b"abcde");
    assert_eq!(avances.last(), Some(&5));
}

#[test]
fn uno_mas_que_el_limite_es_demasiado_grande() {
    let (resultado, _, _) = copiar(b"abcdef", 5, None);
    assert!(matches!(resultado, Err(FalloDeCopia::DemasiadoGrande)));
}

#[test]
fn un_total_anunciado_mayor_que_el_limite_no_se_empieza() {
    let (resultado, destino, avances) = copiar(b"abc", 5, Some(6));
    assert!(matches!(resultado, Err(FalloDeCopia::DemasiadoGrande)));
    assert_eq!(destino, Vec::<u8>::new());
    assert_eq!(avances, Vec::<u64>::new());
}

/// Escritor que siempre falla.
struct EscritorRoto;

impl Write for EscritorRoto {
    fn write(&mut self, _datos: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("disco lleno"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn un_fallo_al_escribir_se_distingue_de_uno_al_leer() {
    let resultado = copiar_acotado(
        &mut Cursor::new(b"abc"),
        &mut EscritorRoto,
        5,
        None,
        &mut |_, _| {},
    );
    assert!(matches!(resultado, Err(FalloDeCopia::Escritura(_))));
}
