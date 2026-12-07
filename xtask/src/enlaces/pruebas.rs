//! Pruebas de `enlaces`.

use super::*;

#[test]
fn reconoce_las_rutas_en_prosa_y_descarta_las_direcciones() {
    let texto = "El manual es documentation/usage.md. Los guiones setup.sh y \
                 documentation/infrastructure/setup.ps1 preparan el equipo \
                 (https://github.com/celtidcs/celtdv/blob/main/documentation/x.md), \
                 y el archivo celtdv.toml y /tmp/absoluta.md no cuentan.";
    assert_eq!(
        referencias(texto),
        vec![
            "documentation/usage.md",
            "setup.sh",
            "documentation/infrastructure/setup.ps1"
        ]
    );
}

#[test]
fn un_archivo_nombrado_que_falta_da_rojo() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let raiz = temporal.path();
    fs::create_dir_all(raiz.join("documentation")).expect("subcarpeta");
    fs::write(raiz.join("documentation").join("b.md"), "b").expect("b.md");
    let readme = raiz.join("README.md");
    fs::write(
        &readme,
        "Ver documentation/b.md, documentation/falta.md y ../fuera.md.",
    )
    .expect("README");
    let rotas = referencias_rotas(raiz, &readme).expect("lectura");
    assert_eq!(rotas.len(), 2, "{rotas:?}");
    assert!(rotas[0].ends_with("documentation/falta.md"));
    assert!(rotas[1].ends_with("../fuera.md"));
}

#[test]
fn con_todos_los_archivos_no_hay_referencias_rotas() {
    let temporal = tempfile::tempdir().expect("carpeta temporal");
    let raiz = temporal.path();
    let documentacion = raiz.join("documentation");
    fs::create_dir_all(&documentacion).expect("subcarpeta");
    fs::write(documentacion.join("a.md"), "a").expect("a.md");
    fs::write(raiz.join("README.md"), "Ver documentation/a.md.").expect("README");
    // Desde un documento de la carpeta vale también la ruta relativa a ella.
    let guia = documentacion.join("README.md");
    fs::write(&guia, "Ver a.md y documentation/a.md.").expect("guía");
    assert!(referencias_rotas(raiz, &raiz.join("README.md"))
        .expect("lectura")
        .is_empty());
    assert!(referencias_rotas(raiz, &guia).expect("lectura").is_empty());
}
