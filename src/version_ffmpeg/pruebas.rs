//! Pruebas de `version_ffmpeg`.

use super::*;

/// Primera línea real de ffmpeg n8.1 de FFmpeg-Builds para Windows.
const SALIDA_WINDOWS: &str = "ffmpeg version n8.1.4-6-gb017be31ff-20261209 Copyright (c) 2000-2026 the FFmpeg developers\nbuilt with gcc 15.2.0 (crosstool-NG 1.28.0.21_3c5cc17)\n";

#[test]
fn la_version_de_ffmpeg_builds_es_la_etiqueta_completa() {
    assert_eq!(version_de_ffmpeg(SALIDA_WINDOWS), Some("n8.1.4".into()));
    assert_eq!(
        version_de_ffmpeg("ffmpeg version n7.1.2-27-g0a1b2c3d-20261201 Copyright"),
        Some("n7.1.2".into())
    );
}

#[test]
fn una_version_sin_git_describe_se_muestra_entera() {
    assert_eq!(
        version_de_ffmpeg("ffmpeg version 8.0 Copyright (c) 2000-2026"),
        Some("8.0".into())
    );
    assert_eq!(
        version_de_ffmpeg("ffmpeg version 6.1.1-3ubuntu5 Copyright"),
        Some("6.1.1-3ubuntu5".into())
    );
    assert_eq!(
        version_de_ffmpeg("ffmpeg version n8.1-dev-12-xyz Copyright"),
        Some("n8.1-dev-12-xyz".into())
    );
}

#[test]
fn lo_que_no_es_la_salida_de_ffmpeg_no_da_version() {
    assert_eq!(version_de_ffmpeg(""), None);
    assert_eq!(version_de_ffmpeg("ffprobe version n8.1.4 Copyright"), None);
    assert_eq!(version_de_ffmpeg("ffmpeg version "), None);
    assert_eq!(version_de_ffmpeg("\nffmpeg version n8.1.4"), None);
}
