//! Pruebas de la descarga con el control de su proceso: «Detener» detiene
//! siempre el proceso con el que se inició la descarga.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::*;
use crate::errores::Error;

/// Proceso simulado: cuenta cuántas veces se le pidió detener. Es `Sync`,
/// como el control real, porque se comparte en un `Arc`.
#[derive(Debug, Default)]
struct ProcesoSimulado {
    detenciones: AtomicUsize,
}

impl ProcesoSimulado {
    fn detenciones(&self) -> usize {
        self.detenciones.load(Ordering::SeqCst)
    }
}

impl Detenible for ProcesoSimulado {
    fn detener(&self) -> Resultado<()> {
        self.detenciones.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[test]
fn detener_detiene_el_proceso_con_el_que_se_inicio() {
    let mut descarga = DescargaEnCurso::default();
    let proceso = Arc::new(ProcesoSimulado::default());
    let Ok(del_hilo) = descarga.iniciar(2, Arc::clone(&proceso)) else {
        panic!("debería iniciarse");
    };
    assert!(
        Arc::ptr_eq(&del_hilo, &proceso),
        "el hilo usa el mismo control"
    );
    assert!(descarga.detener().is_ok());
    assert_eq!(proceso.detenciones(), 1, "Detener llega al proceso");
    assert_eq!(
        *descarga.estado(),
        EstadoDescarga::Deteniendo {
            actual: 1,
            total: 2
        }
    );
    // Pulsar otra vez mientras se detiene no repite nada.
    assert!(descarga.detener().is_ok());
    assert_eq!(proceso.detenciones(), 1);
}

#[test]
fn al_terminar_se_suelta_el_control_y_detener_no_lo_toca() {
    let mut descarga = DescargaEnCurso::default();
    let proceso = Arc::new(ProcesoSimulado::default());
    assert!(descarga.iniciar(1, Arc::clone(&proceso)).is_ok());
    assert!(descarga.terminar(FinDescarga::Completada));
    assert_eq!(Arc::strong_count(&proceso), 1, "el control se soltó");
    assert!(descarga.detener().is_ok());
    assert_eq!(proceso.detenciones(), 0);
    assert_eq!(*descarga.estado(), EstadoDescarga::Completado);
}

#[test]
fn la_siguiente_descarga_se_detiene_con_su_propio_control() {
    let mut descarga = DescargaEnCurso::default();
    let primero = Arc::new(ProcesoSimulado::default());
    let segundo = Arc::new(ProcesoSimulado::default());
    assert!(descarga.iniciar(1, Arc::clone(&primero)).is_ok());
    assert!(descarga.terminar(FinDescarga::Cancelada));
    assert!(descarga.iniciar(1, Arc::clone(&segundo)).is_ok());
    assert!(descarga.detener().is_ok());
    assert_eq!(primero.detenciones(), 0);
    assert_eq!(segundo.detenciones(), 1);
}

#[test]
fn con_una_en_curso_no_se_inicia_otra_ni_se_cambia_el_control() {
    let mut descarga = DescargaEnCurso::default();
    let vigente = Arc::new(ProcesoSimulado::default());
    let otro = Arc::new(ProcesoSimulado::default());
    assert!(descarga.iniciar(1, Arc::clone(&vigente)).is_ok());
    assert!(matches!(
        descarga.iniciar(1, Arc::clone(&otro)),
        Err(Error::DescargaEnCurso)
    ));
    assert_eq!(
        Arc::strong_count(&otro),
        1,
        "el control rechazado no se guarda"
    );
    assert!(descarga.detener().is_ok());
    assert_eq!(vigente.detenciones(), 1);
    assert_eq!(otro.detenciones(), 0);
}

#[test]
fn sin_descarga_detener_no_hace_nada() {
    let mut descarga = DescargaEnCurso::<ProcesoSimulado>::default();
    assert!(descarga.detener().is_ok());
    assert_eq!(*descarga.estado(), EstadoDescarga::Inactivo);
    assert!(!descarga.en_curso() && !descarga.se_puede_detener());
    assert!(descarga.rechazar(Error::NadaQueDescargar));
    assert_eq!(
        *descarga.estado(),
        EstadoDescarga::Fallido(Error::NadaQueDescargar.into())
    );
}

#[test]
fn avanzar_y_terminar_siguen_las_reglas_del_estado() {
    let mut descarga = DescargaEnCurso::default();
    assert!(descarga
        .iniciar(3, Arc::new(ProcesoSimulado::default()))
        .is_ok());
    assert!(descarga.avanzar(3));
    assert!(!descarga.avanzar(4));
    assert!(descarga.se_puede_detener());
    assert!(descarga.terminar(FinDescarga::Fallida(Error::Cancelada.into())));
    assert!(!descarga.terminar(FinDescarga::Completada));
    assert_eq!(
        *descarga.estado(),
        EstadoDescarga::Fallido(Error::Cancelada.into())
    );
}
