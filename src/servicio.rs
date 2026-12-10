//! Servicio de CeltDV: el contrato que usa la interfaz.
//!
//! Reúne la configuración, la plataforma, las carpetas portables, el
//! cerrojo que impide actualizar binarios durante una descarga y el
//! historial. La interfaz no llega a la red, al disco ni a los procesos si
//! no es a través de este servicio.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use std::time::Duration;

use crate::argumentos::{self, NombreDeSalida, PeticionDescarga, RutasHerramientas, UrlVideo};
use crate::config::{self, Configuracion};
use crate::descargado::{self, Descargado};
use crate::errores::{Error, Resultado};
use crate::formatos::{self, InfoConsulta};
use crate::historial::{EntradaHistorial, Historial};
use crate::instalador::descarga::FuenteDePaquetes;
use crate::instalador::firma::{FirmasOficiales, VerificadorDeFirmas};
use crate::instalador::{
    estado, EventoPreparacion, Instalador, ModoDeComprobacion, ProbadorBinarios,
    ResultadoComprobacion,
};
use crate::parciales;
use crate::plataforma::{Componente, Plataforma};
use crate::proceso::{
    AbridorDeCarpetas, AbridorDelSistema, ControlProceso, EjecutorPorProceso, EjecutorYtDlp,
    LineaSalida, OrdenYtDlp, ProbadorPorProceso, ReceptorLineas,
};
use crate::red::descarga_https::DescargadorHttps;
use crate::registro::ArchivoDeRegistro;
use crate::reloj::{Reloj, RelojDelSistema};
use crate::rutas::{self, CarpetasPortables};
use crate::sincronizacion::bloquear;
use crate::tiempo_maximo::con_tiempo_maximo;
use crate::version_ffmpeg;

/// Archivo, en la carpeta de temporales, donde yt-dlp anota las rutas
/// finales de la descarga en curso (solo hay una a la vez).
const NOMBRE_ARCHIVO_RUTAS_FINALES: &str = "rutas-finales.txt";

/// Origen de las líneas del registro con los avisos de `celtdv.toml`.
const ORIGEN_AVISO_CONFIGURACION: &str = "configuración";

/// Versión instalada de un componente y fecha de su última comprobación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInstalada {
    /// Componente.
    pub componente: Componente,
    /// Etiqueta de la publicación instalada, si la hay.
    pub version: Option<String>,
    /// Segundos Unix de la última comprobación, si la hubo.
    pub ultima_comprobacion: Option<u64>,
}

/// Lo que el servicio usa del mundo exterior: red, procesos, explorador de
/// archivos y reloj. [`Dependencias::reales`] da las del programa; las
/// pruebas ponen dobles.
pub struct Dependencias {
    /// Fuente de los paquetes de las herramientas. `None` usa HTTPS con los
    /// tiempos de espera y el tamaño máximo de la configuración.
    pub fuente: Option<Box<dyn FuenteDePaquetes + Send + Sync>>,
    /// Comprueba que un binario ejecuta y pregunta su versión.
    pub probador: Box<dyn ProbadorBinarios + Send + Sync>,
    /// Comprueba la firma de las listas de huellas.
    pub firmas: Box<dyn VerificadorDeFirmas + Send + Sync>,
    /// Lanza yt-dlp.
    pub ejecutor: Box<dyn EjecutorYtDlp + Send + Sync>,
    /// Abre carpetas en el explorador.
    pub abridor: Box<dyn AbridorDeCarpetas + Send + Sync>,
    /// Hora actual.
    pub reloj: Box<dyn Reloj + Send + Sync>,
}

impl Dependencias {
    /// Las dependencias reales del programa.
    #[must_use]
    pub fn reales() -> Self {
        Self {
            fuente: None,
            probador: Box::new(ProbadorPorProceso),
            firmas: Box::new(FirmasOficiales),
            ejecutor: Box::new(EjecutorPorProceso),
            abridor: Box::new(AbridorDelSistema),
            reloj: Box::new(RelojDelSistema),
        }
    }
}

/// Contexto portable del programa.
///
/// Invariante: la configuración es válida y todas las carpetas cuelgan de
/// la carpeta del ejecutable.
pub struct Contexto {
    configuracion: Configuracion,
    plataforma: Plataforma,
    carpetas: CarpetasPortables,
    registro: ArchivoDeRegistro,
    /// Lo toma cada descarga mientras usa los binarios; la actualización
    /// solo sustituye binarios si está libre.
    cerrojo: RwLock<()>,
    historial: Mutex<Historial>,
    aviso_historial: Option<Error>,
    avisos_de_configuracion: Vec<config::AvisoDeConfiguracion>,
    /// Versión completa de ffmpeg ya preguntada al binario, con la huella
    /// del paquete instalado a que corresponde: solo se vuelve a preguntar
    /// si cambia el paquete.
    version_completa_ffmpeg: Mutex<Option<(Option<String>, String)>>,
    fuente: Box<dyn FuenteDePaquetes + Send + Sync>,
    dependencias: Dependencias,
}

impl std::fmt::Debug for Contexto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Contexto")
            .field("plataforma", &self.plataforma)
            .field("carpetas", &self.carpetas)
            .finish_non_exhaustive()
    }
}

impl Contexto {
    /// Carga el contexto a partir del ejecutable en curso.
    ///
    /// # Efectos secundarios
    /// Crea `celtdv.toml` junto al ejecutable si no existe.
    ///
    /// # Errores
    /// [`Error::RutaEjecutable`] y los de [`Contexto::desde_ejecutable`].
    pub fn cargar() -> Resultado<Self> {
        let ejecutable =
            std::env::current_exe().map_err(|origen| Error::RutaEjecutable { origen })?;
        Self::desde_ejecutable(&ejecutable)
    }

    /// Carga el contexto suponiendo que el ejecutable está en
    /// `ruta_ejecutable` (inyectable para las pruebas).
    ///
    /// # Efectos secundarios
    /// Crea el archivo de configuración junto a esa ruta si no existe y las
    /// carpetas portables que falten.
    ///
    /// # Errores
    /// Ruta sin carpeta, configuración ilegible o inválida, carpeta que no
    /// se puede crear o plataforma no soportada.
    pub fn desde_ejecutable(ruta_ejecutable: &Path) -> Resultado<Self> {
        Self::desde_ejecutable_con(ruta_ejecutable, Dependencias::reales())
    }

    /// Como [`Contexto::desde_ejecutable`], con las dependencias dadas.
    ///
    /// # Errores
    /// Los de [`Contexto::desde_ejecutable`].
    pub fn desde_ejecutable_con(
        ruta_ejecutable: &Path,
        mut dependencias: Dependencias,
    ) -> Resultado<Self> {
        let plataforma = Plataforma::actual()?;
        let ruta_configuracion = rutas::archivo_configuracion(ruta_ejecutable)?;
        let config::ConfiguracionLeida {
            configuracion,
            avisos: avisos_de_configuracion,
        } = config::cargar_o_crear(&ruta_configuracion)?;
        let carpetas =
            CarpetasPortables::desde_ejecutable(ruta_ejecutable, &configuracion.carpetas)?;
        carpetas.crear()?;
        let (historial, aviso_historial) =
            Historial::cargar(carpetas.datos(), dependencias.reloj.segundos_unix());
        let registro = ArchivoDeRegistro::nuevo(
            carpetas.registro(),
            configuracion.general.bytes_maximos_del_registro(),
        );
        anotar_avisos_de_arranque(
            &registro,
            aviso_historial.as_ref(),
            &avisos_de_configuracion,
        );
        let fuente = dependencias
            .fuente
            .take()
            .unwrap_or_else(|| descargador(&configuracion));
        Ok(Self {
            configuracion,
            plataforma,
            carpetas,
            registro,
            cerrojo: RwLock::new(()),
            historial: Mutex::new(historial),
            aviso_historial,
            avisos_de_configuracion,
            version_completa_ffmpeg: Mutex::new(None),
            fuente,
            dependencias,
        })
    }

    /// Segundos Unix actuales según el reloj del contexto.
    pub fn ahora(&self) -> u64 {
        self.dependencias.reloj.segundos_unix()
    }

    /// Carpetas portables.
    pub fn carpetas(&self) -> &CarpetasPortables {
        &self.carpetas
    }

    /// Plataforma en uso.
    pub fn plataforma(&self) -> Plataforma {
        self.plataforma
    }

    /// Configuración en uso.
    pub fn configuracion(&self) -> &Configuracion {
        &self.configuracion
    }

    /// Error al cargar el historial (estaba dañado y se apartó), si lo hubo.
    pub fn aviso_historial(&self) -> Option<&Error> {
        self.aviso_historial.as_ref()
    }

    /// Lo que se corrigió al leer `celtdv.toml`: claves ignoradas, que
    /// faltan o con valores no válidos. Vacío si el archivo estaba bien.
    pub fn avisos_de_configuracion(&self) -> &[config::AvisoDeConfiguracion] {
        &self.avisos_de_configuracion
    }

    /// Carpeta de destino que se propone al abrir: la configurada o, si está
    /// vacía, la carpeta «Descargas» del usuario (o la del ejecutable si el
    /// sistema no la define). Solo se propone; el programa no guarda allí
    /// nada suyo.
    pub fn carpeta_destino_inicial(&self) -> PathBuf {
        let configurada = self.configuracion.general.carpeta_destino_inicial.trim();
        if !configurada.is_empty() {
            return PathBuf::from(configurada);
        }
        dirs::download_dir().unwrap_or_else(|| self.carpetas.base().to_path_buf())
    }

    /// Indica si falta algún componente por instalar.
    pub fn faltan_componentes(&self) -> bool {
        let fuente = FuenteSinRed;
        let instalador = self.instalador(&fuente);
        Componente::TODOS
            .iter()
            .any(|c| !instalador.esta_instalado(*c))
    }

    /// Versiones instaladas y fechas de la última comprobación. De ffmpeg,
    /// la versión completa que dice el propio binario (`n8.1.4`).
    pub fn versiones(&self) -> Vec<VersionInstalada> {
        self.versiones_con(self.dependencias.probador.as_ref())
    }

    /// Como [`Contexto::versiones`], preguntando a ffmpeg su versión con
    /// `probador` (inyectable para las pruebas). Si ffmpeg no responde o no
    /// se entiende su respuesta, queda la versión del paquete (`n8.1`).
    pub fn versiones_con(&self, probador: &dyn ProbadorBinarios) -> Vec<VersionInstalada> {
        Componente::TODOS
            .iter()
            .map(|c| {
                let leido = estado::leer(self.carpetas.binarios(), *c);
                let completa = match (c, &leido.version) {
                    (Componente::Ffmpeg, Some(_)) => {
                        self.version_completa_de_ffmpeg(leido.sha256.as_deref(), probador)
                    }
                    _ => None,
                };
                VersionInstalada {
                    componente: *c,
                    version: completa.or_else(|| leido.version_visible()),
                    ultima_comprobacion: leido.ultima_comprobacion,
                }
            })
            .collect()
    }

    /// Versión completa del ffmpeg instalado con la huella `sha256`, de la
    /// memoria si ya se preguntó por ese paquete.
    fn version_completa_de_ffmpeg(
        &self,
        sha256: Option<&str>,
        probador: &dyn ProbadorBinarios,
    ) -> Option<String> {
        let mut guardada = bloquear(&self.version_completa_ffmpeg);
        if let Some((huella, version)) = guardada.as_ref() {
            if huella.as_deref() == sha256 {
                return Some(version.clone());
            }
        }
        let binario = self.carpetas.binario(self.plataforma, Componente::Ffmpeg);
        let salida = probador
            .probar(&binario, Componente::Ffmpeg.argumentos_version())
            .ok()?;
        let version = version_ffmpeg::version_de_ffmpeg(&salida)?;
        *guardada = Some((sha256.map(String::from), version.clone()));
        Some(version)
    }

    /// Instala lo que falte y actualiza lo que toque (o todo si el modo es [`ModoDeComprobacion::Forzada`]).
    ///
    /// # Errores
    /// Solo si un componente que faltaba no se pudo instalar; queda también
    /// en el registro. Los fallos al actualizar componentes ya instalados se
    /// devuelven como [`ResultadoComprobacion::Fallida`] y se anotan.
    pub fn comprobar_actualizaciones(
        &self,
        modo: ModoDeComprobacion,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>> {
        let resultado =
            self.instalador(self.fuente.as_ref())
                .comprobar_todos(self.ahora(), modo, aviso);
        match &resultado {
            Ok(resultados) => {
                for (componente, r) in resultados {
                    if let ResultadoComprobacion::Fallida(error) = r {
                        self.registro.anotar(componente.identificador(), error);
                    }
                }
            }
            Err(error) => self.registro.anotar("preparación", error),
        }
        resultado
    }

    fn instalador<'a>(&'a self, fuente: &'a dyn FuenteDePaquetes) -> Instalador<'a> {
        Instalador::nuevo(
            fuente,
            self.dependencias.probador.as_ref(),
            self.dependencias.firmas.as_ref(),
            &self.configuracion,
            self.plataforma,
            &self.carpetas,
            &self.cerrojo,
        )
    }

    /// Rutas absolutas de las herramientas portables.
    pub fn rutas_herramientas(&self) -> RutasHerramientas {
        RutasHerramientas {
            carpeta_ffmpeg: self.carpetas.binarios().to_path_buf(),
            deno: self.carpetas.binario(self.plataforma, Componente::Deno),
            cache_ytdlp: self.carpetas.cache_ytdlp().to_path_buf(),
            archivo_rutas_finales: self
                .carpetas
                .temporales()
                .join(NOMBRE_ARCHIVO_RUTAS_FINALES),
        }
    }

    fn orden(&self, argumentos: Vec<std::ffi::OsString>) -> OrdenYtDlp {
        OrdenYtDlp {
            programa: self.carpetas.binario(self.plataforma, Componente::YtDlp),
            argumentos,
            cache_deno: self.carpetas.cache_deno().to_path_buf(),
        }
    }

    /// Orden completa de yt-dlp para una petición.
    pub fn orden_para(&self, peticion: &PeticionDescarga) -> OrdenYtDlp {
        self.orden(argumentos::construir(peticion, &self.rutas_herramientas()))
    }

    /// Consulta qué hay detrás de una URL: un vídeo con sus resoluciones
    /// reales o una lista con sus vídeos.
    ///
    /// # Errores
    /// Los del proceso o del análisis del JSON; también quedan en el
    /// registro.
    pub fn consultar(&self, url: &UrlVideo, control: &ControlProceso) -> Resultado<InfoConsulta> {
        let segundos = self.configuracion.general.segundos_maximos_de_consulta;
        let orden = self.orden(argumentos::construir_consulta(
            url,
            &self.rutas_herramientas(),
        ));
        let (resultado, vencido) = {
            let _permiso = self.tomar_cerrojo();
            con_tiempo_maximo(
                Duration::from_secs(segundos.get()),
                || {
                    // Si falla, el proceso ya había terminado.
                    let _ = control.detener();
                },
                || self.dependencias.ejecutor.consultar(&orden, control),
            )
        };
        let resultado = match resultado {
            Err(Error::Cancelada) if vencido => Err(Error::ConsultaSinRespuesta {
                segundos: segundos.get(),
            }),
            otro => otro,
        }
        .and_then(|texto| formatos::analizar(&texto));
        if let Err(error) = &resultado {
            self.registro.anotar("consulta", error);
        }
        resultado
    }

    /// Descarga un vídeo con yt-dlp y entrega su salida línea a línea.
    ///
    /// Mientras dura, ninguna actualización sustituye los binarios. Si se
    /// detiene con `control`, borra los archivos a medias de esta descarga.
    ///
    /// # Devuelve
    /// Las rutas finales de los archivos descargados y si yt-dlp los
    /// encontró ya hechos.
    ///
    /// # Errores
    /// Los de [`crate::proceso::ejecutar`] ([`Error::Cancelada`] si se detuvo);
    /// los que no son cancelación quedan también en el registro.
    pub fn descargar(
        &self,
        peticion: &PeticionDescarga,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Descargado> {
        self.descargar_con(peticion, &[], receptor, control)
    }

    /// Como [`Contexto::descargar`], con opciones de yt-dlp añadidas antes
    /// de la URL. Solo existe para las pruebas de integración
    /// (característica `pruebas-de-red`); el programa no añade ninguna.
    ///
    /// # Errores
    /// Los de [`Contexto::descargar`].
    #[cfg(feature = "pruebas-de-red")]
    pub fn descargar_con_opciones(
        &self,
        peticion: &PeticionDescarga,
        opciones_extra: &[OsString],
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Descargado> {
        self.descargar_con(peticion, opciones_extra, receptor, control)
    }

    /// Descarga con el nombre de siempre y, si yt-dlp dice que ya estaba
    /// pero el archivo salió de otra fuente según el historial, otra vez
    /// con el identificador del vídeo en el nombre.
    fn descargar_con(
        &self,
        peticion: &PeticionDescarga,
        opciones_extra: &[OsString],
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Descargado> {
        let primera = self.ejecutar_descarga(
            peticion,
            opciones_extra,
            Arc::clone(&receptor),
            control,
            NombreDeSalida::Titulo,
        )?;
        let otra_fuente = descargado::es_de_otra_fuente(
            &primera.archivos,
            peticion.url.como_texto(),
            bloquear(&self.historial).entradas(),
        );
        if !primera.ya_existia || !otra_fuente {
            return Ok(primera);
        }
        receptor(LineaSalida::Normal(
            crate::textos::MISMO_NOMBRE_DE_OTRA_FUENTE.to_string(),
        ));
        self.ejecutar_descarga(
            peticion,
            opciones_extra,
            receptor,
            control,
            NombreDeSalida::ConIdentificador,
        )
    }

    /// Una ejecución de yt-dlp para `peticion`, con el archivo nombrado
    /// según `nombre`.
    fn ejecutar_descarga(
        &self,
        peticion: &PeticionDescarga,
        opciones_extra: &[OsString],
        receptor: ReceptorLineas,
        control: &ControlProceso,
        nombre: NombreDeSalida,
    ) -> Resultado<Descargado> {
        let _permiso = self.tomar_cerrojo();
        let herramientas = self.rutas_herramientas();
        // Un archivo de rutas de una descarga anterior interrumpida no debe
        // mezclarse con esta; si no existe, no hay nada que borrar.
        let _ = fs::remove_file(&herramientas.archivo_rutas_finales);
        let destinos: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let ya_existia = Arc::new(AtomicBool::new(false));
        let receptor_con_destinos = receptor_de_la_descarga(
            receptor,
            herramientas.archivo_rutas_finales.clone(),
            Arc::clone(&destinos),
            Arc::clone(&ya_existia),
        );
        let resultado = self.dependencias.ejecutor.ejecutar(
            &self.orden(argumentos::construir_con(
                peticion,
                &herramientas,
                opciones_extra,
                nombre,
            )),
            receptor_con_destinos,
            control,
        );
        let finales = leer_rutas_finales(&herramientas.archivo_rutas_finales);
        let _ = fs::remove_file(&herramientas.archivo_rutas_finales);
        let descargado = Descargado {
            archivos: finales,
            ya_existia: ya_existia.load(Ordering::SeqCst),
        };
        let destinos = bloquear(&destinos).clone();
        self.cerrar_descarga(resultado, descargado, &destinos, peticion)
    }

    /// Termina una descarga según cómo acabó yt-dlp: si se canceló, borra
    /// los parciales de `destinos` dentro de su carpeta; si falló, lo anota.
    fn cerrar_descarga(
        &self,
        resultado: Resultado<()>,
        descargado: Descargado,
        destinos: &[PathBuf],
        peticion: &PeticionDescarga,
    ) -> Resultado<Descargado> {
        match resultado {
            Ok(()) => Ok(descargado),
            Err(Error::Cancelada) => {
                parciales::borrar(destinos, peticion.carpeta_destino.ruta());
                Err(Error::Cancelada)
            }
            Err(error) => {
                self.registro.anotar("descarga", &error);
                Err(error)
            }
        }
    }

    /// Copia de las entradas del historial, de la más antigua a la más
    /// reciente.
    pub fn historial(&self) -> Vec<EntradaHistorial> {
        bloquear(&self.historial).entradas().to_vec()
    }

    /// Añade una entrada al historial y lo guarda.
    ///
    /// # Errores
    /// [`Error::Disco`]; también queda en el registro.
    pub fn anotar_historial(&self, entrada: EntradaHistorial) -> Resultado<()> {
        let resultado = bloquear(&self.historial).anotar(entrada);
        self.anotar_si_falla("historial", &resultado);
        resultado
    }

    /// Vacía el historial.
    ///
    /// # Errores
    /// [`Error::Disco`]; también queda en el registro.
    pub fn borrar_historial(&self) -> Resultado<()> {
        let resultado = bloquear(&self.historial).borrar();
        self.anotar_si_falla("historial", &resultado);
        resultado
    }

    /// Abre una carpeta en el explorador del sistema.
    ///
    /// # Errores
    /// [`Error::LanzarProceso`]; también queda en el registro.
    pub fn abrir_carpeta(&self, carpeta: &Path) -> Resultado<()> {
        let resultado = self.dependencias.abridor.abrir(carpeta);
        self.anotar_si_falla("abrir carpeta", &resultado);
        resultado
    }

    /// Permiso de uso de los binarios: lo toman a la vez las consultas y la
    /// descarga, y mientras alguno lo tenga el instalador no los sustituye.
    /// Solo hay una descarga a la vez (la interfaz no lanza otra), así que
    /// el archivo de rutas finales sigue siendo único.
    fn tomar_cerrojo(&self) -> RwLockReadGuard<'_, ()> {
        crate::sincronizacion::leer(&self.cerrojo)
    }

    fn anotar_si_falla(&self, origen: &str, resultado: &Resultado<()>) {
        if let Err(error) = resultado {
            self.registro.anotar(origen, error);
        }
    }
}

/// El descargador HTTPS real, con los tiempos y topes de `configuracion`.
fn descargador(configuracion: &Configuracion) -> Box<dyn FuenteDePaquetes + Send + Sync> {
    Box::new(DescargadorHttps::nuevo(&configuracion.general))
}

/// Anota en el registro los avisos del arranque: el del historial y los
/// de la configuración.
fn anotar_avisos_de_arranque(
    registro: &ArchivoDeRegistro,
    aviso_historial: Option<&Error>,
    avisos_de_configuracion: &[config::AvisoDeConfiguracion],
) {
    if let Some(error) = aviso_historial {
        registro.anotar("historial", error);
    }
    for aviso in avisos_de_configuracion {
        registro.anotar_aviso(ORIGEN_AVISO_CONFIGURACION, aviso);
    }
}

/// Lo que la interfaz usa del servicio. [`Contexto`] es la implementación
/// real; las pruebas de la interfaz usan un servicio simulado, sin disco,
/// red ni procesos.
pub trait ServicioDeLaInterfaz {
    /// Ver [`Contexto::versiones`].
    fn versiones(&self) -> Vec<VersionInstalada>;
    /// Ver [`Contexto::historial`].
    fn historial(&self) -> Vec<EntradaHistorial>;
    /// Ver [`Contexto::aviso_historial`].
    fn aviso_historial(&self) -> Option<&Error>;
    /// Ver [`Contexto::avisos_de_configuracion`].
    fn avisos_de_configuracion(&self) -> &[config::AvisoDeConfiguracion];
    /// Carpeta del registro de errores.
    fn registro_de_errores(&self) -> &ArchivoDeRegistro;
    /// Ver [`Contexto::configuracion`].
    fn configuracion(&self) -> &Configuracion;
    /// Ver [`Contexto::faltan_componentes`].
    fn faltan_componentes(&self) -> bool;
    /// Ver [`Contexto::carpeta_destino_inicial`].
    fn carpeta_destino_inicial(&self) -> PathBuf;
    /// Ver [`Contexto::ahora`].
    fn ahora(&self) -> u64;
    /// Ver [`Contexto::comprobar_actualizaciones`].
    ///
    /// # Errores
    /// Los de [`Contexto::comprobar_actualizaciones`].
    fn comprobar_actualizaciones(
        &self,
        modo: ModoDeComprobacion,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>>;
    /// Ver [`Contexto::consultar`].
    ///
    /// # Errores
    /// Los de [`Contexto::consultar`].
    fn consultar(&self, url: &UrlVideo, control: &ControlProceso) -> Resultado<InfoConsulta>;
    /// Ver [`Contexto::descargar`].
    ///
    /// # Errores
    /// Los de [`Contexto::descargar`].
    fn descargar(
        &self,
        peticion: &PeticionDescarga,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Descargado>;
    /// Ver [`Contexto::anotar_historial`].
    ///
    /// # Errores
    /// Los de [`Contexto::anotar_historial`].
    fn anotar_historial(&self, entrada: EntradaHistorial) -> Resultado<()>;
    /// Ver [`Contexto::borrar_historial`].
    ///
    /// # Errores
    /// Los de [`Contexto::borrar_historial`].
    fn borrar_historial(&self) -> Resultado<()>;
    /// Ver [`Contexto::abrir_carpeta`].
    ///
    /// # Errores
    /// Los de [`Contexto::abrir_carpeta`].
    fn abrir_carpeta(&self, carpeta: &Path) -> Resultado<()>;
}

/// El servicio compartido entre la interfaz y sus hilos de trabajo.
pub type Servicio = Arc<dyn ServicioDeLaInterfaz + Send + Sync>;

impl ServicioDeLaInterfaz for Contexto {
    fn versiones(&self) -> Vec<VersionInstalada> {
        Contexto::versiones(self)
    }
    fn historial(&self) -> Vec<EntradaHistorial> {
        Contexto::historial(self)
    }
    fn aviso_historial(&self) -> Option<&Error> {
        Contexto::aviso_historial(self)
    }
    fn avisos_de_configuracion(&self) -> &[config::AvisoDeConfiguracion] {
        Contexto::avisos_de_configuracion(self)
    }
    fn registro_de_errores(&self) -> &ArchivoDeRegistro {
        &self.registro
    }
    fn configuracion(&self) -> &Configuracion {
        Contexto::configuracion(self)
    }
    fn faltan_componentes(&self) -> bool {
        Contexto::faltan_componentes(self)
    }
    fn carpeta_destino_inicial(&self) -> PathBuf {
        Contexto::carpeta_destino_inicial(self)
    }
    fn ahora(&self) -> u64 {
        Contexto::ahora(self)
    }
    fn comprobar_actualizaciones(
        &self,
        modo: ModoDeComprobacion,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>> {
        Contexto::comprobar_actualizaciones(self, modo, aviso)
    }
    fn consultar(&self, url: &UrlVideo, control: &ControlProceso) -> Resultado<InfoConsulta> {
        Contexto::consultar(self, url, control)
    }
    fn descargar(
        &self,
        peticion: &PeticionDescarga,
        receptor: ReceptorLineas,
        control: &ControlProceso,
    ) -> Resultado<Descargado> {
        Contexto::descargar(self, peticion, receptor, control)
    }
    fn anotar_historial(&self, entrada: EntradaHistorial) -> Resultado<()> {
        Contexto::anotar_historial(self, entrada)
    }
    fn borrar_historial(&self) -> Resultado<()> {
        Contexto::borrar_historial(self)
    }
    fn abrir_carpeta(&self, carpeta: &Path) -> Resultado<()> {
        Contexto::abrir_carpeta(self, carpeta)
    }
}

/// Receptor de las líneas de una descarga: anota en `destinos` los
/// archivos que yt-dlp va a escribir (para borrarlos si se detiene), marca
/// `ya_existia` si yt-dlp dice que el archivo ya estaba descargado y pasa a
/// `receptor` todas las líneas menos el aviso interno de que escribe en
/// `archivo_rutas_finales`.
fn receptor_de_la_descarga(
    receptor: ReceptorLineas,
    archivo_rutas_finales: PathBuf,
    destinos: Arc<Mutex<Vec<PathBuf>>>,
    ya_existia: Arc<AtomicBool>,
) -> ReceptorLineas {
    Arc::new(move |linea: LineaSalida| {
        let (LineaSalida::Normal(texto) | LineaSalida::Aviso(texto)) = &linea;
        if argumentos::es_linea_interna(texto, &archivo_rutas_finales) {
            return;
        }
        if let LineaSalida::Normal(texto) = &linea {
            if let Some(destino) = parciales::destino_en_linea(texto) {
                bloquear(&destinos).push(destino);
            }
            if descargado::anuncia_ya_descargado(texto) {
                ya_existia.store(true, Ordering::SeqCst);
            }
        }
        receptor(linea);
    })
}

/// Rutas anotadas por `--print-to-file`, una por línea.
fn leer_rutas_finales(archivo: &Path) -> Vec<PathBuf> {
    fs::read_to_string(archivo)
        .map(|texto| {
            texto
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Fuente que nunca descarga, para las consultas que no necesitan red.
struct FuenteSinRed;

impl FuenteDePaquetes for FuenteSinRed {
    fn descargar(
        &self,
        url: &config::UrlHttps,
        _destino: &mut dyn std::io::Write,
        _progreso: crate::instalador::descarga::AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        Err(Error::Red {
            url: url.como_texto().to_string(),
            detalle: String::new(),
        })
    }

    fn redireccion(&self, url: &config::UrlHttps) -> Resultado<Option<String>> {
        Err(Error::Red {
            url: url.como_texto().to_string(),
            detalle: String::new(),
        })
    }
}

#[cfg(test)]
mod pruebas;
