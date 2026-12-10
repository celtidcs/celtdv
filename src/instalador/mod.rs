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

mod archivos;
pub mod decision;
pub use decision::ModoDeComprobacion;
pub mod descarga;
mod descarga_verificada;
pub mod estado;
pub mod extraccion;
pub mod firma;
pub mod huella;
pub mod lista_huellas;
mod progreso;
pub mod publicaciones;
pub mod sustitucion;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockWriteGuard};

use crate::config::{Configuracion, HuellaSha256, UrlHttps};
use crate::errores::{Error, Resultado};
use crate::plataforma::{Componente, FormatoPaquete, Plataforma};
use crate::rutas::CarpetasPortables;

use descarga::FuenteDePaquetes;
use estado::EstadoComponente;
use firma::VerificadorDeFirmas;
use publicaciones::Eleccion;
use sustitucion::ParNuevo;

use archivos::{borrar_nuevos, borrar_si_existe, marcar_ejecutable, tras_limpiar};
use descarga_verificada::descargar_pequeno;
pub use descarga_verificada::descargar_y_verificar;
#[cfg(test)]
use descarga_verificada::BYTES_MAXIMOS_DE_LISTA;
#[cfg(test)]
use progreso::PASO_BYTES_SIN_TOTAL;
pub use progreso::{avance_a_notificar, Avance};

/// Sufijo de los binarios recién extraídos que aún no han sustituido a los
/// que están en uso.
pub const SUFIJO_NUEVO: &str = ".nuevo";

/// Extensión de un paquete en descarga.
const EXTENSION_DESCARGA: &str = "descarga";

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

/// Instalador y actualizador, con sus dependencias inyectadas.
pub struct Instalador<'a> {
    fuente: &'a dyn FuenteDePaquetes,
    probador: &'a dyn ProbadorBinarios,
    firmas: &'a dyn VerificadorDeFirmas,
    configuracion: &'a Configuracion,
    plataforma: Plataforma,
    carpetas: &'a CarpetasPortables,
    cerrojo: &'a RwLock<()>,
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
    /// - `cerrojo`: lo toman para leer quienes usan los binarios (consultas y la
    ///   descarga); mientras alguno lo tenga no se sustituye nada.
    pub fn nuevo(
        fuente: &'a dyn FuenteDePaquetes,
        probador: &'a dyn ProbadorBinarios,
        firmas: &'a dyn VerificadorDeFirmas,
        configuracion: &'a Configuracion,
        plataforma: Plataforma,
        carpetas: &'a CarpetasPortables,
        cerrojo: &'a RwLock<()>,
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
    /// - `modo`: si se respeta el intervalo entre comprobaciones.
    /// - `aviso`: recibe cada hito.
    ///
    /// # Errores
    /// Solo si un componente que no estaba instalado no se puede instalar;
    /// los fallos con componentes ya instalados se devuelven como
    /// [`ResultadoComprobacion::Fallida`].
    pub fn comprobar_todos(
        &self,
        ahora: u64,
        modo: ModoDeComprobacion,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<Vec<(Componente, ResultadoComprobacion)>> {
        self.carpetas.crear()?;
        let mut resultados = Vec::new();
        for componente in Componente::TODOS {
            resultados.push((componente, self.comprobar(componente, ahora, modo, aviso)?));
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
        modo: ModoDeComprobacion,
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
            modo,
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
        let disponible = decision::Disponible {
            etiqueta: &eleccion.etiqueta,
            archivo: &eleccion.archivo,
            huella: huella_oficial.como_texto(),
        };
        let firmada = firma::clave_exigida(componente).is_some();
        let nuevo_estado = match decision::accion(estado, instalado, disponible, firmada, ahora) {
            decision::Accion::AlDia(al_dia) => {
                estado::escribir(self.carpetas.binarios(), componente, &al_dia)?;
                return Ok(ResultadoComprobacion::AlDia);
            }
            decision::Accion::Instalar(nuevo) => nuevo,
        };
        let version_nueva = nuevo_estado
            .version_visible()
            .unwrap_or_else(|| eleccion.etiqueta.clone());
        aviso(EventoPreparacion::Descargando {
            componente,
            version: version_nueva.clone(),
        });
        if !self.sustituir_por_nuevos(componente, &eleccion, &huella_oficial, aviso)? {
            return Ok(ResultadoComprobacion::Pospuesta);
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
        let colocados = self.colocar_nuevos(&ruta_paquete, componente, aviso);
        tras_limpiar(colocados, borrar_si_existe(&ruta_paquete), |pares| {
            borrar_nuevos(pares);
        })
    }

    /// Descarga, coloca y prueba los binarios nuevos y, si nadie usa los
    /// actuales, los sustituye. Devuelve `false`, sin sustituir nada, si
    /// una consulta o una descarga los está usando. Si algo falla, borra
    /// los nuevos.
    fn sustituir_por_nuevos(
        &self,
        componente: Componente,
        eleccion: &Eleccion,
        huella_oficial: &HuellaSha256,
        aviso: &mut dyn FnMut(EventoPreparacion),
    ) -> Resultado<bool> {
        let nuevos = self.preparar_nuevos(componente, eleccion, huella_oficial, aviso)?;
        if let Err(error) = self.probar_nuevos(componente, &nuevos, &eleccion.etiqueta) {
            borrar_nuevos(&nuevos);
            return Err(error);
        }
        let Some(_permiso) = tomar_cerrojo(self.cerrojo) else {
            borrar_nuevos(&nuevos);
            return Ok(false);
        };
        if let Err(error) = sustitucion::sustituir(&sustitucion::DiscoReal, &nuevos) {
            borrar_nuevos(&nuevos);
            return Err(error);
        }
        Ok(true)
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
        let destino = self.carpetas.binarios();
        let pares: Vec<ParNuevo> = self
            .plataforma
            .binarios(componente)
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
                self.extraer(extraccion::extraer_de_zip, ruta_paquete, componente)
            }
            FormatoPaquete::TarXz => {
                aviso(EventoPreparacion::Extrayendo(componente));
                self.extraer(extraccion::extraer_de_tar_xz, ruta_paquete, componente)
            }
        }
        .and_then(|escritos| escritos.iter().try_for_each(|r| marcar_ejecutable(r)));
        if let Err(error) = resultado {
            borrar_nuevos(&pares);
            return Err(error);
        }
        Ok(pares)
    }

    /// Extrae con `extraer` (zip o tar.xz) los binarios del componente,
    /// con el sufijo [`SUFIJO_NUEVO`] y el tope de tamaño de la
    /// configuración.
    fn extraer(
        &self,
        extraer: extraccion::Extractor,
        ruta_paquete: &Path,
        componente: Componente,
    ) -> Resultado<Vec<PathBuf>> {
        extraer(
            ruta_paquete,
            self.carpetas.binarios(),
            self.plataforma.binarios(componente),
            SUFIJO_NUEVO,
            self.configuracion.general.bytes_maximos_por_binario(),
        )
    }

    /// Comprueba que cada binario nuevo ejecuta. Si el componente tiene lista firmada, la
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

/// Intenta tomar el cerrojo para sustituir los binarios, sin esperar (ver
/// [`crate::sincronizacion::intentar_escribir`]): no se puede mientras una
/// consulta o una descarga los usa.
fn tomar_cerrojo(cerrojo: &RwLock<()>) -> Option<RwLockWriteGuard<'_, ()>> {
    crate::sincronizacion::intentar_escribir(cerrojo)
}

#[cfg(test)]
mod pruebas;
