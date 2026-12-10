//! Punto de entrada de CeltDV: atiende la inspección sin ventana si se
//! pide; si no, carga el contexto portable y abre la ventana. Si el contexto
//! no se puede cargar, la ventana muestra el error. Si la ventana no se
//! puede abrir, el error queda en el registro y en un diálogo del sistema.

// En las compilaciones de publicación de Windows no se abre consola.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use celtdv::inspeccion;
use celtdv::servicio::Contexto;

/// Variable con la que Mesa (controlador OpenGL habitual en Linux) elige
/// dónde guarda su caché de sombreadores; por defecto usa ~/.cache
/// (https://docs.mesa3d.org/envvars.html#envvar-MESA_SHADER_CACHE_DIR).
const VARIABLE_CACHE_MESA: &str = "MESA_SHADER_CACHE_DIR";

fn main() -> Result<(), eframe::Error> {
    let argumentos: Vec<String> = std::env::args().collect();
    if inspeccion::pedida(&argumentos) {
        // Antes de crear ninguna ventana.
        std::process::exit(inspeccion::ejecutar(&argumentos));
    }
    let contexto = Contexto::cargar();
    if let Ok(c) = &contexto {
        // Se fija antes de crear la ventana y de lanzar ningún hilo, para
        // que el controlador gráfico tampoco escriba fuera de la carpeta
        // portable. Si el usuario ya la definió, se respeta su valor.
        if std::env::var_os(VARIABLE_CACHE_MESA).is_none() {
            std::env::set_var(VARIABLE_CACHE_MESA, c.carpetas().cache_graficos());
        }
    }
    let registro = contexto.as_ref().ok().map(|c| {
        celtdv::registro::ArchivoDeRegistro::nuevo(
            c.carpetas().registro(),
            c.configuracion().general.bytes_maximos_del_registro(),
        )
    });
    let resultado = celtdv::ui::ejecutar(contexto);
    if let Err(error) = &resultado {
        // El programa no tiene consola en Windows: sin esto, el error solo
        // iría a la salida de errores, que nadie ve.
        celtdv::ventana_fallida::avisar(
            &error.to_string(),
            registro.as_ref(),
            &mut celtdv::ventana_fallida::dialogo_nativo,
        );
    }
    resultado
}
