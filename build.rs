//! Incrusta el icono de CeltDV (`recursos/celtdv.ico`) en el ejecutable de
//! Windows. En las demás plataformas no hace nada: el icono de la ventana
//! lo pone el propio programa.

fn main() {
    println!("cargo:rerun-if-changed=recursos/celtdv.rc");
    // La misma ruta que `celtdv::icono::RUTA_DEL_ICONO` (build.rs no puede
    // depender del programa).
    println!("cargo:rerun-if-changed=recursos/celtdv.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if let Err(error) =
        embed_resource::compile("recursos/celtdv.rc", embed_resource::NONE).manifest_required()
    {
        // Un fallo aquí debe parar la compilación: el ejecutable saldría sin
        // icono.
        eprintln!("no se pudo incrustar el icono: {error}");
        std::process::exit(1);
    }
}
