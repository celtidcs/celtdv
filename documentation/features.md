Funcionalidades de CeltDV

Este documento describe con detalle todo lo que hace CeltDV y cómo lo hace. El manual de uso, documentation/usage.md, explica lo mismo desde el punto de vista de quien lo usa.


Portabilidad

CeltDV funciona en Windows y en Linux de 64 bits sin instalar nada en el sistema. Al abrirse busca el archivo celtdv.toml junto al ejecutable y, si no existe, lo crea con los valores por defecto. Si existe, nunca lo reescribe: lee lo que entiende y, para cada valor que no conoce, que falta o que no es válido, usa el valor por defecto, arranca igual y lo avisa en la ventana y en el registro de errores, con el nombre de la clave. Si el archivo entero no se puede leer como configuración, usa la configuración por defecto completa y también lo avisa. Si no está guardado en UTF-8, lo lee igual, pero cada valor que tenía letras en otra codificación toma su valor por defecto, para no usar una carpeta con un nombre que el usuario no escribió, y el aviso nombra cada una de esas claves; los demás valores se respetan. Todo lo demás lo guarda en la carpeta de datos, que por defecto se llama celtdv-datos y está también junto al ejecutable: las herramientas, sus cachés, los archivos temporales, el historial y el registro de errores.

No escribe en APPDATA, en la carpeta personal ni en las carpetas XDG de Linux, y no modifica el PATH. yt-dlp se lanza por su ruta completa y recibe en sus argumentos dónde están ffmpeg, deno y su caché, y deno recibe en su entorno dónde guardar la suya. En Linux, el propio CeltDV indica al controlador gráfico Mesa que guarde su caché dentro de la carpeta de datos, salvo que ya tengas definida esa variable.


Herramientas siempre al día

yt-dlp, ffmpeg con ffprobe y deno se descargan de sus publicaciones oficiales en GitHub. Al arrancar, y cuando pulsas Buscar actualizaciones en el panel Componentes, CeltDV consulta la última publicación de cada uno. Al arrancar lo hace como mucho una vez por intervalo, que por defecto es de 24 horas para yt-dlp y de 30 días para ffmpeg y deno, y se puede cambiar en la configuración.

Para saber cuál es la última publicación, CeltDV pide la página de la última publicación del repositorio, la que termina en releases/latest, que GitHub redirige a la página de su etiqueta (https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases). No sigue la redirección: lee de ella la etiqueta y comprueba que es una publicación del mismo repositorio y que la etiqueta solo tiene letras, cifras, puntos, guiones, guiones bajos y el signo más. Así no usa la API de GitHub, que sin identificarse admite 60 consultas por hora desde cada dirección de internet, y ese límite deja de afectar a CeltDV.

Después descarga la lista oficial de huellas sha256 de esa misma publicación. La de yt-dlp está firmada, y CeltDV comprueba su firma antes de usarla, como se explica más abajo. De la lista toma el nombre del archivo, si el patrón de la configuración tiene un comodín, y su huella. Descarga el archivo y compara la huella. Si la firma no es válida, si la huella no coincide o si el archivo no aparece en la lista, lo borra y no instala nada.

Se instala si la etiqueta es posterior a la instalada o si, con la misma etiqueta, la huella oficial ha cambiado. Es lo que pasa con ffmpeg, cuyas compilaciones diarias se publican siempre con la etiqueta latest. Nunca se vuelve a una versión anterior.

Después coloca el binario nuevo al lado del instalado, con otro nombre, y lo ejecuta para pedirle su versión. Solo si responde bien sustituye al anterior; si no, se queda con el anterior. La sustitución es completa o no es: ffmpeg trae dos programas, ffmpeg y ffprobe, y si al sustituir el segundo algo falla, el primero vuelve a su versión anterior.

Si hay una consulta o una descarga en marcha, la herramienta no se sustituye: la actualización queda para la próxima comprobación y el panel lo dice. Al descomprimir, ningún programa puede pasar de megabytes_maximos_por_binario, 400 MB por defecto; si pasa, se borra lo escrito y no se instala. Sin red, o si algo de lo anterior falla, CeltDV sigue usando lo que ya tiene instalado. El panel Componentes muestra la versión de cada herramienta, cuándo se comprobó y cómo acabó la última comprobación.


La firma de yt-dlp

yt-dlp firma su lista de huellas: cada publicación trae, junto a SHA2-256SUMS, el archivo SHA2-256SUMS.sig, una firma OpenPGP hecha con la clave RSA que publica en su repositorio. Así lo explica su README en el apartado Release Files (https://github.com/yt-dlp/yt-dlp/blob/master/README.md#release-files), y la clave está en https://github.com/yt-dlp/yt-dlp/blob/master/public.key.

CeltDV lleva dentro una copia exacta de esa clave, con su huella AC0C BBE6 848D 6A87 3464 AF4E 57CF 6593 3B5A 7581, y exige que la lista de yt-dlp esté firmada con ella. No se puede desactivar desde la configuración. Si la firma falta o no es válida, no instala nada y sigue con el yt-dlp que tenga.

La firma garantiza que la lista es de yt-dlp, pero no de qué fecha es: una lista antigua sigue estando bien firmada. Para que nadie pueda hacer volver atrás a CeltDV sirviéndole una publicación anterior, yt-dlp solo se instala si su versión es estrictamente posterior a la instalada; nunca una anterior ni la misma con otro archivo. Además, antes de sustituir el yt-dlp instalado, CeltDV ejecuta el nuevo y exige que diga ser exactamente la versión de la publicación que se pidió.

La firma se lee con un lector propio, pequeño y estricto, que sigue el estándar OpenPGP, RFC 9580 (https://www.rfc-editor.org/rfc/rfc9580). Solo admite el caso de yt-dlp: un único paquete de firma de la versión 4, de un documento binario, con RSA y SHA2-256 o SHA2-512, y con la huella del emisor dentro de la parte firmada, que tiene que ser la de la clave de yt-dlp. Rechaza cualquier otra cosa: otras versiones, otros algoritmos, longitudes que no cuadran o que pasan de los límites, datos de más y subpaquetes críticos que no conoce. Lee los bytes sin poder salirse de ellos, de modo que una firma manipulada produce un rechazo y nunca un cierre del programa. La operación RSA la hace la biblioteca rsa en su versión 0.10 (https://crates.io/crates/rsa/0.10.0), escrita solo en Rust y la primera con la corrección de la vulnerabilidad RUSTSEC-2023-0071 (https://rustsec.org/advisories/RUSTSEC-2023-0071.html). En la fecha de cada versión, la auditoría de dependencias del proyecto, que consulta la base de avisos de RustSec (https://rustsec.org/packages/rsa.html), pasa sin ningún aviso para rsa ni para el resto de dependencias.

No se usa una biblioteca completa de OpenPGP porque las dos principales siguen atadas a la versión 0.9 de rsa, la que tiene la vulnerabilidad: rPGP, el crate pgp, en su versión 0.22.0 (https://crates.io/crates/pgp/0.22.0/dependencies), y sequoia-openpgp 2.5.1 con su motor escrito solo en Rust (https://crates.io/crates/sequoia-openpgp/2.5.1/dependencies); los demás motores de sequoia dependen de bibliotecas en C del sistema, lo que rompería el ejecutable portable.

ffmpeg y deno no publican firmas, así que para ellos no hay nada que comprobar más allá de la huella sha256 oficial. Las publicaciones de FFmpeg-Builds solo traen los archivos y la lista checksums.sha256 (https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases). Las de deno traen un archivo de huella por paquete (https://github.com/denoland/deno/releases/tag/v2.9.8) y una atestación de GitHub en formato Sigstore, que no es una firma de los archivos con una clave del proyecto y que comprobar exigiría otra infraestructura de verificación.


Consulta de formatos y resolución exacta

Al pulsar Consultar formatos, o Enter en la dirección, CeltDV pregunta a yt-dlp qué formatos tiene el vídeo y muestra sus resoluciones reales, ordenadas de mayor a menor, con la tasa de fotogramas cuando el sitio la da. Si eliges una, se descarga exactamente esa altura y, si elegiste también la tasa de fotogramas, como mucho esa. Mejor disponible deja que yt-dlp elija la mejor calidad. La consulta se puede cancelar con su botón y, si yt-dlp no responde en segundos_maximos_de_consulta, que por defecto son 300, CeltDV la detiene y lo dice.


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

En Linux, yt-dlp se lanza en su propio grupo de procesos y se termina el grupo entero; en Windows se termina el árbol de procesos completo con taskkill, y si taskkill falla se dice y queda en el registro. La ventana no espera a que el proceso termine: el estado pasa a Deteniendo en el acto. Los restos a medias solo se borran dentro de la carpeta de destino de esa descarga.

Si pulsas Detener justo cuando yt-dlp está arrancando, la petición no se pierde. La marca de detener y el proceso se registran bajo el mismo cerrojo, y si el proceso arranca después de que pidieras detener, CeltDV lo termina en cuanto lo registra.


Historial

Cada descarga, completada, cancelada o fallida, queda en el panel Historial con su fecha, su título, su formato, su resultado y su carpeta. El botón Abrir carpeta abre la carpeta de una entrada y Borrar historial lo vacía. En Linux lo intenta con xdg-open y, si no está, con gio open; si no hay ninguno, lo dice en español y muestra la ruta para copiarla.

El historial se guarda en el archivo historial.json de la carpeta de datos, escribiendo primero un archivo nuevo y renombrándolo después, para que un corte a mitad no lo estropee. Si aun así el archivo se daña, CeltDV lo aparta con la terminación .danado seguida de un número que cambia cada vez, para no pisar uno apartado antes, arranca con el historial vacío y avisa. Si el archivo existe pero no se puede leer, por ejemplo porque otro programa lo tiene abierto, CeltDV no lo toca en toda la sesión y avisa de ello. Los historiales de la versión 0.4.0 se siguen leyendo.


Aviso de versión nueva

Al arrancar, CeltDV consulta en segundo plano si hay una versión publicada más reciente de sí mismo y, si la hay, muestra un aviso con el enlace. Se puede desactivar en la sección del aviso de versión de celtdv.toml.

Mientras el repositorio de CeltDV no tenga ninguna publicación estable, GitHub responde que no encuentra la última. En ese caso CeltDV pide la lista de publicaciones y, si está vacía o solo tiene publicaciones previas o borradores, entiende que no hay nada más nuevo: no avisa ni anota nada en el registro de errores. Si la lista tampoco se encuentra, porque el repositorio no existe o no es público, o tiene alguna publicación estable, el fallo sí se anota.


Icono

La ventana y el ejecutable de Windows llevan el icono de CeltDV. El icono se dibuja por código, en el módulo icono, y se guarda en la carpeta recursos como celtdv.ico para el ejecutable de Windows.


Progreso, errores y protección contra un uso incorrecto

La salida de yt-dlp aparece línea a línea, y las líneas de error llevan delante la marca [!]. Los fallos se anotan también, con su fecha y su causa, en el archivo errores.log de la carpeta registro, dentro de la carpeta de datos.

El botón Descargar está desactivado mientras la dirección está vacía o hay trabajo en marcha.

La carpeta de destino tiene que ser una ruta completa de una carpeta que exista y en la que se pueda escribir. Si no lo es, se muestra el motivo y no se lanza nada. La carpeta se le pasa a yt-dlp aparte del nombre del archivo, de modo que un signo de porcentaje en su nombre nunca se interpreta como parte de una plantilla.

La dirección tiene que empezar por http:// o https:// y no puede tener espacios. Se le pasa a yt-dlp detrás de dos guiones, así que nunca se puede confundir con una opción.
