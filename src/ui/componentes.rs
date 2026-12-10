//! Estado del panel Componentes: la comprobación en curso, su resultado,
//! las versiones instaladas y lo que se está haciendo con cada componente.
//! Lógica pura: las versiones las lee un hilo de trabajo y llegan con
//! [`PanelComponentes::poner_versiones`].

use crate::instalador::{EventoPreparacion, ResultadoComprobacion};
use crate::plataforma::Componente;
use crate::servicio::VersionInstalada;
use crate::textos;

/// Estado del panel Componentes.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PanelComponentes {
    /// Hay una comprobación en curso.
    pub comprobando: bool,
    /// Resultado de la última comprobación, una línea por componente.
    pub resultado: Vec<String>,
    /// Versiones instaladas.
    pub versiones: Vec<VersionInstalada>,
    /// Versiones que se mostraban al empezar la comprobación: las de antes
    /// de actualizar.
    pub versiones_al_empezar: Vec<VersionInstalada>,
    /// Lo que se está haciendo ahora con cada componente.
    pub en_curso: Vec<(Componente, String)>,
}

impl PanelComponentes {
    /// Anota un hito de la comprobación y devuelve su línea para el
    /// progreso. Mientras el componente no quede instalado, la línea queda
    /// como lo que se está haciendo con él.
    pub fn atender_evento(&mut self, evento: &EventoPreparacion) -> String {
        let linea = textos::describir_evento(evento);
        let componente = evento.componente();
        self.en_curso.retain(|(c, _)| *c != componente);
        if !matches!(evento, EventoPreparacion::Instalado(_)) {
            self.en_curso.push((componente, linea.clone()));
        }
        linea
    }

    /// Empieza una comprobación y recuerda las versiones que se mostraban.
    pub fn empezar_comprobacion(&mut self) {
        self.comprobando = true;
        self.versiones_al_empezar = self.versiones.clone();
    }

    /// Una línea por resultado, con las versiones que se muestran arriba:
    /// la de antes de empezar y la recién leída, que en ffmpeg es la que
    /// dice `ffmpeg -version` (`n8.1.4`) y no la del paquete (`n8.1`). Solo
    /// cambia lo que se escribe; la decisión de actualizar ya se tomó con
    /// la etiqueta del paquete.
    #[must_use]
    pub fn describir_resultados(
        &self,
        resultados: &[(Componente, ResultadoComprobacion)],
    ) -> Vec<String> {
        resultados
            .iter()
            .map(|(componente, resultado)| {
                describir_con_versiones_mostradas(
                    *componente,
                    resultado,
                    version_de(&self.versiones_al_empezar, *componente),
                    version_de(&self.versiones, *componente),
                )
            })
            .collect()
    }

    /// Pone las versiones instaladas, leídas en un hilo de trabajo.
    pub fn poner_versiones(&mut self, versiones: Vec<VersionInstalada>) {
        self.versiones = versiones;
    }

    /// Termina la comprobación con su `resumen`.
    pub fn terminar_comprobacion(&mut self, resumen: Vec<String>) {
        self.comprobando = false;
        self.en_curso.clear();
        self.resultado = resumen;
    }

    /// Una línea por componente: lo que se está haciendo con él o, si no se
    /// está haciendo nada, su versión instalada.
    #[must_use]
    pub fn lineas(&self) -> Vec<String> {
        self.versiones
            .iter()
            .map(|v| {
                self.en_curso
                    .iter()
                    .find(|(c, _)| *c == v.componente)
                    .map_or_else(
                        || textos::describir_version(v),
                        |(_, linea)| linea.trim().to_string(),
                    )
            })
            .collect()
    }
}

/// Versión mostrada de `componente` en `versiones`, si la hay.
fn version_de(versiones: &[VersionInstalada], componente: Componente) -> Option<&str> {
    versiones
        .iter()
        .find(|v| v.componente == componente)
        .and_then(|v| v.version.as_deref())
}

/// El resultado de `componente` con `antes` y `ahora` en lugar de las
/// etiquetas de los paquetes, cuando se conocen. Lógica pura.
fn describir_con_versiones_mostradas(
    componente: Componente,
    resultado: &ResultadoComprobacion,
    antes: Option<&str>,
    ahora: Option<&str>,
) -> String {
    match resultado {
        ResultadoComprobacion::Actualizado { anterior, nueva } => {
            let mostrado = ResultadoComprobacion::Actualizado {
                anterior: anterior
                    .as_ref()
                    .map(|etiqueta| antes.map_or_else(|| etiqueta.clone(), String::from)),
                nueva: ahora.map_or_else(|| nueva.clone(), String::from),
            };
            textos::describir_comprobacion(componente, &mostrado)
        }
        _ => textos::describir_comprobacion(componente, resultado),
    }
}

#[cfg(test)]
#[path = "componentes/pruebas.rs"]
mod pruebas;
