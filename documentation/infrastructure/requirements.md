Requisitos de CeltDV

Este documento dice qué hace falta para ejecutar CeltDV y para compilarlo, y qué dependencias usa.


Para ejecutarlo

Hace falta Windows 10 u 11 de 64 bits, o un Linux de 64 bits con glibc 2.43 o posterior y un entorno gráfico, sea X11 o Wayland. La ventana se dibuja con OpenGL, así que la tarjeta gráfica y su controlador tienen que ofrecer OpenGL 2.0 o posterior; si no, CeltDV no abre la ventana, lo avisa con un diálogo del sistema y lo deja en el registro de errores. Algunas máquinas virtuales sin aceleración 3D no lo ofrecen. Conviene tener alrededor de 1 GB libre junto al ejecutable: unos 460 MB en Windows o 490 MB en Linux para las herramientas, y el resto como margen para descomprimir sus paquetes cuando se actualizan. Hace falta conexión a internet para descargar vídeos y, si se usa solo el ejecutable sin el paquete, también la primera vez. Hay que poder escribir en la carpeta del ejecutable, pero no hacen falta permisos de administrador.

No hay que instalar yt-dlp, ffmpeg ni deno: vienen en el paquete, o CeltDV los descarga junto al ejecutable con su huella oficial comprobada.


Para compilarlo

Hace falta Rust 1.95 o posterior, instalado con rustup (https://rustup.rs/). En Windows hacen falta además las Build Tools de Visual Studio con C++ y el SDK de Windows, que rustup pide durante la instalación; el SDK aporta el compilador de recursos rc.exe, que incrusta el icono en el ejecutable. En Linux hacen falta un compilador de C y las bibliotecas de desarrollo de X11, xkbcommon y GTK 3, que instala el guion documentation/infrastructure/setup.sh.


Dependencias

La ventana y la interfaz usan eframe y egui en su versión 0.37, con el dibujo por OpenGL y la accesibilidad activada. winit 0.30 no se usa directamente en el código: se declara para conservar sus características por defecto al desactivar las de eframe.

La biblioteca aviso-version-github, en su versión 0.3.1 y copiada en la carpeta bibliotecas, da el aviso de versión nueva y aporta el cliente HTTPS, ureq 3 con rustls, que se usa también para descargar las herramientas. La biblioteca inspeccion-egui, en su versión 0.1.2 y en la misma carpeta, da el modo de inspección sin ventana. Las dos son del mismo autor que CeltDV y tienen su misma licencia, GPL-3.0 o posterior.

Según sus manifiestos, las dependencias de red tienen licencias permisivas: ureq y ureq-proto son MIT o Apache-2.0; rustls, Apache-2.0, ISC o MIT; rustls-webpki, ISC; rustls-pki-types, MIT o Apache-2.0; webpki-roots, CDLA-Permissive-2.0; ring, Apache-2.0 e ISC; y winreg, que solo se usa en Windows, MIT. rsa, con la que se comprueba la firma de yt-dlp, es MIT o Apache-2.0.

rfd 0.15 abre el diálogo del sistema para elegir una carpeta y el aviso de que la ventana no se puede abrir, y dirs 5 sirve para proponer la carpeta de descargas del usuario como destino. zip 9, solo con deflate, extrae los zip de ffmpeg en Windows y los de deno. tar 0.4 y lzma-rs 0.3 extraen el tar.xz de ffmpeg en Linux. sha2 0.10 calcula las huellas sha256. rsa 0.10, solo con PKCS #1 v1.5, comprueba la firma RSA de la lista de huellas de yt-dlp, y base64 0.23 lee la clave pública de yt-dlp que va dentro del programa. serde 1, serde_json 1, que el Cargo.lock fija en la 1.0.157, y toml 0.8 leen y escriben la configuración, la respuesta de yt-dlp y el historial. nix 0.30, solo en Linux, detiene el grupo de procesos de una descarga. embed-resource 3 se usa al compilar, para incrustar el icono en el ejecutable de Windows. tempfile 3 y sha1 0.10 se usan solo en las pruebas; sha1 calcula la huella OpenPGP de la clave incluida para comprobar la que fija el código.
