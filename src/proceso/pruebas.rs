//! Pruebas de la ejecución y la detención de procesos, con un programa del
//! sistema que tarda mucho en terminar.

use std::thread;
use std::time::{Duration, Instant};

use super::*;

/// Lo que tarda el programa de prueba si nadie lo detiene.
const SEGUNDOS_PROGRAMA_LARGO: u32 = 30;

/// Margen para considerar que se detuvo: muy por debajo de lo que tarda.
const LIMITE_DETENCION: Duration = Duration::from_secs(10);

/// Lo que se espera antes de pedir detener un proceso ya registrado.
const ESPERA_ANTES_DE_DETENER: Duration = Duration::from_millis(500);

/// Programa que tarda [`SEGUNDOS_PROGRAMA_LARGO`] segundos: `sleep` en Unix.
#[cfg(unix)]
fn orden_larga() -> OrdenYtDlp {
    OrdenYtDlp {
        programa: PathBuf::from("/bin/sleep"),
        argumentos: vec![SEGUNDOS_PROGRAMA_LARGO.to_string().into()],
        cache_deno: std::env::temp_dir(),
    }
}

/// Programa que tarda unos [`SEGUNDOS_PROGRAMA_LARGO`] segundos en Windows:
/// `ping` hace una petición por segundo a la propia máquina.
#[cfg(windows)]
fn orden_larga() -> OrdenYtDlp {
    OrdenYtDlp {
        programa: en_sistema(&["System32", "PING.EXE"]),
        argumentos: vec![
            "-n".into(),
            (SEGUNDOS_PROGRAMA_LARGO + 1).to_string().into(),
            "127.0.0.1".into(),
        ],
        cache_deno: std::env::temp_dir(),
    }
}

fn sin_lineas() -> ReceptorLineas {
    Arc::new(|_| {})
}

#[test]
fn detener_entre_el_lanzamiento_y_el_registro_no_se_pierde() {
    let control = ControlProceso::nuevo();
    let para_la_pausa = Arc::clone(&control);
    let inicio = Instant::now();
    let resultado = ejecutar_con_pausa(&orden_larga(), sin_lineas(), &control, &|| {
        let _ = para_la_pausa.detener();
    });
    let tardo = inicio.elapsed();
    assert!(matches!(resultado, Err(Error::Cancelada)), "{resultado:?}");
    assert!(
        tardo < LIMITE_DETENCION,
        "el proceso siguió vivo {tardo:?}: la petición de detener se perdió"
    );
}

#[test]
fn detener_antes_de_lanzar_no_lanza_nada() {
    let control = ControlProceso::nuevo();
    assert!(control.detener().is_ok());
    let lanzado = std::cell::Cell::new(false);
    let resultado = ejecutar_con_pausa(&orden_larga(), sin_lineas(), &control, &|| {
        lanzado.set(true);
    });
    assert!(matches!(resultado, Err(Error::Cancelada)));
    assert!(!lanzado.get());
}

#[test]
fn detener_durante_la_ejecucion_la_corta() {
    let control = ControlProceso::nuevo();
    let desde_otro_hilo = Arc::clone(&control);
    let inicio = Instant::now();
    let detenedor = thread::spawn(move || {
        thread::sleep(ESPERA_ANTES_DE_DETENER);
        desde_otro_hilo.detener()
    });
    let resultado = ejecutar(&orden_larga(), sin_lineas(), &control);
    assert!(matches!(detenedor.join(), Ok(Ok(()))));
    assert!(matches!(resultado, Err(Error::Cancelada)), "{resultado:?}");
    assert!(inicio.elapsed() < LIMITE_DETENCION);
}
