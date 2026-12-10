use super::*;

fn version(componente: Componente, etiqueta: &str) -> VersionInstalada {
    VersionInstalada {
        componente,
        version: Some(etiqueta.to_string()),
        ultima_comprobacion: None,
    }
}

#[test]
fn un_hito_queda_como_lo_que_se_hace_hasta_que_se_instala() {
    let mut panel = PanelComponentes {
        versiones: vec![version(Componente::YtDlp, "v1")],
        ..PanelComponentes::default()
    };
    let linea = panel.atender_evento(&EventoPreparacion::Comprobando(Componente::YtDlp));
    assert_eq!(panel.lineas(), vec![linea.trim().to_string()]);
    panel.atender_evento(&EventoPreparacion::Instalado(Componente::YtDlp));
    assert_eq!(panel.en_curso, Vec::new());
    let nuevas = vec![version(Componente::YtDlp, "v2")];
    panel.poner_versiones(nuevas.clone());
    assert_eq!(panel.versiones, nuevas);
    assert_eq!(panel.lineas(), vec![textos::describir_version(&nuevas[0])]);
}

#[test]
fn al_terminar_la_comprobacion_se_limpia_lo_en_curso_y_queda_el_resumen() {
    let mut panel = PanelComponentes {
        comprobando: true,
        en_curso: vec![(Componente::Deno, "algo".into())],
        versiones: vec![version(Componente::Deno, "v1")],
        ..PanelComponentes::default()
    };
    panel.terminar_comprobacion(vec!["listo".into()]);
    assert!(!panel.comprobando);
    assert_eq!(panel.en_curso, Vec::new());
    assert_eq!(panel.resultado, vec!["listo".to_string()]);
    assert_eq!(
        panel.versiones,
        vec![version(Componente::Deno, "v1")],
        "las versiones solo cambian con poner_versiones"
    );
}

/// C11: al actualizar, la versión de antes es la que se mostraba al
/// empezar y la nueva la que se muestra ahora; sin ellas, las del paquete.
/// Los demás resultados no cambian.
#[test]
fn el_resultado_usa_las_versiones_que_se_muestran() {
    let mut panel = PanelComponentes {
        versiones: vec![version(Componente::Ffmpeg, "n8.1.3")],
        ..PanelComponentes::default()
    };
    panel.empezar_comprobacion();
    assert!(panel.comprobando);
    panel.poner_versiones(vec![version(Componente::Ffmpeg, "n8.1.4")]);
    let actualizado = || ResultadoComprobacion::Actualizado {
        anterior: Some("n8.0".into()),
        nueva: "n8.1".into(),
    };
    assert_eq!(
        panel.describir_resultados(&[(Componente::Ffmpeg, actualizado())]),
        vec!["ffmpeg: actualizado de n8.1.3 a n8.1.4.".to_string()]
    );
    assert_eq!(
        panel.describir_resultados(&[(Componente::Deno, actualizado())]),
        vec!["deno: actualizado de n8.0 a n8.1.".to_string()]
    );
    assert_eq!(
        panel.describir_resultados(&[(Componente::Ffmpeg, ResultadoComprobacion::AlDia)]),
        vec![textos::describir_comprobacion(
            Componente::Ffmpeg,
            &ResultadoComprobacion::AlDia
        )]
    );
}
