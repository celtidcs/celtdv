//! Pruebas del recorrido de una lista con un puerto simulado.

use std::path::PathBuf;

use super::*;

/// Lo que hará cada descarga simulada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Guion {
    Bien,
    /// El usuario pulsa Detener durante esta descarga.
    Detenida,
    Falla,
}

/// Puerto simulado: sigue un guion y anota todo lo que pasa.
#[derive(Default)]
struct PuertoSimulado {
    cancelado: bool,
    /// Se pide detener justo después de terminar el vídeo con este número.
    detener_tras: Option<usize>,
    empezados: Vec<(usize, usize)>,
    descargados: Vec<usize>,
    anotados: Vec<(usize, ResultadoDescarga)>,
}

fn error_simulado() -> Error {
    Error::ProcesoFallido {
        programa: PathBuf::from("yt-dlp"),
        codigo: Some(1),
        ultimo_error: None,
    }
}

impl PuertoLista<(usize, Guion)> for PuertoSimulado {
    fn cancelado(&self) -> bool {
        self.cancelado
    }

    fn empezar(&mut self, posicion: usize, total: usize, _trabajo: &(usize, Guion)) {
        self.empezados.push((posicion, total));
    }

    fn descargar(&mut self, trabajo: &(usize, Guion)) -> Resultado<Vec<PathBuf>> {
        let (numero, guion) = *trabajo;
        self.descargados.push(numero);
        let resultado = match guion {
            Guion::Bien => Ok(vec![PathBuf::from(format!("v{numero}.mp4"))]),
            Guion::Detenida => {
                self.cancelado = true;
                Err(Error::Cancelada)
            }
            Guion::Falla => Err(error_simulado()),
        };
        if self.detener_tras == Some(numero) {
            self.cancelado = true;
        }
        resultado
    }

    fn anotar(&mut self, trabajo: &(usize, Guion), _archivos: Vec<PathBuf>, r: ResultadoDescarga) {
        self.anotados.push((trabajo.0, r));
    }
}

fn lista(guiones: &[Guion]) -> Vec<(usize, Guion)> {
    guiones
        .iter()
        .enumerate()
        .map(|(i, g)| (i + 1, *g))
        .collect()
}

#[test]
fn todos_bien_acaba_completada_y_anota_cada_uno() {
    let mut puerto = PuertoSimulado::default();
    let fin = recorrer(&lista(&[Guion::Bien; 3]), &mut puerto);
    assert_eq!(fin, FinDescarga::Completada);
    assert_eq!(puerto.empezados, vec![(1, 3), (2, 3), (3, 3)]);
    assert_eq!(puerto.anotados.len(), 3);
    assert!(puerto
        .anotados
        .iter()
        .all(|(_, r)| *r == ResultadoDescarga::Completada));
}

#[test]
fn detener_durante_un_video_corta_la_lista_entera() {
    let mut puerto = PuertoSimulado::default();
    let fin = recorrer(
        &lista(&[Guion::Bien, Guion::Detenida, Guion::Bien, Guion::Bien]),
        &mut puerto,
    );
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(puerto.descargados, vec![1, 2]);
    assert_eq!(
        puerto.anotados,
        vec![
            (1, ResultadoDescarga::Completada),
            (2, ResultadoDescarga::Cancelada)
        ]
    );
}

#[test]
fn una_cancelacion_sin_marca_tambien_corta_la_lista() {
    // Aunque el puerto no marque la cancelación, un vídeo cancelado no
    // deja seguir con los demás.
    struct SinMarca(PuertoSimulado);
    impl PuertoLista<(usize, Guion)> for SinMarca {
        fn cancelado(&self) -> bool {
            false
        }
        fn empezar(&mut self, p: usize, t: usize, tr: &(usize, Guion)) {
            self.0.empezar(p, t, tr);
        }
        fn descargar(&mut self, tr: &(usize, Guion)) -> Resultado<Vec<PathBuf>> {
            self.0.descargar(tr)
        }
        fn anotar(&mut self, tr: &(usize, Guion), a: Vec<PathBuf>, r: ResultadoDescarga) {
            self.0.anotar(tr, a, r);
        }
    }
    let mut puerto = SinMarca(PuertoSimulado::default());
    let fin = recorrer(&lista(&[Guion::Detenida, Guion::Bien]), &mut puerto);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(puerto.0.descargados, vec![1]);
}

#[test]
fn detener_entre_dos_videos_no_empieza_el_siguiente() {
    let mut puerto = PuertoSimulado {
        detener_tras: Some(1),
        ..PuertoSimulado::default()
    };
    let fin = recorrer(&lista(&[Guion::Bien, Guion::Bien]), &mut puerto);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(puerto.descargados, vec![1]);
    assert_eq!(puerto.empezados, vec![(1, 2)]);
}

#[test]
fn detenida_antes_de_empezar_no_descarga_nada() {
    let mut puerto = PuertoSimulado {
        cancelado: true,
        ..PuertoSimulado::default()
    };
    let fin = recorrer(&lista(&[Guion::Bien]), &mut puerto);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert!(puerto.descargados.is_empty());
    assert!(puerto.anotados.is_empty());
}

#[test]
fn un_fallo_no_corta_la_lista_y_se_resume_al_final() {
    let mut puerto = PuertoSimulado::default();
    let fin = recorrer(
        &lista(&[Guion::Bien, Guion::Falla, Guion::Bien]),
        &mut puerto,
    );
    assert_eq!(fin, FinDescarga::Fallida(textos::lista_con_fallos(1, 3)));
    assert_eq!(puerto.descargados, vec![1, 2, 3]);
    assert_eq!(
        puerto.anotados[1],
        (2, ResultadoDescarga::Fallida(error_simulado().to_string()))
    );
}

#[test]
fn un_solo_video_fallido_devuelve_su_error() {
    let mut puerto = PuertoSimulado::default();
    let fin = recorrer(&lista(&[Guion::Falla]), &mut puerto);
    assert_eq!(
        fin,
        FinDescarga::Fallida(textos::estado_error(&error_simulado()))
    );
}

/// Control simulado: la marca de detener, como la de `ControlProceso`, y
/// cuántas descargas lo recibieron.
#[derive(Default)]
struct ControlSimulado {
    cancelado: std::cell::Cell<bool>,
    usos: std::cell::Cell<usize>,
}

impl Cancelable for ControlSimulado {
    fn fue_cancelado(&self) -> bool {
        self.cancelado.get()
    }
}

/// Puerto de la interfaz simulado: no sabe nada de la cancelación. Una
/// descarga «Detenida» marca el control que recibe, como hace Detener.
#[derive(Default)]
struct PuertoDeInterfaz {
    /// Se pide detener justo después de terminar el vídeo con este número.
    detener_tras: Option<usize>,
    empezados: Vec<(usize, usize)>,
    descargados: Vec<usize>,
    anotados: Vec<(usize, ResultadoDescarga)>,
}

impl PuertoDescarga<(usize, Guion), ControlSimulado> for PuertoDeInterfaz {
    fn empezar(&mut self, posicion: usize, total: usize, _trabajo: &(usize, Guion)) {
        self.empezados.push((posicion, total));
    }

    fn descargar(
        &mut self,
        trabajo: &(usize, Guion),
        control: &ControlSimulado,
    ) -> Resultado<Vec<PathBuf>> {
        let (numero, guion) = *trabajo;
        control.usos.set(control.usos.get() + 1);
        self.descargados.push(numero);
        let resultado = match guion {
            Guion::Bien => Ok(vec![PathBuf::from(format!("v{numero}.mkv"))]),
            Guion::Detenida => {
                control.cancelado.set(true);
                Err(Error::Cancelada)
            }
            Guion::Falla => Err(error_simulado()),
        };
        if self.detener_tras == Some(numero) {
            control.cancelado.set(true);
        }
        resultado
    }

    fn anotar(&mut self, trabajo: &(usize, Guion), _archivos: Vec<PathBuf>, r: ResultadoDescarga) {
        self.anotados.push((trabajo.0, r));
    }
}

#[test]
fn con_control_detener_entre_dos_videos_no_empieza_el_siguiente() {
    // Solo el control sabe que se pidió detener: el puerto no lo dice.
    let control = ControlSimulado::default();
    let mut puerto = PuertoDeInterfaz {
        detener_tras: Some(1),
        ..PuertoDeInterfaz::default()
    };
    let fin = recorrer_con_control(&lista(&[Guion::Bien, Guion::Bien]), &control, &mut puerto);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(puerto.descargados, vec![1]);
    assert_eq!(puerto.empezados, vec![(1, 2)]);
}

#[test]
fn con_control_detenida_antes_de_empezar_no_descarga_nada() {
    let control = ControlSimulado::default();
    control.cancelado.set(true);
    let mut puerto = PuertoDeInterfaz::default();
    let fin = recorrer_con_control(&lista(&[Guion::Bien]), &control, &mut puerto);
    assert_eq!(fin, FinDescarga::Cancelada);
    assert!(puerto.descargados.is_empty());
    assert!(puerto.anotados.is_empty());
}

#[test]
fn con_control_cada_video_se_descarga_con_ese_control() {
    let control = ControlSimulado::default();
    let mut puerto = PuertoDeInterfaz::default();
    let fin = recorrer_con_control(&lista(&[Guion::Bien; 3]), &control, &mut puerto);
    assert_eq!(fin, FinDescarga::Completada);
    assert_eq!(control.usos.get(), 3);
    assert_eq!(puerto.anotados.len(), 3);
}

#[test]
fn con_control_detener_durante_un_video_corta_la_lista_entera() {
    let control = ControlSimulado::default();
    let mut puerto = PuertoDeInterfaz::default();
    let fin = recorrer_con_control(
        &lista(&[Guion::Bien, Guion::Detenida, Guion::Bien]),
        &control,
        &mut puerto,
    );
    assert_eq!(fin, FinDescarga::Cancelada);
    assert_eq!(puerto.descargados, vec![1, 2]);
    assert_eq!(
        puerto.anotados,
        vec![
            (1, ResultadoDescarga::Completada),
            (2, ResultadoDescarga::Cancelada)
        ]
    );
}
