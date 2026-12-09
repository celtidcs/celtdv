//! Instalación y actualización automática de las dependencias externas
//! (yt-dlp, ffmpeg y deno) en la carpeta de binarios junto al ejecutable.
//!
//! La instalación inicial y la actualización siguen el mismo camino:
//! 1. Se decide si toca comprobar ([`decision::toca_comprobar`]).
//! 2. La etiqueta de la última publicación sale de la redirección de su
//!    página ([`publicaciones::etiqueta_de_la_redireccion`]), sin la API de
//!    GitHub.
//! 3. Se descarga la lista oficial de huellas de esa publicación y, si el
//!    publicador la firma, se comprueba su firma ([`firma`]); si no es
//!    válida, no se instala. Se elige el archivo ([`publicaciones::elegir`])
//!    y se toma su huella ([`lista_huellas::buscar`]); si falta, no se
//!    instala. Se decide si sustituye a lo instalado
//!    ([`decision::hay_que_actualizar`]).
//! 4. Se descarga el archivo a la carpeta de temporales calculando su sha256
//!    al vuelo; si no coincide, se borra y no se instala.
//! 5. Los binarios se escriben junto a los actuales con el sufijo
//!    [`SUFIJO_NUEVO`], se marcan como ejecutables (Linux) y se comprueba que
//!    ejecutan. Solo entonces, y si no hay una descarga de vídeo en curso
//!    (cerrojo), se sustituyen todos o ninguno ([`sustitucion::sustituir`]).
//!    Si algo falla, se borran los nuevos y se conservan los anteriores.
//! 6. Se guarda el estado (versión, huella y fecha de comprobación).

pub mod decision;
pub mod descarga;
pub mod estado;
pub mod extraccion;
pub mod firma;
pub mod huella;
pub mod lista_huellas;
pub mod publicaciones;
pub mod sustitucion;

use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, TryLockError};

use crate::config::{Configuracion, HuellaSha256, UrlHttps};
use crate::errores::{Error, Resultado};
use crate::plataforma::{Componente, FormatoPaquete, Plataforma};
use crate::rutas::CarpetasPortables;

use descarga::FuenteDePaquetes;
use estado::EstadoComponente;
use firma::VerificadorDeFirmas;
use huella::EscritorConHuella;
use publicaciones::Eleccion;
use sustitucion::ParNuevo;

/// Sufijo de los binarios recién extraídos que aún no han sustituido a los
/// que están en uso.
pub const SUFIJO_NUEVO: &str = ".nuevo";

/// Extensión de un paquete en descarga.
const EXTENSION_DESCARGA: &str = "descarga";

/// Extensión del tar intermedio al descomprimir un tar.xz.
const EXTENSION_TAR: &str = "tar";

/// Paso en puntos porcentuales entre dos avisos de progreso (el mismo que
/// mostraba la v0.2.0).
const PASO_PORCENTAJE: u64 = 10;

/// Bytes entre dos avisos cuando el servidor no anuncia el tamaño: 10 MB.
const PASO_BYTES_SIN_TOTAL: u64 = 10_000_000;

/// Bytes máximos de una lista de huellas o de su firma. La mayor de las
/// tres, la de yt-dlp, ocupa 1,6 KB y su firma 566 bytes (publicación
/// 2026.12.06); 1 MiB deja margen y no deja que una respuesta anómala llene
/// la memoria.
const BYTES_MAXIMOS_DE_LISTA: usize = 1024 * 1024;

/// Porcentaje completo.
const CIEN_POR_CIEN: u64 = 100;

/// Permisos Unix de los binarios instalados: lectura y ejecución para
/// todos y escritura solo para el propietario (rwxr-xr-x).
#[cfg(unix)]
const MODO_EJECUTABLE: u32 = 0o755;

/// Comprueba que un binario recién descargado ejecuta.
pub trait ProbadorBinarios {
    /// Ejecuta `binario` con `argumentos`, espera a que termine y devuelve
    /// lo que escribió en la salida estándar.
    ///
    /// # Errores
    /// [`Error::LanzarProceso`] o [`Error::ProcesoFallido`].
    fn probar(&self, binario: &Path, argumentos: &[&str]) -> Resultado<String>;
}

/// Hito de la preparación, para informar a la interfaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventoPreparacion {
    /// Se consulta la última publicación del componente.
    Comprobando(Componente),
    /// Empieza la descarga del componente.
    Descargando {
        componente: Componente,
        version: String,
    },
    /// Avance de la descarga, en porcentaje (si se conoce el total) o bytes.
    Progreso {
        componente: Componente,
        avance: Avance,
    },
    /// La huella coincide con la lista oficial.
    HuellaVerificada(Componente),
    /// Se están extrayendo los binarios.
    Extrayendo(Componente),
    /// Componente instalado o actualizado.
    Instalado(Componente),
}

impl EventoPreparacion {
    /// El componente al que se refiere el hito.
    pub fn componente(&self) -> Componente {
        match self {
            EventoPreparacion::Comprobando(c)
            | EventoPreparacion::HuellaVerificada(c)
            | EventoPreparacion::Extrayendo(c)
            | EventoPreparacion::Instalado(c) => *c,
            EventoPreparacion::Descargando { componente, .. }
            | EventoPreparacion::Progreso { componente, .. } => *componente,
        }
    }
}

/// Avance de una descarga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avance {
    /// Porcentaje completado.
    Porcentaje(u64),
    /// Bytes recibidos (el servidor no anunció el total).
    Bytes(u64),
}

/// Resultado de comprobar un componente.
#[derive(Debug)]
pub enum ResultadoComprobacion {
    /// No tocaba comprobar todavía (intervalo no cumplido).
    NoTocaba,
    /// La versión instalada es la última.
    AlDia,
    /// Se instaló o actualizó.
    Actualizado {
        anterior: Option<String>,
        nueva: String,
    },
    /// Había versión nueva, pero había una descarga de vídeo en curso; se
    /// conserva la anterior y se reintentará.
    Pospuesta,
    /// La comprobación o la actualización fallaron (por ejemplo, sin red);
    /// se sigue con lo instalado.
    Fallida(Error),
}

/// Decide si hay que avisar del progreso y con qué valor.
///
/// Lógica pura. Se avisa cada [`PASO_PORCENTAJE`] puntos si se conoce el
/// total, o cada [`PASO_BYTES_SIN_TOTAL`] bytes si no. El 100 % se avisa
/// siempre una vez, aunque llegue en un salto menor que el paso (defecto de
/// la v0.2.0, que podía no mostrarlo).
pub fn avance_a_notificar(
    ultimo: Option<Avance>,
    recibidos: u64,
    total: Option<u64>,
) -> Option<Avance> {
    match total.filter(|t| *t > 0) {
        Some(t) => {
            let porcentaje = (recibidos.saturating_mul(CIEN_POR_CIEN) / t).min(CIEN_POR_CIEN);
            let anterior = match ultimo {
                Some(Avance::Porcentaje(p)) => p,
                _ => 0,
            };
            let paso_cumplido = porcentaje >= anterior + PASO_PORCENTAJE;
            let completo_nuevo = porcentaje == CIEN_POR_CIEN && anterior < CIEN_POR_CIEN;
            (paso_cumplido || completo_nuevo).then_some(Avance::Porcentaje(porcentaje))
        }
        None => {
            let anterior = match ultimo {
                Some(Avance::Bytes(b)) => b,
                _ => 0,
            };
            (recibidos >= anterior + PASO_BYTES_SIN_TOTAL).then_some(Avance::Bytes(recibidos))
        }
    }
}

/// Crea todas las carpetas portables.
///
/// # Errores
/// [`Error::CrearCarpeta`].
pub fn crear_carpetas(carpetas: &CarpetasPortables) -> Resultado<()> {
    for carpeta in carpetas.todas() {
        fs::create_dir_all(carpeta).map_err(|origen| Error::CrearCarpeta {
            ruta: carpeta.to_path_buf(),
            origen,
        })?;
    }
    Ok(())
}

/// Instalador y actualizador, con sus dependencias inyectadas.
pub struct Instalador<'a> {
    fuente: &'a dyn FuenteDePaquetes,
    probador: &'a dyn ProbadorBinarios,
    firmas: &'a dyn VerificadorDeFirmas,
    configuracion: &'a Configuracion,
    plataforma: Plataforma,
    carpetas: &'a CarpetasPortables,
    cerrojo: &'a Mutex<()>,
}

impl<'a> Instalador<'a> {
    /// Crea el instalador.
    ///
    /// # Parámetros
    /// - `fuente`: origen de los archivos (HTTPS en producción).
    /// - `probador`: comprueba que un binario nuevo ejecuta.
    /// - `firmas`: comprueba la firma de las listas de huellas
    ///   ([`firma::FirmasOficiales`] en producción).
    /// - `configuracion`: orígenes de los componentes.
    /// - `plataforma`: plataforma de destino.
    /// - `carpetas`: carpetas portables.
    /// - `cerrojo`: lo tiene tomado quien usa los binarios (una descarga de
    ///   vídeo); mientras esté tomado no se sustituye nada.
    pub fn nuevo(
        fuente: &'a dyn FuenteDePaquetes,
        probador: &'a dyn ProbadorBinarios,
        firmas: &'a dyn VerificadorDeFirmas,
        configuracion: &'a Configuracion,
        plataforma: Plataforma,
        carpetas: &'a CarpetasPortables,
        cerrojo: &'a Mutex<()>,
    ) -> Self {
        Self {
            fuente,
            probador,
            firmas,
            configuracion,
            plataforma,
            carpetas,
            cerrojo,
        }
    }

    /// Indica si `componente` está instalado: tiene versión registrada y
    /// todos sus binarios existen.
    pub fn esta_instalado(&self, componente: Componente) -> bool {
        let estado = estado::leer(self.carpetas.binarios(), componente);
        self.instalado_segun(&estado, componente)
    }

    fn instalado_segun(&self, estado: &EstadoComponente, componente: Componente) -> bool {
        estado.version.is_some()
            && self
                .plataforma
                .binarios(componente)
                .iter()
                .all(|b| self.carpetas.binarios().join(b.nombre_instalado).is_file())
    }

    /// Comprueba todos los componentes: crea las carpetas, instala lo que
    /// falte y actualiza lo que toque.
    ///
    /// # Parámetros
    /// - `ahora`: segundos Unix actuales.
    /// - `forzar`: ignora el intervalo entre comprobaciones.
    /// - `aviso`: recibe cada hito.
    ///
    /// # Errores
    /// Solo si un componente que no estaba instalado no se puede instalar;
    /// los fallos con componentes ya instalados se devuelven como
    /// [`ResultadoComprobacion::Fallida`].
    pub fn comprobar_todos(
        &self,
        ahora: u64,
        forzar: bool,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>> {
        crear_carpetas(self.carpetas)?;
        let mut resultados = Vec::new();
        for componente in Componente::TODOS {
            resultados.push((
                componente,
                self.comprobar(componente, ahora, forzar, aviso)?,
            ));
        }
        Ok(resultados)
    }

    /// Comprueba un componente y lo instala o actualiza si toca.
    ///
    /// # Errores
    /// Solo si no estaba instalado y no se ha podido instalar.
    pub fn comprobar(
        &self,
        componente: Componente,
        ahora: u64,
        forzar: bool,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<ResultadoComprobacion> {
        let estado = estado::leer(self.carpetas.binarios(), componente);
        let instalado = self.instalado_segun(&estado, componente);
        let origen = self.configuracion.componentes.de(componente);
        let toca = decision::toca_comprobar(
            instalado,
            estado.ultima_comprobacion,
            ahora,
            origen.segundos_entre_comprobaciones(),
            forzar,
        );
        if !toca {
            return Ok(ResultadoComprobacion::NoTocaba);
        }
        aviso(EventoPreparacion::Comprobando(componente));
        match self.buscar_e_instalar(componente, &estado, instalado, ahora, aviso) {
            Ok(resultado) => Ok(resultado),
            Err(error) if instalado => Ok(ResultadoComprobacion::Fallida(error)),
            Err(error) => Err(error),
        }
    }

    fn buscar_e_instalar(
        &self,
        componente: Componente,
        estado: &EstadoComponente,
        instalado: bool,
        ahora: u64,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<ResultadoComprobacion> {
        let (eleccion, huella_oficial) = self.buscar_publicacion(componente)?;
        let instalada = estado.version.as_deref().filter(|_| instalado);
        let instalada_con_huella = instalada.map(|v| (v, estado.sha256.as_deref()));
        // Un componente con lista firmada no vuelve nunca atrás: ni a una
        // versión anterior ni a la misma con otro archivo, aunque la firma
        // sea válida (una lista antigua bien firmada sigue siéndolo).
        let actualizar = if firma::clave_exigida(componente).is_some() {
            decision::es_posterior(instalada, &eleccion.etiqueta)
        } else {
            decision::hay_que_actualizar(
                instalada_con_huella,
                &eleccion.etiqueta,
                huella_oficial.como_texto(),
            )
        };
        if !actualizar {
            // Con la misma etiqueta y la misma huella es el mismo archivo
            // oficial, cuyo nombre se anota si el estado aún no lo tenía.
            let mismo_archivo = instalada_con_huella
                == Some((
                    eleccion.etiqueta.as_str(),
                    Some(huella_oficial.como_texto()),
                ));
            let al_dia = EstadoComponente {
                ultima_comprobacion: Some(ahora),
                archivo: if mismo_archivo {
                    Some(eleccion.archivo.clone())
                } else {
                    estado.archivo.clone()
                },
                ..estado.clone()
            };
            estado::escribir(self.carpetas.binarios(), componente, &al_dia)?;
            return Ok(ResultadoComprobacion::AlDia);
        }
        let nuevo_estado = EstadoComponente {
            version: Some(eleccion.etiqueta.clone()),
            sha256: Some(huella_oficial.como_texto().to_string()),
            ultima_comprobacion: Some(ahora),
            archivo: Some(eleccion.archivo.clone()),
        };
        let version_nueva = nuevo_estado
            .version_visible()
            .unwrap_or_else(|| eleccion.etiqueta.clone());
        aviso(EventoPreparacion::Descargando {
            componente,
            version: version_nueva.clone(),
        });
        let nuevos = self.preparar_nuevos(componente, &eleccion, &huella_oficial, aviso)?;
        if let Err(error) = self.probar_nuevos(componente, &nuevos, &eleccion.etiqueta) {
            borrar_nuevos(&nuevos);
            return Err(error);
        }
        let Some(_permiso) = tomar_cerrojo(self.cerrojo) else {
            borrar_nuevos(&nuevos);
            return Ok(ResultadoComprobacion::Pospuesta);
        };
        if let Err(error) = sustitucion::sustituir(&sustitucion::DiscoReal, &nuevos) {
            borrar_nuevos(&nuevos);
            return Err(error);
        }
        estado::escribir(self.carpetas.binarios(), componente, &nuevo_estado)?;
        aviso(EventoPreparacion::Instalado(componente));
        Ok(ResultadoComprobacion::Actualizado {
            anterior: instalada.and_then(|_| estado.version_visible()),
            nueva: version_nueva,
        })
    }

    /// Averigua la última publicación por la redirección de su página, lee
    /// su lista oficial de huellas (con la firma comprobada si el publicador
    /// firma) y elige el archivo y su huella.
    fn buscar_publicacion(&self, componente: Componente) -> Resultado<(Eleccion, HuellaSha256)> {
        let origen = self.configuracion.componentes.de(componente);
        let destino = self.fuente.redireccion(origen.pagina_ultima.como_url())?;
        let etiqueta = publicaciones::etiqueta_de_la_redireccion(origen, destino.as_deref())?;
        let publicacion = publicaciones::publicacion(origen, self.plataforma, etiqueta)?;
        let lista = self.lista_oficial(componente, &publicacion.url_lista_huellas)?;
        let eleccion = publicaciones::elegir(origen, self.plataforma, &publicacion, &lista)?;
        let huella = lista_huellas::buscar(&lista, &eleccion.archivo, origen.formato_huellas)
            .ok_or_else(|| Error::HuellaAusenteEnLista {
                lista: publicacion.url_lista_huellas.como_texto().to_string(),
                archivo: eleccion.archivo.clone(),
            })?;
        Ok((eleccion, huella))
    }

    /// Descarga la lista oficial de huellas. Si el publicador del componente
    /// firma sus listas ([`firma::clave_exigida`]), descarga también la firma
    /// y la comprueba: sin firma válida no hay lista (falla cerrada).
    fn lista_oficial(&self, componente: Componente, url: &UrlHttps) -> Resultado<String> {
        let lista = descargar_pequeno(self.fuente, url)?;
        if let Some(clave) = firma::clave_exigida(componente) {
            let url_firma =
                UrlHttps::try_from(format!("{}{}", url.como_texto(), firma::SUFIJO_DE_FIRMA))?;
            let bytes_firma = descargar_pequeno(self.fuente, &url_firma)?;
            self.firmas
                .verificar(&clave, &lista, &bytes_firma)
                .map_err(|motivo| Error::FirmaNoValida {
                    lista: url.como_texto().to_string(),
                    motivo,
                })?;
        }
        String::from_utf8(lista).map_err(|e| Error::RespuestaApiNoValida {
            url: url.como_texto().to_string(),
            detalle: e.to_string(),
        })
    }

    /// Descarga, verifica y extrae los binarios con el sufijo
    /// [`SUFIJO_NUEVO`]. El paquete descargado se borra siempre.
    fn preparar_nuevos(
        &self,
        componente: Componente,
        eleccion: &Eleccion,
        huella_oficial: &HuellaSha256,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<ParNuevo>> {
        let ruta_paquete = self.carpetas.temporales().join(format!(
            "{}.{EXTENSION_DESCARGA}",
            componente.identificador()
        ));
        let mut ultimo = None;
        let mut progreso = |recibidos: u64, total: Option<u64>| {
            if let Some(avance) = avance_a_notificar(ultimo, recibidos, total) {
                ultimo = Some(avance);
                aviso(EventoPreparacion::Progreso { componente, avance });
            }
        };
        descargar_y_verificar(
            self.fuente,
            &eleccion.url_archivo,
            huella_oficial,
            &ruta_paquete,
            &mut progreso,
        )?;
        aviso(EventoPreparacion::HuellaVerificada(componente));
        let resultado = self.colocar_nuevos(&ruta_paquete, componente, aviso);
        borrar_si_existe(&ruta_paquete)?;
        resultado
    }

    /// Coloca los binarios del paquete verificado junto a los actuales, con
    /// el sufijo [`SUFIJO_NUEVO`], y los marca como ejecutables. Si algo
    /// falla, borra los que haya escrito.
    fn colocar_nuevos(
        &self,
        ruta_paquete: &Path,
        componente: Componente,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<ParNuevo>> {
        let esperados = self.plataforma.binarios(componente);
        let destino = self.carpetas.binarios();
        let pares: Vec<ParNuevo> = esperados
            .iter()
            .map(|b| ParNuevo {
                nuevo: extraccion::ruta_destino(destino, b, SUFIJO_NUEVO),
                definitivo: extraccion::ruta_destino(destino, b, ""),
            })
            .collect();
        let resultado = match self.plataforma.formato_paquete(componente) {
            FormatoPaquete::Ejecutable => copiar_ejecutable(ruta_paquete, &pares),
            FormatoPaquete::Zip => {
                aviso(EventoPreparacion::Extrayendo(componente));
                extraccion::extraer_de_zip(ruta_paquete, destino, esperados, SUFIJO_NUEVO)
            }
            FormatoPaquete::TarXz => {
                aviso(EventoPreparacion::Extrayendo(componente));
                extraer_de_tar_xz(ruta_paquete, destino, esperados)
            }
        }
        .and_then(|escritos| escritos.iter().try_for_each(|r| marcar_ejecutable(r)));
        if let Err(error) = resultado {
            borrar_nuevos(&pares);
            return Err(error);
        }
        Ok(pares)
    }

    /// Comprueba que cada binario nuevo ejecuta.
    /// Ejecuta cada binario nuevo. Si el componente tiene lista firmada, la
    /// versión que dice el binario tiene que ser la etiqueta de la
    /// publicación pedida: la firma cubre la lista, no la versión.
    fn probar_nuevos(
        &self,
        componente: Componente,
        nuevos: &[ParNuevo],
        etiqueta: &str,
    ) -> Resultado<()> {
        nuevos.iter().try_for_each(|par| {
            let salida = self
                .probador
                .probar(&par.nuevo, componente.argumentos_version())?;
            if firma::clave_exigida(componente).is_some()
                && !decision::version_coincide(&salida, etiqueta)
            {
                return Err(Error::VersionDistinta {
                    programa: par.nuevo.clone(),
                    esperada: etiqueta.to_string(),
                    obtenida: salida.trim().to_string(),
                });
            }
            Ok(())
        })
    }
}

/// Copia un paquete que ya es el ejecutable a su ruta con sufijo.
fn copiar_ejecutable(ruta_paquete: &Path, pares: &[ParNuevo]) -> Resultado<Vec<PathBuf>> {
    pares
        .iter()
        .map(|par| {
            fs::copy(ruta_paquete, &par.nuevo)
                .map(|_| par.nuevo.clone())
                .map_err(|origen| Error::Disco {
                    ruta: par.nuevo.clone(),
                    origen,
                })
        })
        .collect()
}

/// Descomprime el xz a un tar intermedio, extrae y borra el intermedio.
fn extraer_de_tar_xz(
    ruta_paquete: &Path,
    destino: &Path,
    esperados: &[crate::plataforma::BinarioEsperado],
) -> Resultado<Vec<PathBuf>> {
    let ruta_tar = ruta_paquete.with_extension(EXTENSION_TAR);
    let resultado = extraccion::descomprimir_xz(ruta_paquete, &ruta_tar)
        .and_then(|()| extraccion::extraer_de_tar(&ruta_tar, destino, esperados, SUFIJO_NUEVO));
    borrar_si_existe(&ruta_tar)?;
    resultado
}

/// Intenta tomar el cerrojo sin esperar. Un cerrojo envenenado (un hilo
/// que lo tenía terminó con pánico) se considera libre: el dato protegido
/// es `()` y no puede quedar incoherente.
fn tomar_cerrojo(cerrojo: &Mutex<()>) -> Option<MutexGuard<'_, ()>> {
    match cerrojo.try_lock() {
        Ok(permiso) => Some(permiso),
        Err(TryLockError::Poisoned(envenenado)) => Some(envenenado.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Descarga un archivo pequeño (una lista de huellas o su firma) en
/// memoria, como mucho [`BYTES_MAXIMOS_DE_LISTA`].
fn descargar_pequeno(fuente: &dyn FuenteDePaquetes, url: &UrlHttps) -> Resultado<Vec<u8>> {
    let mut destino = EscritorAcotado {
        bytes: Vec::new(),
        maximo: BYTES_MAXIMOS_DE_LISTA,
    };
    fuente.descargar(url, &mut destino, &mut |_, _| {})?;
    Ok(destino.bytes)
}

/// Escritor en memoria que falla al pasar de `maximo` bytes.
struct EscritorAcotado {
    bytes: Vec<u8>,
    maximo: usize,
}

impl io::Write for EscritorAcotado {
    fn write(&mut self, datos: &[u8]) -> io::Result<usize> {
        if self.bytes.len().saturating_add(datos.len()) > self.maximo {
            return Err(io::Error::other("la lista supera el tamaño máximo"));
        }
        self.bytes.extend_from_slice(datos);
        Ok(datos.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Descarga `url` en `ruta_destino` y comprueba su huella.
///
/// Si la huella no coincide, o la descarga falla a medias, el archivo se
/// borra antes de devolver el error.
///
/// # Errores
/// Los de la fuente, [`Error::Disco`] y [`Error::HuellaNoCoincide`].
pub fn descargar_y_verificar(
    fuente: &dyn FuenteDePaquetes,
    url: &UrlHttps,
    huella_esperada: &HuellaSha256,
    ruta_destino: &Path,
    progreso: &mut dyn FnMut(u64, Option<u64>),
) -> Resultado<()> {
    let resultado =
        descargar_con_huella(fuente, url, ruta_destino, progreso).and_then(|obtenida| {
            if huella::coincide(huella_esperada, &obtenida) {
                Ok(())
            } else {
                Err(Error::HuellaNoCoincide {
                    archivo: ruta_destino.to_path_buf(),
                    esperada: huella_esperada.como_texto().to_string(),
                    obtenida,
                })
            }
        });
    if resultado.is_err() {
        borrar_si_existe(ruta_destino)?;
    }
    resultado
}

/// Descarga a disco calculando la huella al vuelo.
fn descargar_con_huella(
    fuente: &dyn FuenteDePaquetes,
    url: &UrlHttps,
    ruta_destino: &Path,
    progreso: &mut dyn FnMut(u64, Option<u64>),
) -> Resultado<String> {
    let error_disco = |origen: io::Error| Error::Disco {
        ruta: ruta_destino.to_path_buf(),
        origen,
    };
    let archivo = File::create(ruta_destino).map_err(error_disco)?;
    let mut escritor = EscritorConHuella::nuevo(BufWriter::new(archivo));
    fuente.descargar(url, &mut escritor, progreso)?;
    escritor.terminar().map_err(error_disco)
}

/// Da permisos de ejecución en Unix; en Windows no hace nada.
#[cfg(unix)]
fn marcar_ejecutable(ruta: &Path) -> Resultado<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(ruta, fs::Permissions::from_mode(MODO_EJECUTABLE)).map_err(|origen| {
        Error::Disco {
            ruta: ruta.to_path_buf(),
            origen,
        }
    })
}

/// Da permisos de ejecución en Unix; en Windows no hace nada.
#[cfg(not(unix))]
fn marcar_ejecutable(_ruta: &Path) -> Resultado<()> {
    Ok(())
}

/// Borra los binarios nuevos que no llegaron a sustituir a los anteriores.
/// Es limpieza de algo que ya ha fallado: si un borrado falla, se ignora y
/// el archivo se sobrescribirá en el próximo intento.
fn borrar_nuevos(pares: &[ParNuevo]) {
    for par in pares {
        let _ = borrar_si_existe(&par.nuevo);
    }
}

/// Borra un archivo si existe.
fn borrar_si_existe(ruta: &Path) -> Resultado<()> {
    match fs::remove_file(ruta) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(origen) => Err(Error::Disco {
            ruta: ruta.to_path_buf(),
            origen,
        }),
    }
}

#[cfg(test)]
mod pruebas;
