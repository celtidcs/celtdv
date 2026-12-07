//! Pruebas de `plataforma`.

use super::*;

#[test]
fn detecta_windows_y_linux_x86_64() {
    assert!(matches!(
        Plataforma::desde("windows", "x86_64"),
        Ok(Plataforma::Windows)
    ));
    assert!(matches!(
        Plataforma::desde("linux", "x86_64"),
        Ok(Plataforma::Linux)
    ));
}

#[test]
fn rechaza_plataformas_no_soportadas() {
    assert!(Plataforma::desde("macos", "x86_64").is_err());
    assert!(Plataforma::desde("linux", "aarch64").is_err());
}

#[test]
fn windows_usa_yt_dlp_exe_y_ffmpeg_win64_zip() {
    let p = Plataforma::Windows;
    assert_eq!(p.binario_principal(Componente::YtDlp), "yt-dlp.exe");
    assert_eq!(p.binario_principal(Componente::Ffmpeg), "ffmpeg.exe");
    assert_eq!(p.binario_principal(Componente::Deno), "deno.exe");
    assert_eq!(p.formato_paquete(Componente::Ffmpeg), FormatoPaquete::Zip);
    assert_eq!(
        p.formato_paquete(Componente::YtDlp),
        FormatoPaquete::Ejecutable
    );
}

#[test]
fn linux_usa_yt_dlp_linux_y_ffmpeg_linux64_tar_xz() {
    let p = Plataforma::Linux;
    let ytdlp = p.binarios(Componente::YtDlp);
    assert_eq!(ytdlp.len(), 1);
    assert_eq!(ytdlp[0].nombre_en_paquete, "yt-dlp_linux");
    assert_eq!(ytdlp[0].nombre_instalado, "yt-dlp");
    assert_eq!(p.binario_principal(Componente::Ffmpeg), "ffmpeg");
    assert_eq!(p.formato_paquete(Componente::Ffmpeg), FormatoPaquete::TarXz);
    assert_eq!(p.binario_principal(Componente::Deno), "deno");
}

#[test]
fn ffmpeg_incluye_ffprobe_en_las_dos_plataformas() {
    for p in [Plataforma::Windows, Plataforma::Linux] {
        let nombres: Vec<_> = p
            .binarios(Componente::Ffmpeg)
            .iter()
            .map(|b| b.nombre_instalado)
            .collect();
        assert_eq!(nombres.len(), 2);
        assert!(nombres.iter().any(|n| n.starts_with("ffprobe")));
    }
}

#[test]
fn ningun_nombre_instalado_tiene_separadores() {
    for p in [Plataforma::Windows, Plataforma::Linux] {
        for c in Componente::TODOS {
            for b in p.binarios(c) {
                assert!(!b.nombre_instalado.contains(['/', '\\']));
                assert!(!b.nombre_instalado.is_empty());
            }
        }
    }
}
