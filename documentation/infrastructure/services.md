Servicios y herramientas externas

CeltDV no fija versiones de sus herramientas: instala la última publicación oficial de cada una y la comprueba con la lista de huellas sha256 que publica el propio proyecto en esa publicación. Las direcciones, los nombres de los archivos y los intervalos están en las secciones de cada componente de celtdv.toml.


yt-dlp

yt-dlp es el motor de descarga de vídeo. Su última publicación sale de la redirección de https://github.com/yt-dlp/yt-dlp/releases/latest, y los archivos que se descargan son yt-dlp.exe en Windows y yt-dlp_linux en Linux. Las huellas están en el archivo SHA2-256SUMS de cada publicación, firmado en SHA2-256SUMS.sig con la clave de yt-dlp, que CeltDV comprueba antes de usarlo. Se comprueba cada 24 horas. Su licencia es The Unlicense, de dominio público. CeltDV lo lanza como un proceso hijo, por su ruta completa, y lee su salida por tuberías.

CeltDV le pasa los argumentos uno a uno, sin ninguna consola en medio, y los construye siempre así.

En todas las llamadas le pide que no lea ninguna configuración del usuario, con --ignore-config; que escriba el progreso en líneas separadas, con --newline; que guarde su caché en la carpeta cache-yt-dlp de la carpeta de datos, con --cache-dir; que busque ffmpeg en la carpeta bin, con --ffmpeg-location; y que use como único motor de JavaScript el deno de esa misma carpeta, con --no-js-runtimes seguido de --js-runtimes y la ruta de deno.

Para consultar un vídeo o una lista añade --dump-single-json y --flat-playlist, y después dos guiones y la dirección.

Para descargar añade --no-playlist; --print-to-file con la plantilla after_move:filepath y la ruta del archivo rutas-finales.txt de la carpeta tmp, para saber dónde quedó cada archivo; -P con la carpeta de destino; y -o con la plantilla del nombre, que es solo el título y la extensión. La carpeta va en -P y no dentro de la plantilla de -o para que un signo de porcentaje en su nombre no se interprete. La ruta de --print-to-file, en cambio, sí es una plantilla para yt-dlp, así que en ella cada signo de porcentaje se escribe doblado.

Para el audio añade -x, --audio-format mp3 y --audio-quality 0, que es la mejor calidad.

Para una resolución exacta de altura H, y como mucho F fotogramas por segundo si se eligieron, usa el selector de formato bv*[height=H][fps<=?F]+ba/b[height=H][fps<=?F]. Para la mejor calidad usa bv*+ba/b, y para una lista con una resolución máxima de N líneas usa ese mismo selector con la ordenación -S res:N.

En todo vídeo añade --merge-output-format mkv y --remux-video mkv, de modo que el vídeo sale siempre en mkv, sin recodificar nunca. El porqué está en documentation/features.md.

Siempre termina con dos guiones y la dirección del vídeo, para que nunca se pueda confundir con una opción.


ffmpeg

ffmpeg mezcla el vídeo y el audio, cambia el contenedor sin recodificar y convierte el audio a mp3; ffprobe, que viene con él, analiza los archivos. Se usa la compilación de FFmpeg-Builds (https://github.com/FFmpeg-Builds/FFmpeg-Builds), al que hoy redirige el antiguo repositorio de BtbN. Su última publicación sale de la redirección de https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/latest y lleva siempre la etiqueta latest, y los archivos que se descargan son el zip win64-gpl-8.1 en Windows y el tar.xz linux64-gpl-8.1 en Linux. Las huellas están en el archivo checksums.sha256 de la publicación. Como la etiqueta no cambia, se actualiza cuando cambia la huella oficial del archivo. Se comprueba cada 30 días.

Su licencia es la de la variante gpl de FFmpeg-Builds. Qué versión de la GPL aplica no se ha encontrado en su README, así que el paquete incluye la nota de licencias de FFmpeg y los textos de la GPL 2 y 3 publicados por la FSF. A ffmpeg no lo llama CeltDV sino yt-dlp.

Se eligió la compilación de FFmpeg-Builds porque publica compilaciones estáticas para Windows y Linux con un archivo de huellas por publicación. La rama 8.1 se fija en el nombre del archivo para no saltar a otra versión mayor sin probarla antes.


deno

deno es el motor de JavaScript que yt-dlp necesita para resolver los retos de YouTube (https://github.com/yt-dlp/yt-dlp/wiki/EJS). Su última publicación sale de la redirección de https://github.com/denoland/deno/releases/latest, y los archivos que se descargan son deno-x86_64-pc-windows-msvc.zip en Windows y deno-x86_64-unknown-linux-gnu.zip en Linux. La huella de cada paquete está en un archivo con su mismo nombre y la terminación .sha256sum, en la misma publicación. Se comprueba cada 30 días. Su licencia es MIT. Lo llama yt-dlp, y su caché va a la carpeta portable gracias a la variable DENO_DIR.


GitHub y el aviso de versión nueva

La biblioteca aviso-version-github consulta, en un hilo aparte, la última publicación del repositorio celtidcs/celtdv, según la sección del aviso de versión de celtdv.toml. Mientras el repositorio no tenga ninguna publicación estable, no hay nada más nuevo que avisar: CeltDV no muestra nada ni anota nada en el registro. Solo anota el caso en que el repositorio no existe o no es público, o en que la consulta falla por otra causa.


Sitios de vídeo

CeltDV no habla con YouTube ni con ningún otro sitio de vídeo: toda esa comunicación la hace yt-dlp. Para los vídeos públicos no hace falta identificarse.
