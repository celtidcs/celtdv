//! Pruebas de `decision`.

use super::*;

/// Un día en segundos.
const DIA: u64 = 86_400;
/// Instante de referencia: 2026-12-06 00:00:00 UTC.
const AHORA: u64 = 1_796_515_200;

#[test]
fn sin_instalar_siempre_se_comprueba() {
    assert!(toca_comprobar(
        false,
        Some(AHORA),
        AHORA,
        DIA,
        ModoDeComprobacion::Automatica
    ));
}

#[test]
fn dentro_del_intervalo_no_se_comprueba() {
    assert!(!toca_comprobar(
        true,
        Some(AHORA - DIA + 1),
        AHORA,
        DIA,
        ModoDeComprobacion::Automatica
    ));
}

#[test]
fn cumplido_el_intervalo_se_comprueba() {
    assert!(toca_comprobar(
        true,
        Some(AHORA - DIA),
        AHORA,
        DIA,
        ModoDeComprobacion::Automatica
    ));
    assert!(toca_comprobar(
        true,
        None,
        AHORA,
        DIA,
        ModoDeComprobacion::Automatica
    ));
}

#[test]
fn forzar_ignora_el_intervalo() {
    assert!(toca_comprobar(
        true,
        Some(AHORA),
        AHORA,
        30 * DIA,
        ModoDeComprobacion::Forzada
    ));
}

#[test]
fn reloj_hacia_atras_obliga_a_comprobar() {
    assert!(toca_comprobar(
        true,
        Some(AHORA + DIA),
        AHORA,
        DIA,
        ModoDeComprobacion::Automatica
    ));
}

#[test]
fn solo_se_actualiza_a_una_version_posterior() {
    assert!(hay_que_actualizar(None, "2026.12.06", H1));
    assert!(hay_que_actualizar(
        Some(("2026.11.30", Some(H1))),
        "2026.12.06",
        H1
    ));
    assert!(!hay_que_actualizar(
        Some(("2026.12.06", Some(H1))),
        "2026.12.06",
        H1
    ));
    assert!(!hay_que_actualizar(
        Some(("2026.12.06", Some(H1))),
        "2026.11.30",
        H2
    ));
    assert!(hay_que_actualizar(
        Some(("2026.12.06", Some(H1))),
        "2026.12.06.1",
        H1
    ));
}

#[test]
fn las_cifras_se_comparan_como_numeros() {
    assert_eq!(comparar_versiones("v2.9.10", "v2.9.8"), Ordering::Greater);
    assert_eq!(
        comparar_versiones("autobuild-2026-12-05-12-43", "autobuild-2026-12-04-12-45"),
        Ordering::Greater
    );
    assert_eq!(comparar_versiones("v2.9.8", "v2.9.8"), Ordering::Equal);
}

/// Dos huellas sha256 cualesquiera, distintas.
const H1: &str = "ac8abef21e2c2a6a341cff7969b05497aad40390b22beb5ab1bd1cdcf8792df5";
const H2: &str = "babeaad74de6d6457ea026b3934fff8de57e0d65a353d93895957af07c427046";

#[test]
fn la_misma_etiqueta_con_otra_huella_se_actualiza() {
    assert!(hay_que_actualizar(Some(("latest", Some(H1))), "latest", H2));
    assert!(hay_que_actualizar(Some(("latest", None)), "latest", H2));
    assert!(!hay_que_actualizar(
        Some(("latest", Some(H2))),
        "latest",
        H2
    ));
}

#[test]
fn una_version_anterior_no_se_instala_aunque_cambie_la_huella() {
    assert!(!hay_que_actualizar(
        Some(("2026.12.06", Some(H1))),
        "2026.11.30",
        H2
    ));
}

#[test]
fn con_lista_firmada_solo_vale_una_version_estrictamente_posterior() {
    assert!(es_posterior(None, "2026.12.06"));
    assert!(es_posterior(Some("2026.11.30"), "2026.12.06"));
    assert!(es_posterior(Some("2026.12.06"), "2026.12.06.1"));
    assert!(!es_posterior(Some("2026.12.06"), "2026.12.06"));
    assert!(!es_posterior(Some("2026.12.06"), "2026.11.30"));
}

#[test]
fn la_version_del_binario_tiene_que_ser_la_etiqueta_pedida() {
    assert!(version_coincide("2026.12.06\n", "2026.12.06"));
    assert!(version_coincide("  2026.12.06\r\n", "2026.12.06"));
    assert!(!version_coincide("2026.11.30\n", "2026.12.06"));
    assert!(!version_coincide("2026.12.06.1\n", "2026.12.06"));
    assert!(!version_coincide("", "2026.12.06"));
}

/// Estado de un componente instalado con `version` y `huella`.
fn instalado(version: &str, huella: &str, archivo: Option<&str>) -> EstadoComponente {
    EstadoComponente {
        version: Some(version.into()),
        sha256: Some(huella.into()),
        ultima_comprobacion: Some(AHORA - DIA),
        archivo: archivo.map(String::from),
    }
}

fn disponible<'a>(etiqueta: &'a str, huella: &'a str) -> Disponible<'a> {
    Disponible {
        etiqueta,
        archivo: "paquete.zip",
        huella,
    }
}

#[test]
fn firmada_con_la_misma_etiqueta_y_otra_huella_no_se_reinstala() {
    let estado = instalado("2026.12.06", "aaa", Some("paquete.zip"));
    let accion = accion(&estado, true, disponible("2026.12.06", "bbb"), true, AHORA);
    let Accion::AlDia(al_dia) = accion else {
        panic!("no se reinstala: {accion:?}");
    };
    assert_eq!(al_dia.sha256.as_deref(), Some("aaa"));
    assert_eq!(al_dia.ultima_comprobacion, Some(AHORA));
}

#[test]
fn sin_firmar_con_la_misma_etiqueta_y_otra_huella_se_reinstala() {
    let estado = instalado("latest", "aaa", Some("viejo.zip"));
    let accion = accion(&estado, true, disponible("latest", "bbb"), false, AHORA);
    assert_eq!(
        accion,
        Accion::Instalar(EstadoComponente {
            version: Some("latest".into()),
            sha256: Some("bbb".into()),
            ultima_comprobacion: Some(AHORA),
            archivo: Some("paquete.zip".into()),
        })
    );
}

#[test]
fn el_mismo_archivo_completa_el_nombre_que_faltaba() {
    let estado = instalado("v2.9.9", "aaa", None);
    let accion = accion(&estado, true, disponible("v2.9.9", "aaa"), false, AHORA);
    let Accion::AlDia(al_dia) = accion else {
        panic!("al día: {accion:?}");
    };
    assert_eq!(al_dia.archivo.as_deref(), Some("paquete.zip"));
}

#[test]
fn una_version_anterior_nunca_se_instala_y_no_cambia_el_archivo() {
    for firmada in [true, false] {
        let estado = instalado("v2.9.9", "aaa", Some("instalado.zip"));
        let accion = accion(&estado, true, disponible("v2.9.8", "bbb"), firmada, AHORA);
        let Accion::AlDia(al_dia) = accion else {
            panic!("no se vuelve atrás: {accion:?}");
        };
        assert_eq!(al_dia.archivo.as_deref(), Some("instalado.zip"));
        assert_eq!(al_dia.version.as_deref(), Some("v2.9.9"));
    }
}

#[test]
fn sin_instalar_siempre_se_instala_aunque_el_estado_diga_una_version() {
    let estado = instalado("2026.12.06", "aaa", Some("paquete.zip"));
    assert!(matches!(
        accion(&estado, false, disponible("2026.12.06", "aaa"), true, AHORA),
        Accion::Instalar(_)
    ));
}
