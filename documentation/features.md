Funcionalidades de CeltDV

Este documento describe con detalle todo lo que hace CeltDV y cómo lo hace. El manual de uso, documentation/usage.md, explica lo mismo desde el punto de vista de quien lo usa.


Portabilidad

CeltDV funciona en Windows y en Linux de 64 bits sin instalar nada en el sistema. Al abrirse busca el archivo celtdv.toml junto al ejecutable y, si no existe, lo crea con los valores por defecto. Todo lo demás lo guarda en la carpeta de datos, que por defecto se llama celtdv-datos y está también junto al ejecutable: las herramientas, sus cachés, los archivos temporales, el historial y el registro de errores.

No escribe en APPDATA, en la carpeta personal ni en las carpetas XDG de Linux, y no modifica el PATH. yt-dlp se lanza por su ruta completa y recibe en sus argumentos dónde están ffmpeg, deno y su caché, y deno recibe en su entorno dónde guardar la suya. En Linux, el propio CeltDV indica al controlador gráfico Mesa que guarde su caché dentro de la carpeta de datos, salvo que ya tengas definida esa variable.


Herramientas siempre al día

yt-dlp, ffmpeg con ffprobe y deno se descargan de sus publicaciones oficiales en GitHub. Al arrancar, y cuando pulsas Buscar actualizaciones en el panel Componentes, CeltDV consulta la última publicación de cada uno. Al arrancar lo hace como mucho una vez por intervalo, que por defecto es de 24 horas para yt-dlp y de 30 días para ffmpeg y deno, y se puede cambiar en la configuración.

Cuando hay una versión nueva, primero descarga el archivo y la lista oficial de huellas sha256 de esa misma publicación y compara la huella. Si no coincide, o si el archivo no aparece en la lista, lo borra y no instala nada.

Después coloca el binario nuevo al lado del instalado, con otro nombre, y lo ejecuta para pedirle su versión. Solo si responde bien sustituye al anterior; si no, se queda con el anterior. La sustitución es completa o no es: ffmpeg trae dos programas, ffmpeg y ffprobe, y si al sustituir el segundo algo falla, el primero vuelve a su versión anterior.

Si hay una descarga de vídeo en marcha, la sustitución espera a que termine. Sin red, CeltDV sigue usando lo que ya tiene instalado. El panel Componentes muestra la versión de cada herramienta, cuándo se comprobó y cómo acabó la última comprobación.


Por qué no se verifica la firma criptográfica

La integridad de las herramientas se apoya en la huella sha256 oficial de cada archivo, que se obtiene por HTTPS de la misma publicación que el archivo. La firma criptográfica no se verifica, por los motivos que siguen, comprobados el 6 de diciembre de 2026.

yt-dlp sí firma su lista de huellas: cada publicación trae el archivo SHA2-256SUMS.sig, y la clave pública, que es una clave RSA, está en su repositorio oficial. Así lo explica su README en el apartado Release Files (https://github.com/yt-dlp/yt-dlp/blob/master/README.md#release-files), y la clave está en https://github.com/yt-dlp/yt-dlp/blob/master/public.key.

ffmpeg, en la compilación de BtbN, no publica firmas. Cada publicación solo trae los archivos y la lista checksums.sha256 (https://github.com/BtbN/FFmpeg-Builds/releases).

deno tampoco publica firmas. Cada publicación trae un archivo de huella por cada paquete (https://github.com/denoland/deno/releases/tag/v2.9.8).

Para verificar la firma de yt-dlp haría falta una biblioteca de OpenPGP en Rust. La más clara es rPGP, el crate pgp, que está mantenido, porque su versión 0.21.1 es del 11 de noviembre de 2026 (https://crates.io/crates/pgp), y auditado (https://github.com/rpgp/rpgp/blob/main/docs/SECURITY_STATUS.md). Pero depende de forma obligatoria del crate rsa en su versión 0.9 (https://crates.io/crates/pgp/0.21.1/dependencies), que tiene abierta la vulnerabilidad RUSTSEC-2023-0071, corregida solo a partir de la versión 0.10 (https://rustsec.org/advisories/RUSTSEC-2023-0071.html). Añadirla haría fallar la auditoría de dependencias, que en este proyecto no admite ninguna vulnerabilidad. La otra opción, sequoia-openpgp (https://crates.io/crates/sequoia-openpgp), usa por defecto Nettle, una biblioteca en C del sistema, lo que rompería el ejecutable portable, y su motor escrito solo en Rust depende también del crate rsa 0.9.

La firma de yt-dlp se verificará cuando haya una biblioteca de OpenPGP que pase la auditoría, por ejemplo cuando rPGP pase a la versión 0.10 de rsa. Para ffmpeg y deno no hay nada que verificar mientras no publiquen firmas.


Consulta de formatos y resolución exacta

Al pulsar Consultar formatos, o Enter en la dirección, CeltDV pregunta a yt-dlp qué formatos tiene el vídeo y muestra sus resoluciones reales, ordenadas de mayor a menor, con la tasa de fotogramas cuando hay varias para la misma altura. Si eliges una, se descarga exactamente esa altura y, si elegiste también la tasa de fotogramas, como mucho esa. Mejor disponible deja que yt-dlp elija la mejor calidad.


El contenedor del vídeo

CeltDV nunca recodifica el vídeo: lo guarda con los mismos códecs con los que lo ofrece el sitio y solo cambia el contenedor, es decir, el tipo de archivo que los envuelve. El contenedor es siempre mkv, porque admite cualquier códec de vídeo y de audio de los que ofrecen los sitios, como H.264, VP8, VP9, AV1, Opus o AAC, y así cambiar de contenedor nunca falla.

Cuando yt-dlp tiene que juntar una pista de vídeo y otra de audio, CeltDV le pide mkv con la opción --merge-output-format mkv. El README de yt-dlp dice de esa opción que indica los contenedores que se pueden usar al juntar formatos y que no se usa si no hay que juntar nada (https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.12.06/README.md).

Cuando el vídeo viene en un solo archivo, CeltDV le pasa mkv en la opción --remux-video, que según el mismo README cambia el vídeo a otro contenedor si hace falta. Ese README avisa de que el cambio falla si el contenedor de destino no admite los códecs, y por eso el destino es mkv y nunca mp4: antes, con Mejor disponible y el vídeo de prueba de Wikimedia, cuyo original es un webm con vídeo VP8, el cambio a mp4 fallaba y quedaba un mp4 roto. CeltDV no usa nunca la opción --recode-video, que recodifica.

El resultado es siempre un archivo mkv válido, y en la carpeta solo queda ese archivo. La prueba de integración lo comprueba para Mejor disponible y para una resolución exacta: el archivo tiene la extensión mkv, su cabecera es la de un mkv y no la de un webm, y ffprobe lee su altura.


Listas de reproducción

Si la dirección es una lista, la consulta muestra sus vídeos con una casilla cada uno, además de los botones Marcar todos y Desmarcar todos. Se elige una resolución máxima común y los vídeos marcados se descargan en orden, uno detrás de otro, con un indicador del vídeo por el que va. Un vídeo que falla no detiene los demás, y al final se resume cuántos fallaron.


Solo audio

Con Solo audio se extrae el sonido del vídeo y se guarda en mp3, con la mejor calidad que permite la escala de yt-dlp.


Detener

El botón Detener pasa el estado a Deteniendo, termina yt-dlp y todos los procesos que haya lanzado, ffmpeg incluido, borra los archivos a medias que yt-dlp deja mientras descarga, que son los .part, los .ytdl y los fragmentos, y deja el estado en Cancelada. En una lista, detiene también los vídeos que faltaban.

En Linux, yt-dlp se lanza en su propio grupo de procesos y se termina el grupo entero; en Windows se termina el árbol de procesos completo con taskkill.

Si pulsas Detener justo cuando yt-dlp está arrancando, la petición no se pierde. La marca de detener y el proceso se registran bajo el mismo cerrojo, y si el proceso arranca después de que pidieras detener, CeltDV lo termina en cuanto lo registra.


Historial

Cada descarga, completada, cancelada o fallida, queda en el panel Historial con su fecha, su título, su formato, su resultado y su carpeta. El botón Abrir carpeta abre la carpeta de una entrada y Borrar historial lo vacía.

El historial se guarda en el archivo historial.json de la carpeta de datos, escribiendo primero un archivo nuevo y renombrándolo después, para que un corte a mitad no lo estropee. Si aun así el archivo se daña, CeltDV lo aparta con la terminación .danado, arranca con el historial vacío y avisa.


Aviso de versión nueva

Al arrancar, CeltDV consulta en segundo plano si hay una versión publicada más reciente de sí mismo y, si la hay, muestra un aviso con el enlace. Se puede desactivar en la sección del aviso de versión de celtdv.toml.


Icono

La ventana y el ejecutable de Windows llevan el icono de CeltDV. El icono se dibuja por código, en el módulo icono, y se guarda en la carpeta recursos como celtdv.ico para el ejecutable de Windows.


Progreso, errores y protección contra un uso incorrecto

La salida de yt-dlp aparece línea a línea, y las líneas de error llevan delante la marca [!]. Los fallos se anotan también, con su fecha y su causa, en el archivo errores.log de la carpeta registro, dentro de la carpeta de datos.

El botón Descargar está desactivado mientras la dirección está vacía o hay trabajo en marcha.

La carpeta de destino tiene que ser una ruta completa de una carpeta que exista y en la que se pueda escribir. Si no lo es, se muestra el motivo y no se lanza nada. La carpeta se le pasa a yt-dlp aparte del nombre del archivo, de modo que un signo de porcentaje en su nombre nunca se interpreta como parte de una plantilla.

La dirección tiene que empezar por http:// o https:// y no puede tener espacios. Se le pasa a yt-dlp detrás de dos guiones, así que nunca se puede confundir con una opción.
