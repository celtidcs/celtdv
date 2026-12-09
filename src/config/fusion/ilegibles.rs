//! Valores ilegibles de `celtdv.toml`: los que, tras leer con pérdidas un
//! archivo que no está en UTF-8, contienen el carácter de sustitución.
//!
//! Un valor así no es el que el usuario escribió (una carpeta «Vídeos»
//! guardada en Latin-1 se leería «V�deos»), así que la clave toma su valor
//! por defecto. Lógica pura: recibe las tablas y no toca el disco.

use toml::{Table, Value};

/// Carácter con que la lectura con pérdidas sustituye lo que no es UTF-8:
/// U+FFFD, el que pone `String::from_utf8_lossy`
/// (https://doc.rust-lang.org/std/string/struct.String.html#method.from_utf8_lossy).
pub const CARACTER_DE_SUSTITUCION: char = char::REPLACEMENT_CHARACTER;

/// Una clave conocida cuyo valor es ilegible, con el valor por defecto que
/// la sustituye.
///
/// Invariante: `tramo` no está vacío y `por_defecto` no es una sección.
#[derive(Debug, Clone, PartialEq)]
pub struct Ilegible {
    /// Ruta de la clave: sus secciones y, al final, la propia clave.
    pub tramo: Vec<String>,
    /// Valor por defecto de la clave.
    pub por_defecto: Value,
}

/// Indica si `valor`, o alguno de los textos que contiene en listas o en
/// tablas en línea, lleva el carácter de sustitución.
pub fn es_ilegible(valor: &Value) -> bool {
    match valor {
        Value::String(texto) => texto.contains(CARACTER_DE_SUSTITUCION),
        Value::Array(lista) => lista.iter().any(es_ilegible),
        Value::Table(tabla) => tabla.values().any(es_ilegible),
        Value::Integer(_) | Value::Float(_) | Value::Boolean(_) | Value::Datetime(_) => false,
    }
}

/// Claves de `usuario` con un valor ilegible que el programa conoce como
/// valor (no como sección) en `conocida`, en el orden en que la tabla
/// recorre sus claves, cada una con su valor por defecto.
///
/// Las claves que el programa no conoce no se devuelven: se ignoran y se
/// avisan como desconocidas. Tampoco una sección escrita como valor, que se
/// avisa como valor no válido.
pub fn buscar(usuario: &Table, conocida: &Table) -> Vec<Ilegible> {
    let mut encontradas = Vec::new();
    buscar_en(usuario, conocida, &[], &mut encontradas);
    encontradas
}

/// [`buscar`] dentro de la sección `ruta`.
fn buscar_en(usuario: &Table, conocida: &Table, ruta: &[String], encontradas: &mut Vec<Ilegible>) {
    for (clave, valor) in usuario {
        let mut tramo = ruta.to_vec();
        tramo.push(clave.clone());
        match (conocida.get(clave), valor) {
            (Some(Value::Table(conocidas)), Value::Table(suyas)) => {
                buscar_en(suyas, conocidas, &tramo, encontradas);
            }
            (Some(por_defecto), _) if !por_defecto.is_table() && es_ilegible(valor) => {
                encontradas.push(Ilegible {
                    tramo,
                    por_defecto: por_defecto.clone(),
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas;
