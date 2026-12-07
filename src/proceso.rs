//! Ejecución de programas externos: yt-dlp (descarga y consulta), la
//! prueba de versión de los binarios nuevos, la detención de una descarga y
//! la apertura de una carpeta en el explorador del sistema.
//!
//! yt-dlp se lanza por su ruta absoluta, con los argumentos uno a uno (sin
//! consola intermedia) y sin modificar el PATH. Solo se añade, para ese
//! proceso hijo, `DENO_DIR` apuntando a la caché portable de deno, para que
//! deno no escriba en la carpeta del usuario.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::errores::{Error, Resultado};
use crate::estado_descarga::{Cancelable, Detenible};
use crate::instalador::ProbadorBinarios;

/// Variable de entorno con la que deno elige su caché
/// (https://docs.deno.com/runtime/fundamentals/modules/#deno_dir).
const VARIABLE_CACHE_DENO: &str = "DENO_DIR";

/// Indicador de Windows para no abrir una consola al lanzar el proceso
/// (`CREATE_NO_WINDOW`, https://learn.microsoft.com/windows/win32/procthread/process-creation-flags).
#[cfg(windows)]
const CREAR_SIN_VENTANA: u32 = 0x0800_0000;

/// Variable de Windows con la carpeta del sistema
/// (https://learn.microsoft.com/windows/deployment/usmt/usmt-recognized-environment-variables).
#[cfg(windows)]
const VARIABLE_RAIZ_SISTEMA: &str = "SystemRoot";

/// Una línea de salida del proceso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineaSalida {
    /// Línea de la salida estándar.
    Normal(String),
    /// Línea de la salida de errores.
    Aviso(String),
}

/// Receptor de líneas, compartido entre los dos hilos lectores.
pub type ReceptorLineas = Arc<dyn Fn(LineaSalida) + Send + Sync>;

/// Orden completa para lanzar yt-dlp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdenYtDlp {
    /// Ruta absoluta del binario.
    pub programa: PathBuf,
    /// Argumentos, ya construidos por [`crate::argumentos`].
    pub argumentos: Vec<OsString>,
    /// Caché portable de deno.
    pub cache_deno: PathBuf,
}

/// Control de un proceso en curso, compartido con la interfaz para poder
/// detenerlo.
///
/// Invariante: `pid` solo tiene valor mientras el proceso está vivo y
/// registrado por [`ejecutar`], y no se registra ninguno después de pedir
/// detener. La marca de cancelación y el PID van bajo el mismo cerrojo: si
/// se pide detener entre el lanzamiento y el registro, [`ejecutar`] lo ve
/// al registrar y termina el proceso él mismo, así que la petición no se
/// pierde.
#[derive(Debug, Default)]
pub struct ControlProceso {
    estado: Mutex<EstadoControl>,
}

#[derive(Debug, Default)]
struct EstadoControl {
    pid: Option<u32>,
    cancelado: bool,
}

impl ControlProceso {
    /// Crea un control sin proceso.
    pub fn nuevo() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Marca la descarga como cancelada y termina yt-dlp con todos sus
    /// procesos hijos (ffmpeg, deno…).
    ///
    /// # Errores
    /// [`Error::LanzarProceso`] si no se puede lanzar la orden de detención
    /// del sistema (solo Windows).
    pub fn detener(&self) -> Resultado<()> {
        let mut estado = self.bloquear();
        estado.cancelado = true;
        // Se mata con el cerrojo tomado: así el proceso no puede
        // registrarse ni olvidarse a la vez.
        match estado.pid {
            Some(pid) => matar_arbol(pid),
            None => Ok(()),
        }
    }

    /// Indica si se pidió detener.
    pub fn fue_cancelado(&self) -> bool {
        self.bloquear().cancelado
    }

    /// Registra el proceso recién lanzado. Devuelve `false`, sin
    /// registrarlo, si ya se había pedido detener: entonces quien lo lanzó
    /// debe terminarlo.
    fn registrar_lanzado(&self, pid: u32) -> bool {
        let mut estado = self.bloquear();
        if estado.cancelado {
            return false;
        }
        estado.pid = Some(pid);
        true
    }

    /// Olvida el proceso, que ya terminó.
    fn olvidar(&self) {
        self.bloquear().pid = None;
    }

    fn bloquear(&self) -> MutexGuard<'_, EstadoControl> {
        self.estado.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Detenible for ControlProceso {
    fn detener(&self) -> Resultado<()> {
        ControlProceso::detener(self)
    }
}

impl Cancelable for ControlProceso {
    fn fue_cancelado(&self) -> bool {
        ControlProceso::fue_cancelado(self)
    }
}

/// Lanza yt-dlp, reenvía cada línea de su salida a `receptor` y espera a
/// que termine.
///
/// stdout y stderr se leen en hilos separados para que ningún búfer lleno
/// bloquee al proceso. En Linux, yt-dlp se lanza en su propio grupo de
/// procesos para poder terminar también a sus hijos.
///
/// # Errores
/// [`Error::LanzarProceso`] si no arranca, [`Error::Cancelada`] si se
/// detuvo con [`ControlProceso::detener`] y [`Error::ProcesoFallido`] si
/// termina con un código distinto de cero.
pub fn ejecutar(
    orden: &OrdenYtDlp,
    receptor: ReceptorLineas,
    control: &ControlProceso,
) -> Resultado<()> {
    ejecutar_con_pausa(orden, receptor, control, &|| {})
}

/// [`ejecutar`] con una pausa entre el lanzamiento y el registro del
/// proceso: `tras_lanzar` se llama justo ahí. Las pruebas la usan para pedir
/// detener en ese instante exacto.
fn ejecutar_con_pausa(
    orden: &OrdenYtDlp,
    receptor: ReceptorLineas,
    control: &ControlProceso,
    tras_lanzar: &dyn Fn(),
) -> Resultado<()> {
    if control.fue_cancelado() {
        return Err(Error::Cancelada);
    }
    let mut comando = preparar_orden(orden);
    comando.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut hijo = comando.spawn().map_err(|origen| Error::LanzarProceso {
        programa: orden.programa.clone(),
        origen,
    })?;
    tras_lanzar();
    if !control.registrar_lanzado(hijo.id()) {
        // Se pidió detener mientras arrancaba: nadie más lo va a matar.
        // Los fallos se ignoran porque el proceso puede haber terminado ya;
        // `wait` lo recoge en cualquier caso.
        let _ = matar_arbol(hijo.id());
        let _ = hijo.kill();
        let _ = hijo.wait();
        return Err(Error::Cancelada);
    }

    let hilo_salida = hijo
        .stdout
        .take()
        .map(|s| leer_en_hilo(s, Arc::clone(&receptor), LineaSalida::Normal));
    let hilo_errores = hijo
        .stderr
        .take()
        .map(|s| leer_en_hilo(s, Arc::clone(&receptor), LineaSalida::Aviso));
    for hilo in [hilo_salida, hilo_errores].into_iter().flatten() {
        // Un hilo lector que entra en pánico solo pierde líneas de salida;
        // el resultado lo decide el código de salida del proceso.
        let _ = hilo.join();
    }

    let estado = hijo.wait();
    control.olvidar();
    let estado = estado.map_err(|origen| Error::LanzarProceso {
        programa: orden.programa.clone(),
        origen,
    })?;
    if control.fue_cancelado() {
        return Err(Error::Cancelada);
    }
    if estado.success() {
        Ok(())
    } else {
        Err(Error::ProcesoFallido {
            programa: orden.programa.clone(),
            codigo: estado.code(),
        })
    }
}

/// Ejecuta yt-dlp y devuelve su salida estándar completa (para
/// `--dump-single-json`).
///
/// # Errores
/// [`Error::LanzarProceso`] o [`Error::ProcesoFallido`]; en este último,
/// las últimas líneas de error se anotan en el registro a través del
/// llamador.
pub fn consultar(orden: &OrdenYtDlp) -> Resultado<String> {
    let salida = preparar_orden(orden)
        .output()
        .map_err(|origen| Error::LanzarProceso {
            programa: orden.programa.clone(),
            origen,
        })?;
    if !salida.status.success() {
        return Err(Error::ProcesoFallido {
            programa: orden.programa.clone(),
            codigo: salida.status.code(),
        });
    }
    Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
}

/// Prepara la orden con el entorno portable.
fn preparar_orden(orden: &OrdenYtDlp) -> Command {
    let mut comando = Command::new(&orden.programa);
    comando
        .args(&orden.argumentos)
        .env(VARIABLE_CACHE_DENO, &orden.cache_deno)
        .stdin(Stdio::null());
    // Carpeta de trabajo: la de los binarios, dentro de la carpeta portable.
    if let Some(carpeta) = orden.programa.parent() {
        comando.current_dir(carpeta);
    }
    ocultar_consola(&mut comando);
    grupo_propio(&mut comando);
    comando
}

/// Probador real: ejecuta el binario y comprueba que termina bien.
pub struct ProbadorPorProceso;

impl ProbadorBinarios for ProbadorPorProceso {
    fn probar(&self, binario: &Path, argumentos: &[&str]) -> Resultado<()> {
        let mut comando = Command::new(binario);
        comando
            .args(argumentos)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        ocultar_consola(&mut comando);
        let estado = comando.status().map_err(|origen| Error::LanzarProceso {
            programa: binario.to_path_buf(),
            origen,
        })?;
        if estado.success() {
            Ok(())
        } else {
            Err(Error::ProcesoFallido {
                programa: binario.to_path_buf(),
                codigo: estado.code(),
            })
        }
    }
}

/// Abre `carpeta` en el explorador de archivos del sistema.
///
/// # Errores
/// [`Error::LanzarProceso`].
pub fn abrir_carpeta(carpeta: &Path) -> Resultado<()> {
    let programa = programa_explorador();
    Command::new(&programa)
        .arg(carpeta)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|origen| Error::LanzarProceso { programa, origen })
}

/// Explorador de Windows, por ruta absoluta en la carpeta del sistema (o
/// por nombre si la variable del sistema no existe).
#[cfg(windows)]
fn programa_explorador() -> PathBuf {
    en_sistema(&["explorer.exe"])
}

/// En Linux, `xdg-open` (freedesktop.org) abre la carpeta con la
/// aplicación predeterminada del escritorio.
#[cfg(not(windows))]
fn programa_explorador() -> PathBuf {
    PathBuf::from("xdg-open")
}

/// Ruta de un programa de Windows dentro de la carpeta del sistema. Si la
/// variable no existe, solo el nombre del programa, que Windows busca en su
/// orden habitual.
#[cfg(windows)]
fn en_sistema(partes: &[&str]) -> PathBuf {
    match std::env::var_os(VARIABLE_RAIZ_SISTEMA) {
        Some(raiz) => partes.iter().fold(PathBuf::from(raiz), |r, p| r.join(p)),
        None => partes.last().map(PathBuf::from).unwrap_or_default(),
    }
}

/// Termina el proceso y todos sus hijos con `taskkill /T /F`
/// (https://learn.microsoft.com/windows-server/administration/windows-commands/taskkill).
#[cfg(windows)]
fn matar_arbol(pid: u32) -> Resultado<()> {
    let programa = en_sistema(&["System32", "taskkill.exe"]);
    let mut comando = Command::new(&programa);
    comando
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    ocultar_consola(&mut comando);
    comando
        .status()
        .map(|_| ())
        .map_err(|origen| Error::LanzarProceso { programa, origen })
}

/// Termina el grupo de procesos de yt-dlp (yt-dlp y sus hijos) con SIGTERM.
/// Si el grupo ya no existe, no es un error.
#[cfg(unix)]
fn matar_arbol(pid: u32) -> Resultado<()> {
    use nix::sys::signal::{killpg, Signal};
    use nix::unistd::Pid;
    let Ok(pid) = i32::try_from(pid) else {
        return Ok(());
    };
    // El grupo tiene el mismo identificador que yt-dlp (`process_group(0)`).
    let _ = killpg(Pid::from_raw(pid), Signal::SIGTERM);
    Ok(())
}

#[cfg(windows)]
fn ocultar_consola(comando: &mut Command) {
    use std::os::windows::process::CommandExt;
    comando.creation_flags(CREAR_SIN_VENTANA);
}

#[cfg(not(windows))]
fn ocultar_consola(_comando: &mut Command) {}

/// En Unix, el proceso encabeza su propio grupo para poder terminarlo con
/// sus hijos.
#[cfg(unix)]
fn grupo_propio(comando: &mut Command) {
    use std::os::unix::process::CommandExt;
    comando.process_group(0);
}

#[cfg(not(unix))]
fn grupo_propio(_comando: &mut Command) {}

/// Lee `fuente` línea a línea en un hilo y entrega cada línea envuelta con
/// `envolver`. Las secuencias no UTF-8 se sustituyen con el carácter de
/// reemplazo en lugar de cortar la lectura.
fn leer_en_hilo<R, F>(fuente: R, receptor: ReceptorLineas, envolver: F) -> thread::JoinHandle<()>
where
    R: Read + Send + 'static,
    F: Fn(String) -> LineaSalida + Send + 'static,
{
    thread::spawn(move || {
        let mut lector = BufReader::new(fuente);
        let mut bytes = Vec::new();
        while let Ok(n) = lector.read_until(b'\n', &mut bytes) {
            if n == 0 {
                break;
            }
            let linea = String::from_utf8_lossy(&bytes)
                .trim_end_matches(['\r', '\n'])
                .to_string();
            receptor(envolver(linea));
            bytes.clear();
        }
    })
}

#[cfg(test)]
mod pruebas;
