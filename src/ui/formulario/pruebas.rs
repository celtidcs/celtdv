use super::*;

fn url(texto: &str) -> UrlVideo {
    let Ok(url) = UrlVideo::nueva(texto) else {
        panic!("URL de prueba no válida: {texto}");
    };
    url
}

fn consultado(texto: &str, consulta: EstadoConsulta) -> Formulario {
    Formulario {
        url: texto.to_string(),
        url_consultada: texto.to_string(),
        consulta,
        ..Formulario::default()
    }
}

fn lista_de_dos() -> EstadoConsulta {
    EstadoConsulta::Lista {
        titulo: "Lista".into(),
        entradas: vec![
            EntradaMarcable {
                entrada: EntradaLista {
                    titulo: "uno".into(),
                    url: url("https://ejemplo.org/1"),
                },
                marcada: true,
            },
            EntradaMarcable {
                entrada: EntradaLista {
                    titulo: "dos".into(),
                    url: url("https://ejemplo.org/2"),
                },
                marcada: false,
            },
        ],
    }
}

const R720: Resolucion = Resolucion {
    alto: 720,
    fps: None,
};

#[test]
fn la_calidad_es_la_elegida_solo_si_la_consulta_es_de_esta_url() {
    let mut formulario = consultado("https://ejemplo.org/v", EstadoConsulta::Ninguna);
    formulario.resolucion = Some(R720);
    assert_eq!(formulario.calidad_video(), Calidad::Exacta(R720));
    formulario.url = " https://ejemplo.org/v ".into();
    assert_eq!(
        formulario.calidad_video(),
        Calidad::Exacta(R720),
        "se recortan los espacios"
    );
    formulario.url = "https://ejemplo.org/otro".into();
    assert_eq!(formulario.calidad_video(), Calidad::Mejor);
    formulario.url = "https://ejemplo.org/v".into();
    formulario.resolucion = None;
    assert_eq!(formulario.calidad_video(), Calidad::Mejor);
}

#[test]
fn descargar_solo_se_habilita_con_url_en_la_principal_y_sin_trabajo() {
    let formulario = consultado("https://ejemplo.org/v", EstadoConsulta::Ninguna);
    assert!(formulario.se_puede_descargar(false, true));
    assert!(!formulario.se_puede_descargar(true, true), "ya descargando");
    assert!(
        !formulario.se_puede_descargar(false, false),
        "fuera de la principal"
    );
    let consultando = Formulario {
        consulta: EstadoConsulta::Consultando,
        ..formulario.clone()
    };
    assert!(!consultando.se_puede_descargar(false, true));
    let vacio = Formulario {
        url: "   ".into(),
        ..formulario
    };
    assert!(!vacio.se_puede_descargar(false, true));
}

#[test]
fn de_una_lista_vigente_salen_solo_los_marcados_con_la_altura_maxima() {
    let mut formulario = consultado("https://ejemplo.org/lista", lista_de_dos());
    formulario.altura_maxima = Some(720);
    let Ok(trabajos) = formulario.trabajos() else {
        panic!("la lista debía dar trabajos");
    };
    assert_eq!(
        trabajos,
        vec![Trabajo {
            url: url("https://ejemplo.org/1"),
            titulo: "uno".into(),
            formato: Formato::Video(Calidad::Maxima(720)),
        }]
    );
    formulario.formato = EleccionFormato::Audio;
    let Ok(trabajos) = formulario.trabajos() else {
        panic!("la lista debía dar trabajos");
    };
    assert_eq!(trabajos[0].formato, Formato::Audio);
}

#[test]
fn una_lista_de_otra_url_no_cuenta_y_se_descarga_la_escrita() {
    let mut formulario = consultado("https://ejemplo.org/lista", lista_de_dos());
    formulario.url = "https://ejemplo.org/suelto".into();
    let Ok(trabajos) = formulario.trabajos() else {
        panic!("la URL escrita vale");
    };
    assert_eq!(
        trabajos,
        vec![Trabajo {
            url: url("https://ejemplo.org/suelto"),
            titulo: "https://ejemplo.org/suelto".into(),
            formato: Formato::Video(Calidad::Mejor),
        }]
    );
}

#[test]
fn un_video_consultado_da_su_titulo_y_una_url_no_valida_da_error() {
    let formulario = consultado(
        "https://ejemplo.org/v",
        EstadoConsulta::Video {
            titulo: "Título".into(),
            resoluciones: vec![R720],
        },
    );
    let Ok(trabajos) = formulario.trabajos() else {
        panic!("la URL vale");
    };
    assert_eq!(trabajos[0].titulo, "Título");
    let mal = Formulario {
        url: "no es una url".into(),
        ..Formulario::default()
    };
    assert!(mal.trabajos().is_err());
}

#[test]
fn empezar_una_consulta_la_deja_en_curso_o_fallida() {
    let mut formulario = Formulario {
        url: "https://ejemplo.org/v".into(),
        resolucion: Some(R720),
        ..Formulario::default()
    };
    assert_eq!(
        formulario.empezar_consulta(),
        Some(url("https://ejemplo.org/v"))
    );
    assert_eq!(formulario.consulta, EstadoConsulta::Consultando);
    assert_eq!(formulario.url_consultada, "https://ejemplo.org/v");
    assert_eq!(
        formulario.resolucion, None,
        "la resolución anterior no vale"
    );
    formulario.url = "no es una url".into();
    assert_eq!(formulario.empezar_consulta(), None);
    assert!(matches!(formulario.consulta, EstadoConsulta::Fallida(_)));
}

#[test]
fn la_respuesta_de_una_url_anterior_se_descarta() {
    let mut formulario = consultado("https://ejemplo.org/nueva", EstadoConsulta::Consultando);
    formulario.recibir_consulta("https://ejemplo.org/vieja", Err("tarde".into()));
    assert_eq!(formulario.consulta, EstadoConsulta::Consultando);
    formulario.recibir_consulta(
        "https://ejemplo.org/nueva",
        Ok(InfoConsulta::Lista {
            titulo: "L".into(),
            entradas: vec![EntradaLista {
                titulo: "uno".into(),
                url: url("https://ejemplo.org/1"),
            }],
        }),
    );
    let EstadoConsulta::Lista { entradas, .. } = &formulario.consulta else {
        panic!("debía quedar una lista");
    };
    assert!(
        entradas.iter().all(|e| e.marcada),
        "todas marcadas al llegar"
    );
    formulario.recibir_consulta("https://ejemplo.org/nueva", Err("fallo".into()));
    assert_eq!(formulario.consulta, EstadoConsulta::Fallida("fallo".into()));
}
