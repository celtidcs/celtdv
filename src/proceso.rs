//! Ejecución de programas externos: yt-dlp (descarga y consulta), la
//! prueba de versión de los binarios nuevos, la detención de una descarga y
//! la apertura de una carpeta en el explorador del sistema.
//!
//! yt-dlp se lanza por su ruta absoluta, con los argumentos uno a uno (sin
//! consola intermedia) y sin modificar el PATH. Solo se añade, para ese
//! proceso hijo, `DENO_DIR` apuntando a la caché portable de deno, para que
//! deno no escriba en la carpeta del usuario.

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::errores::{Error, Resultado};
use crate::estado_descarga::{Cancelable, Detenible};
use crate::instalador::ProbadorBinarios;
use crate::sincronizacion::bloquear;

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

/// Cada cuánto se mira si el proceso terminó, ya cerradas su salida y su
/// salida de errores (normalmente ya ha terminado): poco para no retrasar
/// el final y bastante para no ocupar el procesador.
const INTERVALO_DE_SONDEO: Duration = Duration::from_millis(20);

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

    /// Espera a que `hijo` termine y lo recoge. Se recoge y se olvida su
    /// PID bajo el mismo cerrojo que usa [`ControlProceso::detener`]: así
    /// nunca se manda la señal a un PID ya recogido, que el sistema podría
    /// haber dado a otro proceso.
    fn recoger(&self, hijo: &mut Child) -> io::Result<ExitStatus> {
        loop {
            {
                let mut estado = self.bloquear();
                match hijo.try_wait() {
                    Ok(Some(salida)) => {
                        estado.pid = None;
                        return Ok(salida);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        estado.pid = None;
                        return Err(error);
                    }
                }
            }
            thread::sleep(INTERVALO_DE_SONDEO);
        }
    }

    fn bloquear(&self) -> MutexGuard<'_, EstadoControl> {
        bloquear(&self.estado)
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
    if !registrar_o_terminar(control, &mut hijo) {
        return Err(Error::Cancelada);
    }

    let ultimo_error = reenviar_salida(&mut hijo, receptor);
    let estado = control
        .recoger(&mut hijo)
        .map_err(|origen| Error::LanzarProceso {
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
            ultimo_error,
        })
    }
}

/// Registra `hijo` en `control`. Si ya se había pedido detener, lo termina
/// él mismo, porque nadie más lo va a matar, y devuelve `false`.
fn registrar_o_terminar(control: &ControlProceso, hijo: &mut Child) -> bool {
    if control.registrar_lanzado(hijo.id()) {
        return true;
    }
    // Los fallos se ignoran porque el proceso puede haber terminado ya;
    // `wait` lo recoge en cualquier caso.
    let _ = matar_arbol(hijo.id());
    let _ = hijo.kill();
    let _ = hijo.wait();
    false
}

/// Reenvía a `receptor` cada línea de la salida y de la salida de errores
/// de `hijo`, cada una leída en su hilo, hasta que se cierren las dos.
/// Devuelve la última línea de error de yt-dlp, si hubo alguna.
fn reenviar_salida(hijo: &mut Child, receptor: ReceptorLineas) -> Option<String> {
    let ultimo_error: Arc<Mutex<Option<String>>> = Arc::default();
    let receptor = con_ultimo_error(receptor, Arc::clone(&ultimo_error));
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
    let ultimo = bloquear(&ultimo_error).clone();
    ultimo
}

/// Ejecuta yt-dlp como [`ejecutar`], con el mismo `control` para
/// detenerlo, y devuelve su salida estándar completa (para
/// `--dump-single-json`), una línea tras otra.
///
/// # Errores
/// Los de [`ejecutar`]: [`Error::Cancelada`] si se detuvo con `control`.
pub fn consultar(orden: &OrdenYtDlp, control: &ControlProceso) -> Resultado<String> {
    let salida: Arc<Mutex<Vec<String>>> = Arc::default();
    let copia = Arc::clone(&salida);
    let receptor: ReceptorLineas = Arc::new(move |linea| {
        if let LineaSalida::Normal(texto) = linea {
            bloquear(&copia).push(texto);
        }
    });
    ejecutar(orden, receptor, control)?;
    let lineas = bloquear(&salida).join("\n");
    Ok(lineas)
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

/// Lanza yt-dlp. Separa al servicio de los procesos reales para poder
/// probarlo con un ejecutor simulado.
pub trait EjecutorYtDlp {
    /// Descarga con `orden` (ver [`ejecutar`]).
    ///
    /// # Errores
    /// Los de [`ejecutar`].
    fn ejecutar(
        &self,
        orden: &OrdenYtDlp,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<()>;

    /// Consulta con `orden` y devuelve la salida estándar (ver
    /// [`consultar`]).
    ///
    /// # Errores
    /// Los de [`consultar`].
    fn consultar(&self, orden: &OrdenYtDlp, control: &ControlProceso) -> Resultado<String>;
}

/// Ejecutor real: lanza el proceso de yt-dlp.
#[derive(Debug, Clone, Copy, Default)]
pub struct EjecutorPorProceso;

impl EjecutorYtDlp for EjecutorPorProceso {
    fn ejecutar(
        &self,
        orden: &OrdenYtDlp,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<()> {
        ejecutar(orden, receptor, control)
    }

    fn consultar(&self, orden: &OrdenYtDlp, control: &ControlProceso) -> Resultado<String> {
        consultar(orden, control)
    }
}

/// Abre carpetas en el explorador del sistema.
pub trait AbridorDeCarpetas {
    /// Abre `carpeta`.
    ///
    /// # Errores
    /// Los de [`abrir_carpeta`].
    fn abrir(&self, carpeta: &Path) -> Resultado<()>;
}

/// Abridor real (ver [`abrir_carpeta`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct AbridorDelSistema;

impl AbridorDeCarpetas for AbridorDelSistema {
    fn abrir(&self, carpeta: &Path) -> Resultado<()> {
        abrir_carpeta(carpeta)
    }
}

/// Probador real: ejecuta el binario y comprueba que termina bien.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProbadorPorProceso;

impl ProbadorBinarios for ProbadorPorProceso {
    fn probar(&self, binario: &Path, argumentos: &[&str]) -> Resultado<String> {
        let mut comando = Command::new(binario);
        comando
            .args(argumentos)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        ocultar_consola(&mut comando);
        let salida = comando.output().map_err(|origen| Error::LanzarProceso {
            programa: binario.to_path_buf(),
            origen,
        })?;
        if salida.status.success() {
            Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
        } else {
            Err(Error::ProcesoFallido {
                programa: binario.to_path_buf(),
                codigo: salida.status.code(),
                ultimo_error: None,
            })
        }
    }
}

/// Abre `carpeta` en el explorador de archivos del sistema, probando los
/// programas de [`exploradores`] en orden.
///
/// # Errores
/// Los de [`abrir_con`].
pub fn abrir_carpeta(carpeta: &Path) -> Resultado<()> {
    abrir_con(carpeta, &exploradores(), &mut |programa, argumentos| {
        Command::new(programa)
            .args(argumentos)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
    })
}

/// Un programa que abre carpetas y los argumentos que van antes de la
/// carpeta.
pub type Explorador = (PathBuf, Vec<OsString>);

/// Lanza el primer explorador que exista con `carpeta` como último
/// argumento. Si un programa no existe, prueba el siguiente. Lógica de
/// elección pura: `lanzar` hace el trabajo.
///
/// # Errores
/// [`Error::LanzarProceso`] si un programa existe pero no se puede lanzar,
/// y [`Error::SinExploradorDeArchivos`] si no existe ninguno.
pub fn abrir_con(
    carpeta: &Path,
    exploradores: &[Explorador],
    lanzar: &mut dyn FnMut(&Path, &[OsString]) -> std::io::Result<()>,
) -> Resultado<()> {
    for (programa, previos) in exploradores {
        let mut argumentos = previos.clone();
        argumentos.push(carpeta.as_os_str().to_os_string());
        match lanzar(programa, &argumentos) {
            Ok(()) => return Ok(()),
            Err(origen) if origen.kind() == std::io::ErrorKind::NotFound => {}
            Err(origen) => {
                return Err(Error::LanzarProceso {
                    programa: programa.clone(),
                    origen,
                })
            }
        }
    }
    Err(Error::SinExploradorDeArchivos {
        carpeta: carpeta.to_path_buf(),
        probados: exploradores
            .iter()
            .map(|(programa, _)| programa.display().to_string())
            .collect(),
    })
}

/// Explorador de Windows, por ruta absoluta en la carpeta del sistema (o
/// por nombre si la variable del sistema no existe).
#[cfg(windows)]
fn exploradores() -> Vec<Explorador> {
    vec![(en_sistema(&["explorer.exe"]), Vec::new())]
}

/// `xdg-open` de xdg-utils (https://www.freedesktop.org/wiki/Software/xdg-utils/)
/// y, si no está, `gio open` de GLib
/// (https://gitlab.gnome.org/GNOME/glib/-/blob/main/docs/reference/gio/gio.rst),
/// que abren la carpeta con la aplicación predeterminada del escritorio.
#[cfg(not(windows))]
fn exploradores() -> Vec<Explorador> {
    vec![
        (PathBuf::from(PROGRAMA_XDG_OPEN), Vec::new()),
        (PathBuf::from(PROGRAMA_GIO), vec![ORDEN_GIO_ABRIR.into()]),
    ]
}

/// Programa de xdg-utils que abre un archivo o una carpeta.
#[cfg(not(windows))]
const PROGRAMA_XDG_OPEN: &str = "xdg-open";
/// Herramienta de GLib y la orden con que abre un archivo o una carpeta.
#[cfg(not(windows))]
const PROGRAMA_GIO: &str = "gio";
#[cfg(not(windows))]
const ORDEN_GIO_ABRIR: &str = "open";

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
    let salida = comando.status().map_err(|origen| Error::LanzarProceso {
        programa: programa.clone(),
        origen,
    })?;
    if salida.success() {
        Ok(())
    } else {
        Err(Error::ProcesoFallido {
            programa,
            codigo: salida.code(),
            ultimo_error: None,
        })
    }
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

/// Comienzo de las líneas de error de yt-dlp en su salida de errores
/// (`report_error` de https://github.com/yt-dlp/yt-dlp/blob/master/yt_dlp/YoutubeDL.py).
const PREFIJO_DE_ERROR: &str = "ERROR:";

/// La línea, sin espacios a los lados, si es una línea de error de yt-dlp.
/// Lógica pura.
pub fn linea_de_error(linea: &str) -> Option<String> {
    let linea = linea.trim();
    linea
        .starts_with(PREFIJO_DE_ERROR)
        .then(|| linea.to_string())
}

/// La última línea de error de una salida de errores completa. Lógica pura.
pub fn ultima_linea_de_error(salida_de_errores: &str) -> Option<String> {
    salida_de_errores
        .lines()
        .filter_map(linea_de_error)
        .next_back()
}

/// Envuelve `receptor` para guardar en `ultimo_error` la última línea de
/// error que llega por la salida de errores.
fn con_ultimo_error(
    receptor: ReceptorLineas,
    ultimo_error: Arc<Mutex<Option<String>>>,
) -> ReceptorLineas {
    Arc::new(move |linea: LineaSalida| {
        if let LineaSalida::Aviso(texto) = &linea {
            if let Some(error) = linea_de_error(texto) {
                *bloquear(&ultimo_error) = Some(error);
            }
        }
        receptor(linea);
    })
}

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
