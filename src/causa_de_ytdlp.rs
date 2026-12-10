//! Causas conocidas de los errores de yt-dlp, para explicarlas en español.
//!
//! yt-dlp escribe sus errores en inglés en una línea que empieza por
//! `ERROR:`. Las que se repiten al descargar de cualquier sitio (hay que
//! iniciar sesión, el vídeo es privado o pide demostrar la edad, el sitio
//! no está admitido, el vídeo no existe, es un directo que no se puede ver,
//! el sitio rechaza la petición o tarda demasiado, no hay conexión, el país
//! está bloqueado o hay DRM) se reconocen aquí por
//! fragmentos de su texto, para que el usuario lea la causa en español.
//! Los fragmentos salen de los mensajes reales de yt-dlp 2026.12.06 vistos
//! al descargar de varios sitios y de su código (por ejemplo
//! `extractor/youtube/_video.py`, que reconoce «confirm your age»,
//! `networking/_requests.py`, que escribe «Connection to … timed out», y
//! `utils/_utils.py`, que escribe «The channel is not currently live»)
//! (<https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/yt_dlp/utils/_utils.py>
//! y los extractores de cada sitio). Un error que no encaja en ninguna
//! queda sin clasificar: se explica con un mensaje general en español y
//! el texto original va debajo como detalle técnico.
//!
//! Lógica pura.

/// Causa reconocida de un error de yt-dlp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CausaConocida {
    /// El vídeo está protegido contra copia (DRM).
    ProtegidoConDrm,
    /// Hay que iniciar sesión, dar cookies o una contraseña.
    ExigeSesion,
    /// El sitio no deja verlo desde el país de la conexión.
    BloqueadoEnElPais,
    /// La dirección no es de ningún sitio que yt-dlp sepa descargar.
    SitioNoAdmitido,
    /// El vídeo no existe o el sitio ya no lo ofrece.
    NoDisponible,
    /// El sitio rechaza la petición (HTTP 403), por ejemplo porque bloquea
    /// las descargas automáticas desde esa conexión.
    Rechazada,
    /// No se pudo conectar con el sitio.
    SinConexion,
    /// El vídeo es privado.
    Privado,
    /// El sitio exige demostrar la edad con una cuenta.
    RestringidoPorEdad,
    /// Es un directo que aún no ha empezado o que terminó sin grabación.
    DirectoNoDisponible,
    /// El sitio tardó demasiado en responder.
    TiempoAgotado,
}

/// Fragmentos, en minúsculas, de cada causa, en el orden en que se miran:
/// la primera que encaja decide. Un vídeo con DRM puede pedir además sesión;
/// un vídeo privado o con restricción de edad dice también «sign in»; un
/// bloqueo por país y un directo que no ha empezado dicen también que no
/// está disponible; y un tiempo agotado nombra la conexión.
const FRAGMENTOS: [(CausaConocida, &[&str]); 11] = [
    (
        CausaConocida::ProtegidoConDrm,
        &["drm protected", "drm protection"],
    ),
    (
        CausaConocida::Privado,
        &["private video", "this video is private", "video is private"],
    ),
    (
        CausaConocida::RestringidoPorEdad,
        &["confirm your age", "age-restricted", "age restricted"],
    ),
    (
        CausaConocida::ExigeSesion,
        &[
            "log in",
            "logged-in",
            "login required",
            "sign in",
            "--cookies",
            "registered users",
            "requires authentication",
            "password",
        ],
    ),
    (
        CausaConocida::BloqueadoEnElPais,
        &[
            "in your country",
            "from your location",
            "geo restrict",
            "geo-restrict",
        ],
    ),
    (CausaConocida::SitioNoAdmitido, &["unsupported url"]),
    (
        CausaConocida::DirectoNoDisponible,
        &[
            "live event will begin",
            "live event has ended",
            "is not currently live",
        ],
    ),
    (
        CausaConocida::NoDisponible,
        &[
            "http error 404",
            "not found",
            "video unavailable",
            "video is unavailable",
            "does not exist",
            "has been removed",
            "no longer available",
        ],
    ),
    (
        CausaConocida::Rechazada,
        &[
            "http error 403",
            "forbidden",
            "http error 401",
            "unauthorized",
        ],
    ),
    (CausaConocida::TiempoAgotado, &["timed out", "timeout"]),
    (
        CausaConocida::SinConexion,
        &[
            "connection",
            "transporterror",
            "name or service not known",
            "temporary failure in name resolution",
            "getaddrinfo",
            "network is unreachable",
        ],
    ),
];

/// La causa conocida de una línea de error de yt-dlp, si la hay.
#[must_use]
pub fn causa_conocida(linea: &str) -> Option<CausaConocida> {
    let minusculas = linea.to_lowercase();
    FRAGMENTOS
        .iter()
        .find(|(_, fragmentos)| fragmentos.iter().any(|f| minusculas.contains(f)))
        .map(|(causa, _)| *causa)
}

#[cfg(test)]
mod pruebas;
