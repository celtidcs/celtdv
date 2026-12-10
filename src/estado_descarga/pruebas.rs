//! Pruebas de las transiciones del estado de la descarga.

use super::*;

#[test]
fn dos_motivos_se_comparan_por_tipo_numeros_y_texto() {
    let a = MotivoDelFallo::from(Error::Cancelada);
    assert_eq!(a, MotivoDelFallo::from(Error::Cancelada));
    assert_ne!(a, MotivoDelFallo::from(Error::NadaQueDescargar));
    let lista = |fallidos| MotivoDelFallo::Lista {
        fallidos,
        total: 3,
        ultimo: Arc::new(Error::Cancelada),
    };
    assert_eq!(lista(1), lista(1));
    assert_ne!(lista(1), lista(2));
    assert_ne!(lista(1), a);
}

fn en_estado(estado: EstadoDescarga) -> Descarga {
    Descarga { estado }
}

fn terminados() -> [EstadoDescarga; 5] {
    [
        EstadoDescarga::Inactivo,
        EstadoDescarga::Completado,
        EstadoDescarga::YaDescargado,
        EstadoDescarga::Cancelada,
        EstadoDescarga::Fallido(Error::NadaQueDescargar.into()),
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
    assert!(d.terminar(FinDescarga::Fallida(Error::NadaQueDescargar.into())));
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Fallido(Error::NadaQueDescargar.into())
    );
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
    assert!(d.rechazar(Error::NadaQueDescargar));
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Fallido(Error::NadaQueDescargar.into())
    );
    assert!(d.iniciar(1).is_ok());
    assert!(!d.rechazar(Error::DescargaEnCurso));
    assert!(d.en_curso());
}

fn recuento(
    total: usize,
    ya_descargados: usize,
    fallidos: usize,
    ultimo_error: Option<Error>,
) -> RecuentoDeLista {
    RecuentoDeLista {
        total,
        ya_descargados,
        fallidos,
        ultimo_error: ultimo_error.map(Arc::new),
    }
}

#[test]
fn final_de_una_lista() {
    assert_eq!(
        fin_de_lista(recuento(3, 0, 0, None)),
        FinDescarga::Completada
    );
    assert_eq!(
        fin_de_lista(recuento(1, 0, 1, Some(Error::Cancelada))),
        FinDescarga::Fallida(Error::Cancelada.into())
    );
    assert_eq!(
        fin_de_lista(recuento(3, 0, 2, Some(Error::Cancelada))),
        FinDescarga::Fallida(MotivoDelFallo::Lista {
            fallidos: 2,
            total: 3,
            ultimo: Arc::new(Error::Cancelada),
        })
    );
}

#[test]
fn una_lista_es_ya_descargada_solo_si_lo_estaban_todos() {
    assert_eq!(
        fin_de_lista(recuento(1, 1, 0, None)),
        FinDescarga::YaDescargada
    );
    assert_eq!(
        fin_de_lista(recuento(3, 3, 0, None)),
        FinDescarga::YaDescargada
    );
    assert_eq!(
        fin_de_lista(recuento(3, 2, 0, None)),
        FinDescarga::Completada
    );
    assert_eq!(
        fin_de_lista(recuento(0, 0, 0, None)),
        FinDescarga::Completada
    );
    assert_eq!(
        fin_de_lista(recuento(3, 2, 1, Some(Error::Cancelada))),
        FinDescarga::Fallida(MotivoDelFallo::Lista {
            fallidos: 1,
            total: 3,
            ultimo: Arc::new(Error::Cancelada),
        })
    );
}

#[test]
fn terminar_ya_descargada_deja_el_estado_ya_descargado() {
    let mut d = Descarga::default();
    assert!(d.iniciar(1).is_ok());
    assert!(d.terminar(FinDescarga::YaDescargada));
    assert_eq!(d.estado(), &EstadoDescarga::YaDescargado);
    assert!(!d.en_curso());
    assert!(d.iniciar(1).is_ok(), "se puede descargar otra vez");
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

/// C8: el final de la descarga anterior se olvida, pero nunca una descarga
/// en curso.
#[test]
fn olvidar_el_final_solo_sin_descarga_en_curso() {
    let mut d = Descarga::default();
    assert!(
        !d.olvidar_el_final(),
        "sin final que olvidar no cambia nada"
    );
    assert!(d.rechazar(Error::NadaQueDescargar));
    assert!(d.olvidar_el_final());
    assert_eq!(d.estado(), &EstadoDescarga::Inactivo);
    assert!(d.iniciar(2).is_ok());
    assert!(!d.olvidar_el_final());
    assert_eq!(
        d.estado(),
        &EstadoDescarga::Descargando {
            actual: 1,
            total: 2
        }
    );
}
