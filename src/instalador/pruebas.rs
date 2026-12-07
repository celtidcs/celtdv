//! Pruebas del flujo de instalación y actualización con una fuente y un
//! probador simulados (sin red ni procesos).

use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;

use sha2::{Digest, Sha256};

use super::descarga::AvisoProgreso;
use super::*;
use crate::config::{por_defecto, Configuracion, UrlHttps};

/// Instante de referencia: 2026-12-06 00:00:00 UTC.
const AHORA: u64 = 1_796_515_200;
/// Un día en segundos.
const DIA: u64 = 86_400;
const API_YTDLP: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases?per_page=10";
const BASE_YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/download";

/// Fuente simulada: devuelve el contenido registrado para cada dirección o
/// un error de red si no hay ninguno.
#[derive(Default)]
struct FuenteSimulada(HashMap<String, Vec<u8>>);

impl FuenteSimulada {
    fn con(mut self, url: &str, contenido: &[u8]) -> Self {
        self.0.insert(url.to_string(), contenido.to_vec());
        self
    }
}

impl FuenteDePaquetes for FuenteSimulada {
    fn descargar(
        &self,
        url: &UrlHttps,
        destino: &mut dyn Write,
        progreso: AvisoProgreso<'_>,
    ) -> Resultado<u64> {
        let Some(contenido) = self.0.get(url.como_texto()) else {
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
}

/// Probador simulado: acepta o rechaza todos los binarios.
struct ProbadorSimulado(bool);

impl ProbadorBinarios for ProbadorSimulado {
    fn probar(&self, binario: &Path, _argumentos: &[&str]) -> Resultado<()> {
        if self.0 {
            Ok(())
        } else {
            Err(Error::ProcesoFallido {
                programa: binario.to_path_buf(),
                codigo: Some(1),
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

/// Fuente con una publicación de yt-dlp para Linux.
fn fuente_ytdlp(etiqueta: &str, binario: &[u8], huella: &str) -> FuenteSimulada {
    let api = format!(
        r#"[{{"tag_name": "{etiqueta}", "assets": [{{"name": "yt-dlp_linux"}}, {{"name": "SHA2-256SUMS"}}]}}]"#
    );
    let lista = format!("{huella}  yt-dlp_linux\n{}  yt-dlp.exe\n", "0".repeat(64));
    FuenteSimulada::default()
        .con(API_YTDLP, api.as_bytes())
        .con(
            &format!("{BASE_YTDLP}/{etiqueta}/SHA2-256SUMS"),
            lista.as_bytes(),
        )
        .con(&format!("{BASE_YTDLP}/{etiqueta}/yt-dlp_linux"), binario)
}

struct Escenario {
    _temporal: tempfile::TempDir,
    configuracion: Configuracion,
    carpetas: CarpetasPortables,
    cerrojo: Mutex<()>,
}

fn escenario() -> Escenario {
    let Ok(temporal) = tempfile::tempdir() else {
        panic!("carpeta temporal");
    };
    let Ok(configuracion) = por_defecto() else {
        panic!("configuración por defecto inválida");
    };
    let carpetas = CarpetasPortables::desde_base(temporal.path(), &configuracion.carpetas);
    assert!(crear_carpetas(&carpetas).is_ok());
    Escenario {
        _temporal: temporal,
        configuracion,
        carpetas,
        cerrojo: Mutex::new(()),
    }
}

fn comprobar(
    e: &Escenario,
    fuente: &FuenteSimulada,
    probador_acepta: bool,
    ahora: u64,
    forzar: bool,
) -> Resultado<ResultadoComprobacion> {
    let probador = ProbadorSimulado(probador_acepta);
    let instalador = Instalador::nuevo(
        fuente,
        &probador,
        &e.configuracion,
        Plataforma::Linux,
        &e.carpetas,
        &e.cerrojo,
    );
    instalador.comprobar(Componente::YtDlp, ahora, forzar, &mut |_| {})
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
    let fuente = fuente_ytdlp("2026.11.30", b"yt-dlp v1", &sha256(b"yt-dlp v1"));
    let resultado = comprobar(&e, &fuente, true, AHORA - 2 * DIA, false);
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
        Some(b"yt-dlp v1".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    assert_eq!(estado.sha256, Some(sha256(b"yt-dlp v1")));
    sin_restos(&e);
}

#[test]
fn huella_incorrecta_no_instala_y_borra_el_archivo() {
    let e = escenario();
    let fuente = fuente_ytdlp("2026.12.06", b"manipulado", &sha256(b"original"));
    let resultado = comprobar(&e, &fuente, true, AHORA, false);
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
    let api = r#"[{"tag_name": "2026.12.06", "assets": [{"name": "yt-dlp_linux"}]}]"#;
    let fuente = FuenteSimulada::default()
        .con(API_YTDLP, api.as_bytes())
        .con(
            &format!("{BASE_YTDLP}/2026.12.06/SHA2-256SUMS"),
            format!("{}  yt-dlp.exe\n", "0".repeat(64)).as_bytes(),
        )
        .con(&format!("{BASE_YTDLP}/2026.12.06/yt-dlp_linux"), b"x");
    let resultado = comprobar(&e, &fuente, true, AHORA, false);
    assert!(
        matches!(resultado, Err(Error::HuellaAusenteEnLista { .. })),
        "{resultado:?}"
    );
    assert!(!binario_ytdlp(&e).exists());
}

#[test]
fn version_posterior_sustituye_a_la_instalada() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"yt-dlp v2", &sha256(b"yt-dlp v2"));
    let resultado = comprobar(&e, &fuente, true, AHORA, false);
    match resultado {
        Ok(ResultadoComprobacion::Actualizado { anterior, nueva }) => {
            assert_eq!(anterior.as_deref(), Some("2026.11.30"));
            assert_eq!(nueva, "2026.12.06");
        }
        otro => panic!("se esperaba Actualizado y llegó {otro:?}"),
    }
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"yt-dlp v2".to_vec())
    );
    sin_restos(&e);
}

#[test]
fn binario_nuevo_que_no_ejecuta_conserva_el_anterior() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"yt-dlp v2", &sha256(b"yt-dlp v2"));
    let resultado = comprobar(&e, &fuente, false, AHORA, false);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Fallida(_))),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"yt-dlp v1".to_vec())
    );
    let estado = estado::leer(e.carpetas.binarios(), Componente::YtDlp);
    assert_eq!(estado.version.as_deref(), Some("2026.11.30"));
    sin_restos(&e);
}

#[test]
fn con_una_descarga_en_curso_se_pospone() {
    let e = instalado_v1();
    let fuente = fuente_ytdlp("2026.12.06", b"yt-dlp v2", &sha256(b"yt-dlp v2"));
    let Ok(_descarga_en_curso) = e.cerrojo.lock() else {
        panic!("cerrojo");
    };
    let resultado = comprobar(&e, &fuente, true, AHORA, false);
    assert!(
        matches!(resultado, Ok(ResultadoComprobacion::Pospuesta)),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"yt-dlp v1".to_vec())
    );
    sin_restos(&e);
}

#[test]
fn sin_red_se_sigue_con_lo_instalado() {
    let e = instalado_v1();
    let resultado = comprobar(&e, &FuenteSimulada::default(), true, AHORA, false);
    assert!(
        matches!(
            resultado,
            Ok(ResultadoComprobacion::Fallida(Error::Red { .. }))
        ),
        "{resultado:?}"
    );
    assert_eq!(
        fs::read(binario_ytdlp(&e)).ok(),
        Some(b"yt-dlp v1".to_vec())
    );
}

#[test]
fn sin_red_y_sin_instalar_es_error() {
    let e = escenario();
    let resultado = comprobar(&e, &FuenteSimulada::default(), true, AHORA, false);
    assert!(matches!(resultado, Err(Error::Red { .. })), "{resultado:?}");
}

#[test]
fn dentro_del_intervalo_no_se_consulta_y_forzar_si() {
    let e = instalado_v1();
    // La última comprobación fue hace 2 días; tras otra ahora, no toca.
    let fuente = fuente_ytdlp("2026.11.30", b"yt-dlp v1", &sha256(b"yt-dlp v1"));
    assert!(matches!(
        comprobar(&e, &fuente, true, AHORA, false),
        Ok(ResultadoComprobacion::AlDia)
    ));
    assert!(matches!(
        comprobar(&e, &FuenteSimulada::default(), true, AHORA + 3600, false),
        Ok(ResultadoComprobacion::NoTocaba)
    ));
    assert!(matches!(
        comprobar(&e, &fuente, true, AHORA + 3600, true),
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
