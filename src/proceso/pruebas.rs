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

#[test]
fn la_ultima_linea_de_error_de_yt_dlp_es_la_causa() {
    let salida = "WARNING: [youtube] reintentando\nERROR: primero\n  ERROR: [generic] Unable to download webpage  \nfin\n";
    assert_eq!(
        ultima_linea_de_error(salida).as_deref(),
        Some("ERROR: [generic] Unable to download webpage")
    );
    assert_eq!(ultima_linea_de_error("WARNING: nada grave\n"), None);
}

#[test]
fn el_receptor_guarda_la_ultima_linea_de_error_y_las_pasa_todas() {
    let recibidas: Arc<Mutex<Vec<LineaSalida>>> = Arc::default();
    let copia = Arc::clone(&recibidas);
    let receptor: ReceptorLineas = Arc::new(move |linea| {
        bloquear(&copia).push(linea);
    });
    let ultimo: Arc<Mutex<Option<String>>> = Arc::default();
    let envuelto = con_ultimo_error(receptor, Arc::clone(&ultimo));
    envuelto(LineaSalida::Aviso("ERROR: uno".into()));
    envuelto(LineaSalida::Normal(
        "ERROR: en la salida normal no cuenta".into(),
    ));
    envuelto(LineaSalida::Aviso("WARNING: aviso".into()));
    assert_eq!(bloquear(&ultimo).as_deref(), Some("ERROR: uno"));
    assert_eq!(bloquear(&recibidas).len(), 3);
}

fn exploradores_de_prueba() -> Vec<Explorador> {
    vec![
        (PathBuf::from("xdg-open"), Vec::new()),
        (PathBuf::from("gio"), vec![OsString::from("open")]),
    ]
}

#[test]
fn si_no_hay_xdg_open_se_abre_con_gio_open() {
    let carpeta = Path::new("descargas");
    let mut llamadas: Vec<(PathBuf, Vec<OsString>)> = Vec::new();
    let resultado = abrir_con(
        carpeta,
        &exploradores_de_prueba(),
        &mut |programa, argumentos| {
            llamadas.push((programa.to_path_buf(), argumentos.to_vec()));
            if programa == Path::new("xdg-open") {
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            } else {
                Ok(())
            }
        },
    );
    assert!(resultado.is_ok(), "{resultado:?}");
    assert_eq!(
        llamadas,
        vec![
            (PathBuf::from("xdg-open"), vec![OsString::from("descargas")]),
            (
                PathBuf::from("gio"),
                vec![OsString::from("open"), OsString::from("descargas")]
            ),
        ]
    );
}

#[test]
fn sin_ningun_explorador_se_explica_en_espanol_con_la_ruta_y_una_sola_vez() {
    let carpeta = Path::new("descargas").join("videos");
    let resultado = abrir_con(&carpeta, &exploradores_de_prueba(), &mut |_, _| {
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    });
    let Err(error) = resultado else {
        panic!("sin exploradores no se puede abrir");
    };
    let texto = error.to_string();
    assert!(texto.contains("xdg-open y gio"), "{texto}");
    assert!(
        texto.contains(&crate::textos::ruta_legible(&carpeta)),
        "{texto}"
    );
    assert!(!texto.contains("os error"), "{texto}");
    let linea = crate::registro::componer_linea(0, "abrir carpeta", &error);
    assert!(!linea.contains(" <- "), "{linea}");
}

#[test]
fn un_explorador_que_existe_y_falla_no_prueba_el_siguiente() {
    let mut intentos = 0;
    let resultado = abrir_con(Path::new("d"), &exploradores_de_prueba(), &mut |_, _| {
        intentos += 1;
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    });
    assert!(matches!(resultado, Err(Error::LanzarProceso { .. })));
    assert_eq!(intentos, 1);
}

/// Programa del sistema que escribe una línea de error como las de yt-dlp
/// y termina con el código 1.
#[cfg(unix)]
fn orden_que_falla() -> OrdenYtDlp {
    OrdenYtDlp {
        programa: PathBuf::from("/bin/sh"),
        argumentos: vec![
            "-c".into(),
            "echo '[info] trabajando'; echo 'ERROR: sin conexion' >&2; exit 1".into(),
        ],
        cache_deno: std::env::temp_dir(),
    }
}

#[cfg(windows)]
fn orden_que_falla() -> OrdenYtDlp {
    OrdenYtDlp {
        programa: en_sistema(&["System32", "cmd.exe"]),
        argumentos: vec![
            "/C".into(),
            "echo [info] trabajando& echo ERROR: sin conexion 1>&2& exit 1".into(),
        ],
        cache_deno: std::env::temp_dir(),
    }
}

fn causa(resultado: Resultado<impl std::fmt::Debug>) -> Option<String> {
    match resultado {
        Err(Error::ProcesoFallido {
            codigo: Some(1),
            ultimo_error,
            ..
        }) => ultimo_error,
        otro => panic!("se esperaba un fallo con el código 1: {otro:?}"),
    }
}

#[test]
fn el_fallo_de_una_descarga_lleva_la_ultima_linea_de_error() {
    let resultado = ejecutar(&orden_que_falla(), sin_lineas(), &ControlProceso::nuevo());
    assert_eq!(causa(resultado).as_deref(), Some("ERROR: sin conexion"));
}

#[test]
fn el_fallo_de_una_consulta_lleva_la_ultima_linea_de_error() {
    assert_eq!(
        causa(consultar(&orden_que_falla(), &ControlProceso::nuevo())).as_deref(),
        Some("ERROR: sin conexion")
    );
}

/// Y9: la consulta se puede detener como la descarga.
#[test]
fn detener_una_consulta_la_corta() {
    let control = ControlProceso::nuevo();
    let desde_otro_hilo = Arc::clone(&control);
    let inicio = Instant::now();
    let detenedor = thread::spawn(move || {
        thread::sleep(ESPERA_ANTES_DE_DETENER);
        desde_otro_hilo.detener()
    });
    let resultado = consultar(&orden_larga(), &control);
    assert!(matches!(detenedor.join(), Ok(Ok(()))));
    assert!(matches!(resultado, Err(Error::Cancelada)), "{resultado:?}");
    assert!(inicio.elapsed() < LIMITE_DETENCION);
}

/// La consulta devuelve la salida estándar entera, sin la de errores.
#[cfg(unix)]
#[test]
fn la_consulta_devuelve_solo_la_salida_estandar() {
    let orden = OrdenYtDlp {
        programa: PathBuf::from("/bin/sh"),
        argumentos: vec![
            "-c".into(),
            "echo '{\"a\":'; echo 'aviso' >&2; echo '1}'".into(),
        ],
        cache_deno: std::env::temp_dir(),
    };
    let resultado = consultar(&orden, &ControlProceso::nuevo());
    assert_eq!(resultado.ok().as_deref(), Some("{\"a\":\n1}"));
}

/// Y24: si la orden de detención del sistema falla, se dice. Un PID que no
/// es múltiplo de 4 no existe nunca en Windows.
#[cfg(windows)]
#[test]
fn si_taskkill_falla_detener_devuelve_el_error() {
    assert!(matches!(
        matar_arbol(u32::MAX - 1),
        Err(Error::ProcesoFallido { .. })
    ));
}

/// Tras terminar, el control ya no guarda el PID: un detener posterior no
/// manda nada a un proceso que ya no es el suyo.
#[test]
fn al_terminar_el_control_olvida_el_pid() {
    let control = ControlProceso::nuevo();
    let orden = orden_que_falla();
    let _ = ejecutar(&orden, sin_lineas(), &control);
    assert!(control.bloquear().pid.is_none());
    assert!(control.detener().is_ok());
}
