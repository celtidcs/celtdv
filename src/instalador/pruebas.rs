//! Pruebas del flujo de instalación y actualización con una fuente y un
//! probador simulados (sin red ni procesos).

use std::collections::HashMap;
use std::io::Write;

use sha2::{Digest, Sha256};

use super::descarga::AvisoProgreso;
use super::firma::lector::FalloDeFirma;
use super::firma::{ClaveFijada, HUELLA_DE_YT_DLP};
use super::*;
use crate::config::{por_defecto, Configuracion, UrlHttps};

/// Instante de referencia: 2026-12-06 00:00:00 UTC.
const AHORA: u64 = 1_796_515_200;
/// Un día en segundos.
const DIA: u64 = 86_400;
const ULTIMA_YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest";
const ETIQUETA_YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/tag";
const BASE_YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/download";
/// Marca de la firma simulada: la firma de una lista es la marca seguida de
/// la lista.
const MARCA_DE_FIRMA: &[u8] = b"firmada por yt-dlp:";

/// Fuente simulada: devuelve el contenido registrado para cada dirección o
/// un error de red si no hay ninguno, y las redirecciones registradas.
#[derive(Default)]
struct FuenteSimulada {
    contenidos: HashMap<String, Vec<u8>>,
    redirecciones: HashMap<String, String>,
}

impl FuenteSimulada {
    fn con(mut self, url: &str, contenido: &[u8]) -> Self {
        self.contenidos.insert(url.to_string(), contenido.to_vec());
        self
    }

    fn redirige(mut self, url: &str, destino: &str) -> Self {
        self.redirecciones
            .insert(url.to_string(), destino.to_string());
        self
    }
}

/// Firma simulada de `lista`.
fn firmar(lista: &[u8]) -> Vec<u8> {
    [MARCA_DE_FIRMA, lista].concat()
}

/// Verificador simulado: acepta la firma de [`firmar`] hecha para la clave
/// de yt-dlp.
struct FirmasSimuladas;

impl VerificadorDeFirmas for FirmasSimuladas {
    fn verificar(
        &self,
        clave: &ClaveFijada,
        lista: &[u8],
        firma: &[u8],
    ) -> Result<(), FalloDeFirma> {
        if clave.huella != HUELLA_DE_YT_DLP {
            return Err(FalloDeFirma::EmisorDistinto);
        }
        if firma != firmar(lista) {
            return Err(FalloDeFirma::NoCoincide);
        }
        Ok(())
    }
}

impl FuenteDePaquetes for FuenteSimulada {
    fn descargar(
        &self,
        url: &UrlHttps,
        destino: &mut dyn Write,
        progreso: AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        let Some(contenido) = self.contenidos.get(url.como_texto()) else {
            return Err(Error::Red {
                url: url.como_texto().to_string(),
                detalle: "sin conexión (simulado)".into(),
            });
        };
        destino
            .write_all(contenido)
            .map_err(|origen| Error::EscribirDescarga {
                url: url.como_texto().to_string(),
                origen,
            })?;
        let total = contenido.len() as u64;
        progreso(total, Some(total));
        Ok(total)
    }

    fn redireccion(&self, url: &UrlHttps) -> Resultado<Option<String>> {
        match self.redirecciones.get(url.como_texto()) {
            Some(destino) => Ok(Some(destino.clone())),
            None if self.contenidos.is_empty() => Err(Error::Red {
                url: url.como_texto().to_string(),
                detalle: "sin conexión (simulado)".into(),
            }),
            None => Ok(None),
        }
    }
}

/// Probador simulado: acepta o rechaza todos los binarios. Al aceptar,
/// devuelve como salida de `--version` el contenido del binario simulado,
/// que en estas pruebas es la versión de su publicación.
struct ProbadorSimulado(bool);

impl ProbadorBinarios for ProbadorSimulado {
    fn probar(&self, binario: &Path, _argumentos: &[&str]) -> Resultado<String> {
        if self.0 {
            fs::read(binario)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .map_err(|origen| Error::Disco {
                    ruta: binario.to_path_buf(),
                    origen,
                })
        } else {
            Err(Error::ProcesoFallido {
                programa: binario.to_path_buf(),
                codigo: Some(1),
                ultimo_error: None,
            })
        }
    }
}

fn sha256(datos: &[u8]) -> String {
    Sha256::digest(datos)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Fuente con la última publicación de yt-dlp, con su lista firmada, sin
/// el binario.
fn publicacion_ytdlp(etiqueta: &str, lista: &str) -> FuenteSimulada {
    let url_lista = format!("{BASE_YTDLP}/{etiqueta}/SHA2-256SUMS");
    FuenteSimulada::default()
        .redirige(ULTIMA_YTDLP, &format!("{ETIQUETA_YTDLP}/{etiqueta}"))
        .con(&url_lista, lista.as_bytes())
        .con(&format!("{url_lista}.sig"), &firmar(lista.as_bytes()))
}

/// Lista de huellas de yt-dlp con `huella` para el binario de Linux.
fn lista_ytdlp(huella: &str) -> String {
    format!("{huella}  yt-dlp_linux\n{}  yt-dlp.exe\n", "0".repeat(64))
}

/// Fuente con una publicación de yt-dlp para Linux.
fn fuente_ytdlp(etiqueta: &str, binario: &[u8], huella: &str) -> FuenteSimulada {
    publicacion_ytdlp(etiqueta, &lista_ytdlp(huella))
        .con(&format!("{BASE_YTDLP}/{etiqueta}/yt-dlp_linux"), binario)
}

struct Escenario {
    _temporal: tempfile::TempDir,
    configuracion: Configuracion,
    carpetas: CarpetasPortables,
    cerrojo: std::sync::RwLock<()>,
}

fn escenario() -> Escenario {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(configuracion) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let carpetas = CarpetasPortables::desde_base(temporal.path(), &configuracion.carpetas);
    assert!(carpetas.crear().is_ok());
    Escenario {
        _temporal: temporal,
        configuracion,
        carpetas,
        cerrojo: std::sync::RwLock::new(()),
    }
}

fn comprobar(
    e: &Escenario,
    fuente: &FuenteSimulada,
    probador_acepta: bool,
    ahora: u64,
    modo: ModoDeComprobacion,
) -> Resultado<ResultadoComprobacion> {
    let probador = ProbadorSimulado(probador_acepta);
    let instalador = Instalador::nuevo(
        fuente,
        &probador,
        &FirmasSimuladas,
        &e.configuracion,
        Plataforma::Linux,
        &e.carpetas,
        &e.cerrojo,
    );
    instalador.comprobar(Componente::YtDlp, ahora, modo, &mut |_| {})
}

fn binario_ytdlp(e: &Escenario) -> PathBuf {
    e.carpetas.binarios().join("yt-dlp")
}

fn sin_restos(e: &Escenario) {
    let nuevo = e.carpetas.binarios().join(format!("yt-dlp{SUFIJO_NUEVO}"));
    assert!(!nuevo.exists(), "no debe quedar el binario nuevo a medias");
    let Ok(temporales) = fs::read_dir(e.carpetas.temporales()) else {
        panic!("carpeta de temporales");
    };
    assert_eq!(temporales.count(), 0, "no deben quedar temporales");
}

/// Instala la versión 1 y devuelve el escenario.
fn instalado_v1() -> Escenario {
    let e = escenario();
    let fuente = fuente_ytdlp("2026.11.30", b"2026.11.30", &sha256(b"2026.11.30"));
    let resultado = comprobar(
        &e,
        &fuente,
        true,
        AHORA - 2 * DIA,
        ModoDeComprobacion::Automatica,
    );
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Actualizado { .. })),
        "{resultado:?}"
    );
    e
}

#[test]
fn primera_instalacion_verifica_con_la_lista_oficial() {
    let e = instalado_v1();
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    assert_eq!(estado.sha256, Some(sha256(b"2026.11.30")));
    sin_restos(&e);
}

#[test]
fn huella_incorrecta_no_instala_y_borra_el_archivo() {
    let e = escenario();
    let fuente = fuente_ytdlp("2026.12.06", b"manipulado", &sha256(b"original"));
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Err(Error::HuellaNoCoincide { .. })),
        "{resultado:?}"
    );
    assert!(!binario_ytdlp(&e).exists());
    assert_eq!(
        estado::leer(e.carpetas.binarios(), Componente::YtDlp).version,
        None
    );
    sin_restos(&e);
}

#[test]
fn archivo_ausente_de_la_lista_no_se_instala() {
    let e = escenario();
    let fuente = publicacion_ytdlp("2026.12.06", &format!("{}  yt-dlp.exe\n", "0".repeat(64)))
        .con(&format!("{BASE_YTDLP}/2026.12.06/yt-dlp_linux"), b"x");
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Err(Error::HuellaAusenteEnLista { .. })),
        "{resultado:?}"
    );
    assert!(!binario_ytdlp(&e).exists());
}

#[test]
fn version_posterior_sustituye_a_la_instalada() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06"));
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    match resultado {
        Ok(ResultadoComprobacion::Actualizado { anterior, nueva }) => {
            assert_eq!(anterior.as_deref(), Some("2026.11.30"));
            assert_eq!(nueva, "2026.12.06");
        }
        otro => panic!("se esperaba Actualizado y llegó {otro:?}"),
    }
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.12.06".to_vec())
    );
    sin_restos(&e);
}

#[test]
fn binario_nuevo_que_no_ejecuta_conserva_el_anterior() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06"));
    let resultado = comprobar(&e, &fuente, false, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Fallida(_))),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    sin_restos(&e);
}

#[test]
fn con_una_descarga_en_curso_se_pospone() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06"));
    let Ok(_descarga_en_curso) = e.cerrojo.read() else {
        panic!("cerrojo");
    };
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Pospuesta)),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    sin_restos(&e);
}

#[test]
fn sin_red_se_sigue_con_lo_instalado() {
    let e = instalado_v1();
    let resultado = comprobar(
        &e,
        &FuenteSimulada::default(),
        true,
        AHORA,
        ModoDeComprobacion::Automatica,
    );
    assert!(
        matches!(
            resultado,
            Ok(ResultadoComprobacion::Fallida(Error::Red { .. }))
        ),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
}

#[test]
fn sin_red_y_sin_instalar_es_error() {
    let e = escenario();
    let resultado = comprobar(
        &e,
        &FuenteSimulada::default(),
        true,
        AHORA,
        ModoDeComprobacion::Automatica,
    );
    assert!(matches!(resultado, Err(Error::Red { .. })), "{resultado:?}");
}

#[test]
fn dentro_del_intervalo_no_se_consulta_y_forzar_si() {
    let e = instalado_v1();
    // La última comprobación fue hace 2 días; tras otra ahora, no toca.
    let fuente = fuente_ytdlp("2026.11.30", b"2026.11.30", &sha256(b"2026.11.30"));
    assert!(matches!(
        comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica),
        Ok(ResultadoComprobacion::AlDia)
    ));
    assert!(matches!(
        comprobar(
            &e,
            &FuenteSimulada::default(),
            true,
            AHORA + 3600,
            ModoDeComprobacion::Automatica
        ),
        Ok(ResultadoComprobacion::NoTocaba)
    ));
    assert!(matches!(
        comprobar(&e, &fuente, true, AHORA + 3600, ModoDeComprobacion::Forzada),
        Ok(ResultadoComprobacion::AlDia)
    ));
}

#[test]
fn progreso_avisa_cada_diez_por_ciento_y_siempre_el_cien() {
    assert_eq!(avance_a_notificar(None, 5, Some(100)), None);
    assert_eq!(
        avance_a_notificar(None, 10, Some(100)),
        Some(Avance::Porcentaje(10))
    );
    assert_eq!(
        avance_a_notificar(Some(Avance::Porcentaje(10)), 15, Some(100)),
        None
    );
    assert_eq!(
        avance_a_notificar(Some(Avance::Porcentaje(95)), 100, Some(100)),
        Some(Avance::Porcentaje(100))
    );
    assert_eq!(
        avance_a_notificar(Some(Avance::Porcentaje(100)), 100, Some(100)),
        None
    );
    assert_eq!(
        avance_a_notificar(None, PASO_BYTES_SIN_TOTAL, None),
        Some(Avance::Bytes(PASO_BYTES_SIN_TOTAL))
    );
}

#[test]
fn firma_no_valida_no_instala_y_sigue_con_lo_instalado() {
    let e = instalado_v1();
    let lista = lista_ytdlp(&sha256(b"2026.12.06"));
    let url_lista = format!("{BASE_YTDLP}/2026.12.06/SHA2-256SUMS");
    let fuente = publicacion_ytdlp("2026.12.06", &lista)
        .con(&format!("{url_lista}.sig"), &firmar(b"otra lista"))
        .con(
            &format!("{BASE_YTDLP}/2026.12.06/yt-dlp_linux"),
            b"2026.12.06",
        );
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(
            resultado,
            Ok(ResultadoComprobacion::Fallida(Error::FirmaNoValida {
                motivo: FalloDeFirma::NoCoincide,
                ..
            }))
        ),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    sin_restos(&e);
}

#[test]
fn sin_firma_no_se_instala() {
    let e = escenario();
    let lista = lista_ytdlp(&sha256(b"2026.12.06"));
    let fuente = FuenteSimulada::default()
        .redirige(ULTIMA_YTDLP, &format!("{ETIQUETA_YTDLP}/2026.12.06"))
        .con(
            &format!("{BASE_YTDLP}/2026.12.06/SHA2-256SUMS"),
            lista.as_bytes(),
        )
        .con(
            &format!("{BASE_YTDLP}/2026.12.06/yt-dlp_linux"),
            b"2026.12.06",
        );
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(matches!(resultado, Err(Error::Red { .. })), "{resultado:?}");
    assert!(!binario_ytdlp(&e).exists());
    sin_restos(&e);
}

#[test]
fn la_firma_se_comprueba_aunque_no_haya_que_actualizar() {
    let e = instalado_v1();
    let lista = lista_ytdlp(&sha256(b"2026.11.30"));
    let url_lista = format!("{BASE_YTDLP}/2026.11.30/SHA2-256SUMS");
    let fuente =
        publicacion_ytdlp("2026.11.30", &lista).con(&format!("{url_lista}.sig"), b"basura");
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Forzada);
    assert!(
        matches!(
            resultado,
            Ok(ResultadoComprobacion::Fallida(Error::FirmaNoValida { .. }))
        ),
        "{resultado:?}"
    );
}

/// Otro archivo de la misma versión, con su lista bien firmada.
const YTDLP_V1_OTRO: &[u8] = b"2026.11.30\n";

#[test]
fn yt_dlp_no_se_reinstala_con_la_misma_etiqueta_y_otra_huella() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.11.30", YTDLP_V1_OTRO, &sha256(YTDLP_V1_OTRO));
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Forzada);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::AlDia)),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.sha256, Some(sha256(b"2026.11.30")));
    sin_restos(&e);
}

#[test]
fn yt_dlp_no_vuelve_a_una_version_anterior_aunque_la_firma_sea_valida() {
    let e = escenario();
    let fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06"));
    assert!(matches!(
        comprobar(
            &e,
            &fuente,
            true,
            AHORA - 2 * DIA,
            ModoDeComprobacion::Automatica
        ),
        Ok(ResultadoComprobacion::Actualizado { .. })
    ));
    let anterior = fuente_ytdlp("2026.11.30", b"2026.11.30", &sha256(b"2026.11.30"));
    let resultado = comprobar(&e, &anterior, true, AHORA, ModoDeComprobacion::Forzada);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::AlDia)),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.12.06".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.12.06"));
}

#[test]
fn un_yt_dlp_que_dice_otra_version_que_la_pedida_no_se_instala() {
    let e = instalado_v1();
    // Lista firmada de 2026.12.06 con el binario de 2026.11.30.
    let fuente = fuente_ytdlp("2026.12.06", b"2026.11.30 ", &sha256(b"2026.11.30 "));
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Forzada);
    assert!(
        matches!(
            resultado,
            Ok(ResultadoComprobacion::Fallida(
                Error::VersionDistinta { .. }
            ))
        ),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"2026.11.30".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    sin_restos(&e);
}

#[test]
fn una_redireccion_a_otro_repositorio_no_instala() {
    let e = escenario();
    let fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06")).redirige(
        ULTIMA_YTDLP,
        "https://github.com/otro/yt-dlp/releases/tag/2026.12.06",
    );
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Err(Error::RedireccionNoValida { .. })),
        "{resultado:?}"
    );
    assert!(!binario_ytdlp(&e).exists());
}

#[test]
fn sin_redireccion_no_instala() {
    let e = escenario();
    let mut fuente = fuente_ytdlp("2026.12.06", b"2026.12.06", &sha256(b"2026.12.06"));
    fuente.redirecciones.clear();
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(
            resultado,
            Err(Error::RedireccionNoValida { destino: None, .. })
        ),
        "{resultado:?}"
    );
}

#[test]
fn una_lista_demasiado_grande_no_se_acepta() {
    let e = escenario();
    let enorme = "0".repeat(BYTES_MAXIMOS_DE_LISTA + 1);
    let fuente = publicacion_ytdlp("2026.12.06", &enorme);
    let resultado = comprobar(&e, &fuente, true, AHORA, ModoDeComprobacion::Automatica);
    assert!(
        matches!(resultado, Err(Error::EscribirDescarga { .. })),
        "{resultado:?}"
    );
}

const ULTIMA_DENO: &str = "https://github.com/denoland/deno/releases/latest";
const ETIQUETA_DENO: &str = "https://github.com/denoland/deno/releases/tag";
const BASE_DENO: &str = "https://github.com/denoland/deno/releases/download";
const ARCHIVO_DENO_LINUX: &str = "deno-x86_64-unknown-linux-gnu.zip";

/// Zip de deno para Linux con `contenido` como binario.
fn zip_de_deno(contenido: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opciones = zip::write::SimpleFileOptions::default();
    assert!(zip.start_file("deno", opciones).is_ok());
    assert!(zip.write_all(contenido).is_ok());
    match zip.finish() {
        Ok(cursor) => cursor.into_inner(),
        Err(e) => panic!("zip de deno: {e}"),
    }
}

/// Fuente con la publicación `etiqueta` de deno y su huella única.
fn fuente_deno(etiqueta: &str, paquete: &[u8]) -> FuenteSimulada {
    let base = format!("{BASE_DENO}/{etiqueta}/{ARCHIVO_DENO_LINUX}");
    FuenteSimulada::default()
        .redirige(ULTIMA_DENO, &format!("{ETIQUETA_DENO}/{etiqueta}"))
        .con(&format!("{base}.sha256sum"), sha256(paquete).as_bytes())
        .con(&base, paquete)
}

fn comprobar_deno(e: &Escenario, fuente: &FuenteSimulada) -> Resultado<ResultadoComprobacion> {
    let probador = ProbadorSimulado(true);
    let instalador = Instalador::nuevo(
        fuente,
        &probador,
        &FirmasSimuladas,
        &e.configuracion,
        Plataforma::Linux,
        &e.carpetas,
        &e.cerrojo,
    );
    instalador.comprobar(
        Componente::Deno,
        AHORA,
        ModoDeComprobacion::Forzada,
        &mut |_| {},
    )
}

/// Sin lista firmada, la misma etiqueta con otra huella oficial se
/// reinstala: es lo que hace FFmpeg-Builds con su etiqueta `latest`.
#[test]
fn sin_lista_firmada_la_misma_etiqueta_con_otra_huella_se_reinstala() {
    let e = escenario();
    let primero = zip_de_deno(b"deno primero");
    assert!(matches!(
        comprobar_deno(&e, &fuente_deno("v2.9.8", &primero)),
        Ok(ResultadoComprobacion::Actualizado { .. })
    ));
    let segundo = zip_de_deno(b"deno segundo");
    let resultado = comprobar_deno(&e, &fuente_deno("v2.9.8", &segundo));
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Actualizado { .. })),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(e.carpetas.binarios().join("deno")).ok(),
        Some(b"deno segundo".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::Deno);
    assert_eq!(estado.sha256, Some(sha256(&segundo)));
    assert_eq!(estado.archivo.as_deref(), Some(ARCHIVO_DENO_LINUX));
}

const ULTIMA_FFMPEG: &str = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/latest";
const ETIQUETA_FFMPEG: &str = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag";
const BASE_FFMPEG: &str = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download";
/// Nombre real del paquete de FFmpeg-Builds para Windows, rama 8.1: la
/// versión visible es el tramo `n8.1`, el que va antes de `latest`.
const ARCHIVO_FFMPEG_WINDOWS: &str = "ffmpeg-n8.1-latest-win64-gpl-8.1.zip";
const VERSION_VISIBLE_FFMPEG: &str = "n8.1";

/// Zip de ffmpeg para Windows con ffmpeg.exe y ffprobe.exe dentro de su
/// carpeta `bin`, como los de FFmpeg-Builds.
fn zip_de_ffmpeg(contenido: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opciones = zip::write::SimpleFileOptions::default();
    for binario in ["ffmpeg.exe", "ffprobe.exe"] {
        let ruta = format!("ffmpeg-n8.1-latest-win64-gpl-8.1/bin/{binario}");
        assert!(zip.start_file(ruta, opciones).is_ok());
        assert!(zip.write_all(contenido).is_ok());
    }
    match zip.finish() {
        Ok(cursor) => cursor.into_inner(),
        Err(e) => panic!("zip de ffmpeg: {e}"),
    }
}

/// Fuente con la publicación `latest` de ffmpeg para Windows y su lista
/// de huellas.
fn fuente_ffmpeg(paquete: &[u8]) -> FuenteSimulada {
    let etiqueta = estado::ETIQUETA_SIN_VERSION;
    let base = format!("{BASE_FFMPEG}/{etiqueta}");
    let lista = format!("{}  {ARCHIVO_FFMPEG_WINDOWS}\n", sha256(paquete));
    FuenteSimulada::default()
        .redirige(ULTIMA_FFMPEG, &format!("{ETIQUETA_FFMPEG}/{etiqueta}"))
        .con(&format!("{base}/checksums.sha256"), lista.as_bytes())
        .con(&format!("{base}/{ARCHIVO_FFMPEG_WINDOWS}"), paquete)
}

/// Comprueba ffmpeg para Windows y devuelve el resultado y los hitos.
fn comprobar_ffmpeg(
    e: &Escenario,
    fuente: &FuenteSimulada,
) -> (Resultado<ResultadoComprobacion>, Vec<EventoPreparacion>) {
    let probador = ProbadorSimulado(true);
    let instalador = Instalador::nuevo(
        fuente,
        &probador,
        &FirmasSimuladas,
        &e.configuracion,
        Plataforma::Windows,
        &e.carpetas,
        &e.cerrojo,
    );
    let mut eventos = Vec::new();
    let resultado = instalador.comprobar(
        Componente::Ffmpeg,
        AHORA,
        ModoDeComprobacion::Forzada,
        &mut |evento| eventos.push(evento),
    );
    (resultado, eventos)
}

/// Versiones de los hitos «Descargando».
fn versiones_descargando(eventos: &[EventoPreparacion]) -> Vec<&str> {
    eventos
        .iter()
        .filter_map(|evento| match evento {
            EventoPreparacion::Descargando { version, .. } => Some(version.as_str()),
            _ => None,
        })
        .collect()
}

/// Al descargar ffmpeg, el aviso «Descargando» dice la versión visible
/// (n8.1), no la etiqueta `latest`.
#[test]
fn ffmpeg_descargando_avisa_con_la_version_visible_y_no_con_latest() {
    let e = escenario();
    let (resultado, eventos) = comprobar_ffmpeg(&e, &fuente_ffmpeg(&zip_de_ffmpeg(b"uno")));
    assert!(
        matches!(&resultado, Ok(ResultadoComprobacion::Actualizado { nueva, anterior: None }) if nueva == VERSION_VISIBLE_FFMPEG),
        "{resultado:?}"
    );
    assert_eq!(
        versiones_descargando(&eventos),
        vec![VERSION_VISIBLE_FFMPEG]
    );
}

/// Al actualizar ffmpeg (misma etiqueta `latest`, otra huella), el
/// resultado dice como versión anterior y nueva la visible, no `latest`.
#[test]
fn ffmpeg_actualizado_dice_la_version_visible_como_anterior_y_nueva() {
    let e = escenario();
    let (primero, _) = comprobar_ffmpeg(&e, &fuente_ffmpeg(&zip_de_ffmpeg(b"uno")));
    assert!(
        matches!(primero, Ok(ResultadoComprobacion::Actualizado { .. })),
        "{primero:?}"
    );
    let (resultado, eventos) = comprobar_ffmpeg(&e, &fuente_ffmpeg(&zip_de_ffmpeg(b"dos")));
    match resultado {
        Ok(ResultadoComprobacion::Actualizado { anterior, nueva }) => {
            assert_eq!(anterior.as_deref(), Some(VERSION_VISIBLE_FFMPEG));
            assert_eq!(nueva, VERSION_VISIBLE_FFMPEG);
        }
        otro => panic!("se esperaba Actualizado y llegó {otro:?}"),
    }
    assert_eq!(
        versiones_descargando(&eventos),
        vec![VERSION_VISIBLE_FFMPEG]
    );
    assert_eq!(
        fs::read(e.carpetas.binarios().join("ffprobe.exe")).ok(),
        Some(b"dos".to_vec())
    );
}
