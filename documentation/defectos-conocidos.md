Defectos conocidos de CeltDV

Aquí se recogen los fallos y los límites que se conocen de CeltDV y lo que todavía no se ha podido comprobar. Si encuentras algo que no esté aquí, cuéntalo en el repositorio del proyecto.


Fallos conocidos

En la versión 0.4.1 no se conoce ningún fallo abierto de CeltDV. Los fallos corregidos en cada versión están en el historial de cambios, documentation/changelog.md.

Límites conocidos

ffmpeg y deno no firman sus publicaciones, así que de ellos solo se puede comprobar la huella sha256 oficial de cada archivo, que se descarga por HTTPS de la misma publicación. La lista de huellas de yt-dlp sí está firmada, y CeltDV comprueba su firma antes de instalar nada. El detalle, con sus fuentes, está en documentation/features.md.

El vídeo sale siempre en mkv, nunca en mp4. Es una decisión para no recodificar, no perder calidad y no dejar archivos rotos, porque mkv admite cualquier códec. Casi todos los reproductores lo abren, pero algún aparato antiguo que solo lea mp4 no podrá reproducirlo sin convertirlo antes con otro programa.

CeltDV no inicia sesión en ningún sitio ni usa las cookies del navegador, así que no descarga lo que exige una cuenta o una contraseña. Hoy eso incluye las páginas de vimeo.com: yt-dlp necesita sesión para descargar sus vídeos, también los públicos, así que ahí CeltDV solo puede explicar que hace falta iniciar sesión. La dirección del reproductor, player.vimeo.com, sí se descarga cuando el vídeo se puede incrustar. Tampoco descarga contenido protegido con DRM, que yt-dlp no admite.

Para saber si un archivo que ya está en la carpeta es el mismo vídeo, CeltDV mira el historial. Si el historial no lo conoce, por ejemplo porque se borró, CeltDV no puede saber de dónde salió y descarga el vídeo otra vez con su identificador en el nombre, en lugar de darlo por descargado. Lo mismo pasa si el mismo vídeo se pide con otra dirección, por ejemplo una corta de youtu.be y la larga de youtube.com: el historial compara la dirección tal como se escribió. Así nunca se pierde un vídeo, aunque en esos casos puede quedar una copia repetida.

cargo audit avisa de que cuatro bibliotecas ya no tienen quien las mantenga: ttf-parser, zbus_names, zvariant y zvariant_derive. Solo entran en Linux, por dentro de otras: ttf-parser la usa winit, a través de eframe, para dibujar el marco de la ventana en Wayland, y las otras tres las usan la accesibilidad de egui y rfd, el diálogo de elegir carpeta, para hablar con D-Bus. No son vulnerabilidades, CeltDV no las usa directamente y no se pueden cambiar hasta que lo hagan esas bibliotecas; se revisan en cada versión.

CeltDV depende de yt-dlp para hablar con los sitios de vídeo. Si un sitio cambia y yt-dlp todavía no se ha adaptado, la descarga falla hasta que se publica un yt-dlp nuevo, que CeltDV instala en cuanto lo encuentra.


Lo que todavía no se ha comprobado

La ventana se ha abierto y manejado entera en un escritorio de Windows 11 con Mesa, un controlador de OpenGL por software, y en Linux se ha comprobado que abre y se mantiene abierta en un servidor gráfico virtual X11 y en un compositor Wayland sin pantalla. No se ha visto con el controlador de una tarjeta gráfica real, ni en Windows ni en un escritorio Linux. Sin OpenGL 2.0, CeltDV no abre la ventana y lo avisa; eso se ha comprobado en una máquina virtual sin aceleración 3D. En las pruebas automáticas se maneja sin ventana.

No se han probado Twitch, X ni TikTok. yt-dlp los admite, pero muchos de sus vídeos exigen sesión.

No se ha visto el icono de la ventana en la barra de un escritorio Wayland real, con la entrada de escritorio del paquete instalada como explica documentation/usage.md. El compositor de prueba no muestra iconos de ventana.
