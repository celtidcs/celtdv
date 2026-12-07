//! Pruebas de las transiciones del estado de la descarga.

use super::*;

fn en_estado(estado: EstadoDescarga) -> Descarga {
    Descarga { estado }
}

fn terminados() -> [EstadoDescarga; 4] {
    [
        EstadoDescarga::Inactivo,
        EstadoDescarga::Completado,
        EstadoDescarga::Cancelada,
        EstadoDescarga::Fallido("x".into()),
    ]
}

#[test]
fn empieza_inactivo() {
    let d = Descarga::default();
    assert_eq!(d.estado(), &EstadoDescarga::Inactivo);
    assert!(!d.en_curso());
    assert!(!d.se_puede_detener());
}

#[test]
fn inactivo_descargando_completado() {
    let mut d = Descarga::default();
    assert!(d.iniciar(1).is_ok());
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Descargando {
            actual: 1,
            total: 1
        }
    );
    assert!(d.en_curso() && d.se_puede_detener());
    assert!(d.terminar(FinDescarga::Completada));
    assert_eq!(d.estado(), &EstadoDescarga::Completado);
    assert!(!d.en_curso());
}

#[test]
fn descargando_a_fallido() {
    let mut d = Descarga::default();
    assert!(d.iniciar(2).is_ok());
    assert!(d.terminar(FinDescarga::Fallida("sin red".into())));
    assert_eq!(d.estado(), &EstadoDescarga::Fallido("sin red".into()));
}

#[test]
fn detener_descargando_pasa_por_deteniendo_y_acaba_cancelada() {
    let mut d = Descarga::default();
    assert!(d.iniciar(3).is_ok());
    assert!(d.avanzar(2));
    assert!(d.pedir_detener());
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Deteniendo {
            actual: 2,
            total: 3
        }
    );
    assert!(d.en_curso());
    assert!(!d.se_puede_detener(), "un segundo «Detener» no hace nada");
    assert!(!d.pedir_detener());
    assert!(d.terminar(FinDescarga::Cancelada));
    assert_eq!(d.estado(), &EstadoDescarga::Cancelada);
}

#[test]
fn detener_sin_descarga_en_curso_no_hace_nada() {
    for estado in terminados() {
        let mut d = en_estado(estado.clone());
        assert!(!d.pedir_detener(), "{estado:?}");
        assert_eq!(d.estado(), &estado);
    }
}

#[test]
fn nueva_descarga_despues_de_cancelar_o_terminar() {
    for estado in terminados() {
        let mut d = en_estado(estado.clone());
        assert!(d.iniciar(1).is_ok(), "{estado:?}");
        assert!(d.en_curso());
    }
}

#[test]
fn no_se_inicia_con_una_en_curso() {
    for estado in [
        EstadoDescarga::Descargando {
            actual: 1,
            total: 2,
        },
        EstadoDescarga::Deteniendo {
            actual: 1,
            total: 2,
        },
    ] {
        let mut d = en_estado(estado.clone());
        assert!(matches!(d.iniciar(1), Err(Error::DescargaEnCurso)));
        assert_eq!(d.estado(), &estado);
    }
}

#[test]
fn no_se_inicia_sin_videos() {
    let mut d = Descarga::default();
    assert!(matches!(d.iniciar(0), Err(Error::NadaQueDescargar)));
    assert_eq!(d.estado(), &EstadoDescarga::Inactivo);
}

#[test]
fn avanzar_respeta_los_limites() {
    let mut d = Descarga::default();
    assert!(!d.avanzar(1), "sin descarga no se avanza");
    assert!(d.iniciar(2).is_ok());
    assert!(!d.avanzar(0));
    assert!(!d.avanzar(3));
    assert!(d.avanzar(2));
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Descargando {
            actual: 2,
            total: 2
        }
    );
}

#[test]
fn un_final_sin_descarga_en_curso_se_ignora() {
    for estado in terminados() {
        let mut d = en_estado(estado.clone());
        assert!(!d.terminar(FinDescarga::Completada));
        assert_eq!(d.estado(), &estado);
    }
}

#[test]
fn rechazar_solo_sin_descarga_en_curso() {
    let mut d = Descarga::default();
    assert!(d.rechazar("carpeta".into()));
    assert_eq!(d.estado(), &EstadoDescarga::Fallido("carpeta".into()));
    assert!(d.iniciar(1).is_ok());
    assert!(!d.rechazar("otra".into()));
    assert!(d.en_curso());
}

#[test]
fn final_de_una_lista() {
    let texto = |n: usize, t: usize| format!("{n}/{t}");
    assert_eq!(fin_de_lista(3, 0, None, texto), FinDescarga::Completada);
    assert_eq!(
        fin_de_lista(1, 1, Some("e".into()), texto),
        FinDescarga::Fallida("e".into())
    );
    assert_eq!(
        fin_de_lista(3, 2, Some("e".into()), texto),
        FinDescarga::Fallida("2/3".into())
    );
}

/// Proceso simulado: cuenta cuántas veces se le pidió detener.
#[derive(Default)]
struct ProcesoSimulado {
    detenciones: std::cell::Cell<usize>,
    falla: bool,
}

impl Detenible for ProcesoSimulado {
    fn detener(&self) -> Resultado<()> {
        self.detenciones.set(self.detenciones.get() + 1);
        if self.falla {
            return Err(Error::LanzarProceso {
                programa: "taskkill".into(),
                origen: std::io::Error::from(std::io::ErrorKind::NotFound),
            });
        }
        Ok(())
    }
}

#[test]
fn detener_descargando_detiene_el_proceso_una_vez() {
    let proceso = ProcesoSimulado::default();
    let mut d = en_estado(EstadoDescarga::Descargando {
        actual: 2,
        total: 3,
    });
    assert!(d.detener(Some(&proceso)).is_ok());
    assert_eq!(proceso.detenciones.get(), 1);
    assert_eq!(
        *d.estado(),
        EstadoDescarga::Deteniendo {
            actual: 2,
            total: 3
        }
    );
    // Pulsar otra vez mientras se detiene no repite nada.
    assert!(d.detener(Some(&proceso)).is_ok());
    assert_eq!(proceso.detenciones.get(), 1);
}

#[test]
fn detener_sin_descarga_no_toca_el_proceso() {
    for estado in terminados() {
        let proceso = ProcesoSimulado::default();
        let mut d = en_estado(estado.clone());
        assert!(d.detener(Some(&proceso)).is_ok());
        assert_eq!(proceso.detenciones.get(), 0);
        assert_eq!(*d.estado(), estado);
    }
}

#[test]
fn un_fallo_al_detener_se_devuelve_y_queda_deteniendo() {
    let proceso = ProcesoSimulado {
        falla: true,
        ..ProcesoSimulado::default()
    };
    let mut d = en_estado(EstadoDescarga::Descargando {
        actual: 1,
        total: 1,
    });
    assert!(d.detener(Some(&proceso)).is_err());
    assert_eq!(proceso.detenciones.get(), 1);
    assert!(matches!(d.estado(), EstadoDescarga::Deteniendo { .. }));
}
