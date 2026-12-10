//! Pruebas de `componentes`.

use super::*;

/// La tabla cubre `Componente::TODOS`, en su orden, y cada plataforma de
/// cada componente tiene al menos un binario.
#[test]
fn la_tabla_cubre_todos_los_componentes_y_plataformas() {
    assert_eq!(DESCRIPTORES.len(), Componente::TODOS.len());
    for componente in Componente::TODOS {
        let descriptor = componente.descriptor();
        assert_eq!(descriptor.componente, componente);
        for plataforma in [Plataforma::Windows, Plataforma::Linux] {
            let fila = descriptor.en(plataforma);
            assert_eq!(fila.plataforma, plataforma);
            assert!(
                !fila.binarios.is_empty(),
                "{componente:?} en {plataforma:?}"
            );
        }
    }
}

#[test]
fn los_identificadores_y_las_claves_de_configuracion_no_se_repiten() {
    for (i, a) in DESCRIPTORES.iter().enumerate() {
        for b in &DESCRIPTORES[i + 1..] {
            assert_ne!(a.identificador, b.identificador);
            assert_ne!(a.clave_de_configuracion, b.clave_de_configuracion);
        }
    }
}

#[test]
fn solo_yt_dlp_exige_firma() {
    let firmados: Vec<Componente> = DESCRIPTORES
        .iter()
        .filter(|d| d.clave_exigida.is_some())
        .map(|d| d.componente)
        .collect();
    assert_eq!(firmados, vec![Componente::YtDlp]);
}
