//! Lectura tolerante de `celtdv.toml`: fusiona, campo a campo, lo que el
//! usuario escribió sobre la configuración por defecto.
//!
//! - Una clave que el programa no conoce se ignora y se avisa.
//! - Una clave que falta toma su valor por defecto y se avisa.
//! - Un valor que no supera su validación se sustituye por el de defecto y
//!   se avisa.
//! - Un archivo que no es TOML se sustituye entero por la configuración por
//!   defecto y se avisa.
//! - Un archivo que no está en UTF-8 (por ejemplo, guardado en Latin-1 por
//!   un editor) se lee cambiando lo que no es UTF-8 por el carácter de
//!   sustitución U+FFFD y se avisa. Cada clave cuyo valor quedó con ese
//!   carácter toma su valor por defecto y se avisa nombrándola; las demás
//!   se respetan.
//!
//! Lógica pura: recibe el texto y devuelve la configuración y los avisos.
//! No escribe nada; el archivo del usuario no se sobrescribe nunca.

use std::fmt;

use toml::{Table, Value};

use super::{Componentes, Configuracion, TEXTO_CONFIGURACION_POR_DEFECTO};
use crate::aviso_de_version::PreferenciasDeVersion;
use crate::errores::{Error, Resultado};
use crate::plataforma::Componente;

mod ilegibles;

/// Separador de los tramos de una clave en los avisos (`general.datos`), el
/// mismo que usa TOML para las claves con puntos.
const SEPARADOR_DE_CLAVE: &str = ".";

/// Sección de la configuración cuyos ajustes admiten más claves que las que
/// escribe el texto por defecto: las que se omiten toman su valor de
/// fábrica sin aviso, porque el texto por defecto tampoco las escribe.
const SECCION_DEL_AVISO_DE_VERSION: &str = "aviso_de_version";

/// Qué se ha corregido al leer la configuración.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TipoDeAviso {
    /// El archivo no es TOML; se usa entera la configuración por defecto.
    NoEsToml {
        /// Explicación del analizador de TOML.
        detalle: String,
    },
    /// El archivo no está en UTF-8; se ha leído con pérdidas.
    NoEsUtf8,
    /// El valor de la clave tenía bytes que no son UTF-8 y quedó con el
    /// carácter de sustitución; se usa el valor por defecto.
    ValorIlegible,
    /// La clave no existe en la configuración; se ignora.
    ClaveDesconocida,
    /// La clave falta; se usa su valor por defecto.
    ClaveQueFalta,
    /// Donde va una sección hay un valor, o al revés; se usa el valor por
    /// defecto.
    SeccionYValorCambiados,
    /// El valor no es válido; se usa el valor por defecto.
    ValorNoValido {
        /// Explicación de por qué no es válido.
        detalle: String,
    },
    /// La dirección de un componente no es del servidor oficial; se usa
    /// igual, pero se avisa, porque la integridad de ffmpeg y deno depende
    /// solo de la lista de huellas de ese mismo servidor.
    OrigenNoOficial {
        /// Servidor de la dirección.
        servidor: String,
    },
}

/// Servidor de donde se descargan los tres componentes en la configuración
/// por defecto (`pagina_ultima` y `base_descargas` de
/// `configuracion_por_defecto.toml`).
pub const SERVIDOR_OFICIAL: &str = "github.com";

/// Avisos de las direcciones de componentes que no son de
/// [`SERVIDOR_OFICIAL`]. No bloquean: el origen es configurable a
/// propósito. Lógica pura.
pub fn avisos_de_origen(componentes: &Componentes) -> Vec<AvisoDeConfiguracion> {
    let mut avisos = Vec::new();
    for componente in Componente::TODOS {
        let origen = componentes.de(componente);
        for (campo, url) in [
            ("pagina_ultima", origen.pagina_ultima.como_url()),
            ("base_descargas", &origen.base_descargas),
        ] {
            let servidor = url.servidor();
            if !servidor.eq_ignore_ascii_case(SERVIDOR_OFICIAL) {
                avisos.push(AvisoDeConfiguracion {
                    clave: [
                        super::SECCION_COMPONENTES,
                        componente.identificador(),
                        campo,
                    ]
                    .join(SEPARADOR_DE_CLAVE),
                    tipo: TipoDeAviso::OrigenNoOficial {
                        servidor: servidor.to_string(),
                    },
                });
            }
        }
    }
    avisos
}

/// Un aviso de la lectura de la configuración: la clave a que se refiere
/// (vacía si es el archivo entero) y qué se ha hecho con ella.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvisoDeConfiguracion {
    /// Clave completa, con sus secciones separadas por puntos.
    pub clave: String,
    /// Qué se ha corregido.
    pub tipo: TipoDeAviso,
}

impl fmt::Display for AvisoDeConfiguracion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&crate::textos::describir_aviso_de_configuracion(self))
    }
}

/// La configuración que se usará y lo que se ha corregido para obtenerla.
#[derive(Debug, Clone)]
pub struct ConfiguracionLeida {
    /// Configuración válida.
    pub configuracion: Configuracion,
    /// Correcciones, en el orden del archivo; vacía si no hubo ninguna.
    pub avisos: Vec<AvisoDeConfiguracion>,
}

/// Lee los bytes de `celtdv.toml` sin rechazarlos nunca por su contenido.
/// Si no están en UTF-8, se leen con pérdidas y el primer aviso lo dice;
/// las claves cuyo valor quedó ilegible toman su valor por defecto y cada
/// una tiene su aviso (ver `analizar_con_perdidas`).
///
/// # Errores
/// Los de [`analizar_tolerante`].
pub fn analizar_bytes_tolerante(bytes: &[u8]) -> Resultado<ConfiguracionLeida> {
    match std::str::from_utf8(bytes) {
        Ok(texto) => analizar_tolerante(texto),
        Err(_) => {
            let mut leida = analizar_con_perdidas(&String::from_utf8_lossy(bytes))?;
            leida.avisos.insert(
                0,
                AvisoDeConfiguracion {
                    clave: String::new(),
                    tipo: TipoDeAviso::NoEsUtf8,
                },
            );
            Ok(leida)
        }
    }
}

/// Lee `texto` sin rechazarlo nunca por su contenido.
///
/// # Errores
/// [`Error::ConfiguracionMalFormada`] solo si la propia configuración por
/// defecto no fuera válida; una prueba unitaria lo impide.
pub fn analizar_tolerante(texto: &str) -> Resultado<ConfiguracionLeida> {
    match toml::from_str::<Table>(texto) {
        Ok(usuario) => analizar_tabla(usuario, Vec::new()),
        Err(e) => por_defecto_porque_no_es_toml(&e),
    }
}

/// Lee `texto`, que sale de una lectura con pérdidas, como
/// [`analizar_tolerante`], salvo que cada clave conocida cuyo valor lleva el
/// carácter de sustitución toma su valor por defecto y se avisa con
/// [`TipoDeAviso::ValorIlegible`], delante de los demás avisos.
///
/// # Errores
/// Los de [`analizar_tolerante`].
fn analizar_con_perdidas(texto: &str) -> Resultado<ConfiguracionLeida> {
    let mut usuario = match toml::from_str::<Table>(texto) {
        Ok(tabla) => tabla,
        Err(e) => return por_defecto_porque_no_es_toml(&e),
    };
    let conocida = tabla_conocida(&tabla_por_defecto()?)?;
    let mut avisos = Vec::new();
    for ilegible in ilegibles::buscar(&usuario, &conocida) {
        poner(&mut usuario, &ilegible.tramo, ilegible.por_defecto);
        avisos.push(AvisoDeConfiguracion {
            clave: ilegible.tramo.join(SEPARADOR_DE_CLAVE),
            tipo: TipoDeAviso::ValorIlegible,
        });
    }
    analizar_tabla(usuario, avisos)
}

/// La configuración por defecto entera, con el aviso de que el archivo no
/// es TOML.
fn por_defecto_porque_no_es_toml(error: &toml::de::Error) -> Resultado<ConfiguracionLeida> {
    Ok(ConfiguracionLeida {
        configuracion: convertir(tabla_por_defecto()?)?,
        avisos: vec![AvisoDeConfiguracion {
            clave: String::new(),
            tipo: TipoDeAviso::NoEsToml {
                detalle: error.message().to_string(),
            },
        }],
    })
}

/// Fusiona la tabla `usuario` sobre la configuración por defecto. Los
/// avisos de la fusión van detrás de `avisos`, los ya anotados.
fn analizar_tabla(
    usuario: Table,
    mut avisos: Vec<AvisoDeConfiguracion>,
) -> Resultado<ConfiguracionLeida> {
    let por_defecto = tabla_por_defecto()?;
    let conocida = tabla_conocida(&por_defecto)?;
    let mut resultado = por_defecto.clone();
    fusionar(&mut resultado, &usuario, &conocida, &[], &mut avisos);
    anotar_las_que_faltan(&por_defecto, &usuario, &[], &mut avisos);
    let configuracion = convertir(resultado)?;
    avisos.extend(avisos_de_origen(&configuracion.componentes));
    Ok(ConfiguracionLeida {
        configuracion,
        avisos,
    })
}

/// La configuración por defecto como tabla.
fn tabla_por_defecto() -> Resultado<Table> {
    toml::from_str(TEXTO_CONFIGURACION_POR_DEFECTO).map_err(|e| mal_formada(e.to_string()))
}

/// Todas las claves que el programa entiende: las del texto por defecto y
/// los ajustes de fábrica del aviso de versión que ese texto no escribe.
fn tabla_conocida(por_defecto: &Table) -> Resultado<Table> {
    let mut conocida = por_defecto.clone();
    let fabrica = Value::try_from(PreferenciasDeVersion::default())
        .map_err(|e| mal_formada(e.to_string()))?;
    let mut aviso = Table::new();
    aviso.insert(SECCION_DEL_AVISO_DE_VERSION.to_string(), fabrica);
    completar(&mut conocida, &aviso);
    Ok(conocida)
}

/// Añade a `destino` las claves de `origen` que no tiene, en profundidad.
fn completar(destino: &mut Table, origen: &Table) {
    for (clave, valor) in origen {
        match (destino.get_mut(clave), valor) {
            (Some(Value::Table(d)), Value::Table(o)) => completar(d, o),
            (Some(_), _) => {}
            (None, _) => {
                destino.insert(clave.clone(), valor.clone());
            }
        }
    }
}

/// Copia en `resultado` cada valor de `usuario` que el programa conoce y
/// que, puesto en su sitio, deja una configuración válida.
fn fusionar(
    resultado: &mut Table,
    usuario: &Table,
    conocida: &Table,
    ruta: &[String],
    avisos: &mut Vec<AvisoDeConfiguracion>,
) {
    for (clave, valor) in usuario {
        let tramo = con_tramo(ruta, clave);
        let aviso = |tipo| AvisoDeConfiguracion {
            clave: tramo.join(SEPARADOR_DE_CLAVE),
            tipo,
        };
        match (conocida.get(clave), valor) {
            (None, _) => avisos.push(aviso(TipoDeAviso::ClaveDesconocida)),
            (Some(Value::Table(conocidas)), Value::Table(suyas)) => {
                fusionar(resultado, suyas, conocidas, &tramo, avisos);
            }
            (Some(Value::Table(_)), _) | (Some(_), Value::Table(_)) => {
                avisos.push(aviso(TipoDeAviso::SeccionYValorCambiados));
            }
            (Some(_), _) => {
                let mut candidato = resultado.clone();
                poner(&mut candidato, &tramo, valor.clone());
                match convertir(candidato.clone()) {
                    Ok(_) => *resultado = candidato,
                    Err(e) => avisos.push(aviso(TipoDeAviso::ValorNoValido {
                        detalle: detalle_de(&e),
                    })),
                }
            }
        }
    }
}

/// Claves añadidas después de la 0.4.0. Un `celtdv.toml` anterior no las
/// tiene y no es un error: si faltan, toman su valor por defecto sin aviso.
const CLAVES_NUEVAS: [&str; 4] = [
    "general.megabytes_maximos_del_registro",
    "general.segundos_espera_total_lista",
    "general.megabytes_maximos_por_binario",
    "general.segundos_maximos_de_consulta",
];

/// Avisa de cada clave del texto por defecto que el usuario no escribió.
/// Si falta una sección entera, avisa de la sección y no de sus claves.
fn anotar_las_que_faltan(
    por_defecto: &Table,
    usuario: &Table,
    ruta: &[String],
    avisos: &mut Vec<AvisoDeConfiguracion>,
) {
    for (clave, valor) in por_defecto {
        let tramo = con_tramo(ruta, clave);
        match (valor, usuario.get(clave)) {
            (_, None) => {
                let clave = tramo.join(SEPARADOR_DE_CLAVE);
                if !CLAVES_NUEVAS.contains(&clave.as_str()) {
                    avisos.push(AvisoDeConfiguracion {
                        clave,
                        tipo: TipoDeAviso::ClaveQueFalta,
                    });
                }
            }
            (Value::Table(seccion), Some(Value::Table(suya))) => {
                anotar_las_que_faltan(seccion, suya, &tramo, avisos);
            }
            // Si el tipo no encaja, ya se avisó como valor no válido.
            (_, Some(_)) => {}
        }
    }
}

/// `ruta` con `clave` al final.
fn con_tramo(ruta: &[String], clave: &str) -> Vec<String> {
    let mut tramo = ruta.to_vec();
    tramo.push(clave.to_string());
    tramo
}

/// Pone `valor` en `tabla` en la ruta `tramo`, creando las secciones que
/// falten. Una ruta vacía no cambia nada.
fn poner(tabla: &mut Table, tramo: &[String], valor: Value) {
    let Some((ultima, secciones)) = tramo.split_last() else {
        return;
    };
    let mut actual = tabla;
    for seccion in secciones {
        let entrada = actual
            .entry(seccion.clone())
            .or_insert_with(|| Value::Table(Table::new()));
        if !entrada.is_table() {
            *entrada = Value::Table(Table::new());
        }
        let Value::Table(siguiente) = entrada else {
            return;
        };
        actual = siguiente;
    }
    actual.insert(ultima.clone(), valor);
}

/// Convierte una tabla en configuración validada.
fn convertir(tabla: Table) -> Resultado<Configuracion> {
    Value::Table(tabla)
        .try_into::<Configuracion>()
        .map_err(|e| mal_formada(e.message().to_string()))
}

fn mal_formada(detalle: String) -> Error {
    Error::ConfiguracionMalFormada {
        ruta: super::NOMBRE_ARCHIVO_CONFIGURACION.into(),
        detalle,
    }
}

/// El detalle de un error de conversión, sin la ruta del archivo.
fn detalle_de(error: &Error) -> String {
    match error {
        Error::ConfiguracionMalFormada { detalle, .. } => detalle.clone(),
        otro => otro.to_string(),
    }
}

#[cfg(test)]
mod pruebas;
