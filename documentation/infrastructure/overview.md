Visión general de la infraestructura

Este documento cuenta qué partes tiene CeltDV cuando está en marcha, dónde vive cada una, cómo llega allí y con qué se comunica.


Componentes

El usuario abre el ejecutable de CeltDV, celtdv.exe en Windows o celtdv en Linux, que es un programa de Rust con la interfaz hecha en egui y que lee su configuración de celtdv.toml, a su lado. Para cada descarga, CeltDV lanza yt-dlp como un proceso aparte, por su ruta completa dentro de la carpeta bin de celtdv-datos, y lee su salida por tuberías. yt-dlp, a su vez, llama a ffmpeg y a ffprobe para mezclar las pistas y cambiar el contenedor, porque CeltDV le dice dónde están, y a deno para resolver los retos de JavaScript de algunos sitios, porque CeltDV le dice también dónde está.


Dónde vive cada parte

El ejecutable de CeltDV está en la carpeta que elija el usuario, que es quien lo copia allí. El archivo celtdv.toml está junto al ejecutable, y si falta lo crea el propio programa.

yt-dlp, ffmpeg, ffprobe y deno están en la carpeta bin de celtdv-datos. Llegan en el paquete o los descarga el programa, y en los dos casos con su huella sha256 oficial comprobada.

Las cachés de yt-dlp y de deno están en las carpetas cache-yt-dlp y cache-deno de celtdv-datos, y las crean esos mismos programas. Las licencias de las herramientas están en la carpeta licencias de celtdv-datos y las incluye el paquete. Sus textos se guardan en el repositorio, en recursos/licencias, cada uno con su origen oficial y su huella sha256 fijados en xtask/empaquetado.toml, de modo que crear el paquete no depende de descargarlos. El historial es el archivo historial.json de celtdv-datos y el registro de errores, el archivo errores.log de la carpeta registro; los dos los escribe el programa.


Variables de entorno

CeltDV no modifica las variables de entorno del sistema. Solo define DENO_DIR para el proceso de yt-dlp, de modo que deno guarde su caché en la carpeta portable, y, dentro de su propio proceso y solo si no está ya definida, MESA_SHADER_CACHE_DIR, para que el controlador gráfico Mesa de Linux guarde su caché en la carpeta cache-graficos de celtdv-datos y no en la carpeta personal. Las pruebas con red aceptan la variable CELTDV_URL_PRUEBA para cambiar el vídeo de prueba.


Red

La aplicación no abre ningún puerto. Sus conexiones propias son todas por HTTPS a GitHub, y son tres: la consulta de las últimas publicaciones de yt-dlp, ffmpeg y deno, que lee la redirección de la página de la última publicación de cada uno, sin usar la API de GitHub; la descarga de sus archivos, de sus listas de huellas y de la firma de la de yt-dlp; y la consulta de la última versión de CeltDV para el aviso de versión nueva. Las descargas de vídeo las hace yt-dlp, no CeltDV.


Archivos temporales

Las descargas de las herramientas y el tar intermedio de ffmpeg se guardan en la carpeta tmp de celtdv-datos y se borran al terminar, también si la huella no coincide. Un programa nuevo se coloca con la terminación .nuevo hasta que se comprueba que arranca. yt-dlp deja archivos .part en la carpeta de destino mientras descarga y los renombra al terminar; si se pulsa Detener, CeltDV los borra.
