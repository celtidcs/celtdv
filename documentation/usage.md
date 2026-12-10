Manual de uso de CeltDV

Este manual explica cómo usar CeltDV paso a paso, desde que descomprimes el paquete hasta que tienes tus vídeos en la carpeta que elijas.


Antes de empezar

No hace falta instalar nada. Descomprime el paquete de tu sistema en una carpeta en la que puedas escribir, por ejemplo una carpeta de tu usuario o un pendrive. El paquete de Windows es un archivo zip y el de Linux un archivo tar.gz. Al descomprimirlo aparece una carpeta llamada celtdv seguida de la versión, por ejemplo celtdv-0.4.1; dentro está el programa.

El paquete ya trae yt-dlp, ffmpeg y deno verificados. Si en lugar del paquete usas solo el ejecutable, por ejemplo porque lo has compilado tú, la primera vez necesitarás conexión para que CeltDV descargue esas herramientas. Lo que ocupan está en documentation/infrastructure/requirements.md.

Para abrir el programa, haz doble clic en celtdv.exe en Windows o ejecuta celtdv en Linux.

En Linux, si quieres que CeltDV aparezca en el menú de aplicaciones y que el escritorio muestre su icono en la barra o en el dock, también en Wayland, puedes instalar los dos archivos que trae el paquete para ello. Es opcional y solo afecta a tu usuario. Copia CeltDV.desktop a la carpeta .local/share/applications de tu carpeta personal, abre la copia con un editor de texto y cambia la línea Exec=celtdv por Exec= seguido de la ruta completa del ejecutable, por ejemplo Exec=/opt/celtdv/celtdv. Si la ruta tiene espacios, escríbela entre comillas dobles, por ejemplo Exec="/opt/Mis programas/celtdv-0.4.1/celtdv", porque así lo exige la especificación de las entradas de escritorio (https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html). Copia CeltDV.png a la carpeta .local/share/icons/hicolor/256x256/apps de tu carpeta personal, creándola si no existe. El escritorio relaciona la ventana con esos archivos por su identificador, CeltDV. Para deshacerlo, borra las dos copias.


La primera vez que lo abres

Si faltan las herramientas verás la pantalla Preparando la aplicación mientras se descargan y se comprueban, con el progreso de cada una. Después aparece la ventana principal. En los arranques siguientes CeltDV mira en segundo plano si hay versiones nuevas, sin hacerte esperar.

Si algo falla, por ejemplo porque no hay conexión y tampoco hay herramientas o porque una huella no coincide, verás una pantalla de error que explica la causa.

Mientras se instalan o se comprueban las herramientas, el panel Componentes dice qué se está haciendo con cada una, y al terminar el área de progreso acaba con el resultado de cada herramienta.


Descargar un vídeo

Puedes pegar la dirección de un vídeo de YouTube o de cualquier otro sitio de la lista de yt-dlp (https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md). Solo se descargan vídeos públicos, que se puedan ver sin iniciar sesión: los privados, los que piden cuenta o contraseña, los de pago y los protegidos con DRM no se pueden descargar.

Pega la dirección en el campo Dirección (URL) del vídeo o de la lista de reproducción y pulsa Consultar formatos, o la tecla Enter. Al cabo de unos segundos aparecen el título del vídeo y las resoluciones que de verdad ofrece. Mientras tanto puedes pulsar Cancelar consulta para dejarla; si yt-dlp no responde en cinco minutos, CeltDV la detiene solo y lo dice. Algunos sitios, sobre todo los de música, no dicen qué resoluciones tienen; entonces CeltDV lo avisa y descarga la mejor calidad disponible.

Elige la carpeta de destino. CeltDV te propone tu carpeta de descargas; puedes escribir otra o pulsar Explorar para buscarla. La carpeta tiene que existir y tienes que poder escribir en ella. Si no es así, al pulsar Descargar verás el motivo y no se descargará nada.

Elige el formato. Con la opción de vídeo eliges también una resolución de la lista, o Mejor disponible para la mayor calidad. Con Solo audio se guarda únicamente el sonido, en mp3. No es obligatorio consultar los formatos: si pulsas Descargar sin hacerlo, el vídeo se descarga con Mejor disponible.

Pulsa Descargar. En el área de progreso verás lo que va haciendo yt-dlp, línea a línea, y el estado pasará a En curso y, al terminar, a Completada, a Cancelada, a Ya estaba descargado o a un mensaje de error. Ese resultado se queda junto al botón, y lo que escribió yt-dlp en el área de progreso, hasta que empiezas otra consulta u otra descarga; una descarga en curso no se borra al consultar otra dirección.

El vídeo se guarda con el título y la resolución como nombre, por ejemplo «Título del vídeo [1080p].mkv», y con la tasa de fotogramas cuando el sitio la da, por ejemplo «[720p60]». Así puedes tener el mismo vídeo en dos resoluciones en la misma carpeta. Si el sitio solo da sonido, el nombre lleva «[audio]». El vídeo sale siempre en mkv, con los códecs y la calidad originales, sin recodificar. El audio sale en mp3, con el título como nombre.

Si el archivo ya estaba en la carpeta, porque ya habías descargado ese vídeo con la misma resolución, CeltDV no lo vuelve a descargar: el estado dice Ya estaba descargado y el historial lo anota así, con la ruta del archivo que ya tenías. Para saber que es el mismo vídeo, CeltDV mira en el historial que ese archivo salió de la misma dirección. Si en la carpeta hay un archivo con el mismo nombre que salió de otra dirección, por ejemplo dos vídeos distintos con el mismo título en dos sitios, o uno que el historial no conoce, CeltDV no lo toca: descarga el nuevo con el identificador que le da el sitio en el nombre, por ejemplo «Big Buck Bunny [BigBuckBunny_124].mp3», y lo dice en el área de progreso.


Detener una descarga

Mientras una descarga está en marcha puedes pulsar Detener. El estado pasa a Deteniendo, CeltDV termina yt-dlp y todo lo que haya lanzado, borra los archivos a medias y el estado queda en Cancelada. En la carpeta de destino no queda nada de esa descarga. Si estabas descargando una lista, se detiene también el resto de la lista.


Descargar una lista de reproducción

Pega la dirección de la lista y pulsa Consultar formatos. CeltDV muestra los vídeos de la lista, cada uno con una casilla. Marca los que quieras, o usa los botones Marcar todos y Desmarcar todos.

Elige la resolución máxima. Como cada vídeo de una lista puede tener resoluciones distintas, aquí no se elige una exacta sino un máximo: cada vídeo se descarga con la mayor resolución que tenga sin pasar de ese máximo. También puedes elegir Mejor disponible.

Pulsa Descargar. Los vídeos se descargan en orden, uno detrás de otro. El estado indica por cuál va, por ejemplo En curso… 2 / 5, y el área de progreso muestra el título de cada vídeo al empezarlo. Si alguno falla, los demás siguen, y al final se resume cuántos no se pudieron descargar. Si todos estaban ya en la carpeta, el estado dice Ya estaba descargado.


El panel de componentes

El panel Componentes muestra la versión instalada de yt-dlp, de ffmpeg y de deno (la de ffmpeg es la que dice el propio programa con ffmpeg -version, por ejemplo n8.1.4), cuándo se comprobó cada una por última vez y cómo acabó esa comprobación, con esas mismas versiones: si se acaba de instalar ffmpeg, dice por ejemplo «ffmpeg: instalada la versión n8.1.4.», y si llega una compilación nueva de la misma versión, «ffmpeg: instalada una compilación nueva de n8.1.4.». Para decidir si hay que actualizar, CeltDV compara la etiqueta de la publicación, no esa versión. El botón Buscar actualizaciones las comprueba en ese momento, sin esperar a que toque. Mientras hay una descarga en marcha el botón está desactivado, porque las herramientas no se sustituyen a mitad de una descarga.

El resultado de cada herramienta puede ser uno de estos. Está al día quiere decir que ya tienes la última versión. Actualizado de una versión a otra quiere decir que se ha instalado la nueva y ya se usa. Instalada la versión quiere decir que faltaba y se ha instalado. Hay versión nueva y se instalará al terminar la descarga en curso quiere decir que no tienes que hacer nada: CeltDV la instala él solo cuando acaba la descarga. No hace falta comprobarlo todavía quiere decir que la última comprobación automática es reciente; el botón sí comprueba siempre. No se pudo comprobar, con la causa entre paréntesis, quiere decir que no había conexión o el servidor no respondió, y CeltDV sigue con la versión que tenías. Mientras no hayas comprobado nada en la sesión, el panel dice Aún no se ha comprobado en esta sesión.

Las fechas del panel y del historial se muestran en hora universal (UTC), que en España peninsular es una hora menos que la hora local en invierno y dos en verano.


El historial

El panel Historial guarda cada descarga, tanto las completadas como las que ya estaban descargadas, las canceladas y las fallidas, con la fecha, el título, el formato, el resultado y la carpeta. El botón Abrir carpeta de cada entrada abre esa carpeta en el explorador de archivos, y el botón Borrar historial lo vacía. Las líneas que no caben en el ancho de la ventana se recortan con puntos suspensivos; al pasar el ratón por encima se ve la línea entera.


La configuración

La configuración está en el archivo celtdv.toml, junto al ejecutable. Se puede abrir con cualquier editor de texto, y cada valor lleva al lado un comentario que lo explica. CeltDV no reescribe nunca este archivo. Si al abrirse encuentra una clave que no conoce, una que falta o un valor que no es válido, usa para ella el valor por defecto, arranca igual y lo dice en el área de progreso y en el registro de errores, nombrando la clave.

Los cambios se aplican la próxima vez que abras CeltDV: el archivo solo se lee al arrancar.

La sección general tiene ocho valores. Ninguno de los números puede ser cero.

segundos_espera_conexion es el tiempo máximo, en segundos, que CeltDV espera a que un servidor responda al conectarse. Vale 30 por defecto. Si tu conexión es lenta, súbelo, por ejemplo a 60.

segundos_espera_total_paquete es el tiempo máximo, en segundos, para descargar entero un paquete de una herramienta. Vale 1800, media hora, por defecto; el paquete más grande, el de ffmpeg para Windows, pesa unos 190 MB.

segundos_espera_total_lista es el tiempo máximo, en segundos, para las peticiones pequeñas: la página de la última publicación de una herramienta, su lista de huellas y la firma de esa lista. Vale 60 por defecto.

megabytes_maximos_por_paquete es el tamaño máximo, en megabytes, que se acepta para un paquete descargado. Vale 400 por defecto y protege el disco frente a una respuesta anómala de un servidor.

megabytes_maximos_por_binario es el tamaño máximo, en megabytes, de cada programa al descomprimir un paquete. Vale 400 por defecto; el mayor, ffmpeg para Linux, ocupa unos 176 MB. Protege el disco frente a un paquete que se descomprima sin fin.

megabytes_maximos_del_registro es el tamaño, en megabytes, a partir del cual el registro de errores se guarda como errores.log.1, sustituyendo al anterior, y se empieza uno nuevo. Vale 5 por defecto.

segundos_maximos_de_consulta es el tiempo máximo, en segundos, de Consultar formatos. Vale 300, cinco minutos, por defecto; un canal de YouTube con más de cinco mil vídeos tardó unos 41 segundos. Si consultas listas enormes con una conexión lenta, súbelo.

carpeta_destino_inicial es la carpeta de destino que CeltDV propone al abrirse. Tiene que ser una ruta completa, que empiece por la letra de la unidad en Windows o por una barra en Linux, como la que aparece en el campo de la carpeta al elegirla con Explorar. Si se deja vacía, como viene, CeltDV propone tu carpeta de descargas.

La sección carpetas contiene los nombres de la carpeta de datos, que por defecto es celtdv-datos, y de sus subcarpetas: bin, para las herramientas; cache-yt-dlp y cache-deno, para sus cachés; tmp, para los temporales; registro, para el registro de errores; y cache-graficos, para la caché del controlador gráfico en Linux. Cada valor tiene que ser el nombre de una sola carpeta: sin barras (ni / ni \), y no puede ser un punto solo ni dos puntos seguidos (. o ..).

Las secciones de cada componente, una para yt-dlp, otra para ffmpeg y otra para deno, solo hace falta cambiarlas si un proyecto cambia de sitio sus publicaciones; lo normal es no tocarlas. Si pagina_ultima o base_descargas apuntan a un servidor que no es github.com, CeltDV las usa, pero avisa al abrirse, porque la integridad de ffmpeg y deno depende solo de la lista de huellas de ese mismo servidor. pagina_ultima es la página de la última publicación del proyecto, de la que sale su etiqueta. prefijo_etiqueta es el principio que tiene que tener esa etiqueta: vacío en yt-dlp, v en deno y latest en ffmpeg, que publica siempre con esa etiqueta, así que allí el prefijo es la etiqueta entera. base_descargas es la dirección de la que se descargan los archivos de cada publicación. archivo_huellas es el nombre de la lista oficial de huellas, donde {archivo} se sustituye por el nombre del archivo, y formato_huellas dice cómo es esa lista: sha256sum, una línea con huella y nombre por archivo, o huella_unica, una sola huella. archivo_windows y archivo_linux son el nombre del archivo de cada sistema; pueden llevar un asterisco, que vale por cualquier texto, y entonces en la lista tiene que haber exactamente un archivo que encaje. horas_entre_comprobaciones es cada cuántas horas, como mínimo, se comprueba sola la herramienta, y no puede ser cero: por defecto, yt-dlp cada 24 horas y ffmpeg y deno cada 720, que son 30 días.

La sección del aviso de versión permite desactivar el aviso de que hay una versión nueva de CeltDV, poniendo el valor comprobar_version_nueva a false. Su subsección de ajustes tiene repositorio, el repositorio de GitHub donde se publica CeltDV, y admite además estos valores avanzados, que el archivo no escribe: url_api, la dirección de la API de GitHub, por defecto https://api.github.com; url_web, la de la web, por defecto https://github.com; segundos_de_espera, el tiempo máximo de la consulta, 10 segundos; y limite_de_respuesta_en_bytes, el tamaño máximo de la respuesta, 1048576 bytes.

Si borras el archivo, CeltDV lo vuelve a crear con los valores por defecto la próxima vez que se abra.


Dónde guarda cada cosa

Junto al ejecutable están celtdv.toml, la configuración, y la carpeta celtdv-datos. Dentro de ella, bin guarda las herramientas; registro, el archivo errores.log con los fallos, cada uno en una línea con su fecha y hora UTC, y errores.log.1, el anterior, cuando el registro se ha llenado alguna vez; historial.json es el historial; tmp guarda los temporales; y licencias, los textos de licencia de las herramientas. Los vídeos van a la carpeta de destino que elijas.


Actualizar CeltDV

Cuando haya una versión nueva, CeltDV muestra un aviso con el enlace Ver la versión nueva. Descarga el paquete nuevo y descomprímelo en una carpeta nueva. Si quieres conservar tu historial, copia el archivo historial.json de la carpeta celtdv-datos antigua a la nueva: la versión nueva lee los historiales de las anteriores. Si habías cambiado algo en celtdv.toml, vuelve a hacer ese cambio en el archivo nuevo en lugar de copiar el antiguo, porque algunas claves cambian de una versión a otra. Cuando todo funcione, borra la carpeta antigua.

Quitar CeltDV

Borra la carpeta donde lo descomprimiste, con el ejecutable, el archivo celtdv.toml y la carpeta celtdv-datos. No queda nada más en el sistema.


Problemas frecuentes

Si aparece un aviso de que la huella sha256 de un archivo no coincide, lo más probable es que la descarga se estropeara por el camino o que el archivo cambiara en el servidor. CeltDV no instala nada que no coincida y conserva la versión que tenías. Pulsa Buscar actualizaciones más tarde.

Si aparece un aviso de que la firma de la lista de huellas de yt-dlp no es válida, CeltDV no instala ese yt-dlp y conserva el que tenías. Puede ser una descarga estropeada o una lista manipulada. Pulsa Buscar actualizaciones más tarde y, si el aviso se repite, cuéntalo en el repositorio del proyecto.

Si al abrirse CeltDV avisa de que ignora una clave de celtdv.toml o de que falta otra, el archivo tiene un error de escritura o es de una versión anterior; por ejemplo, el de la versión 0.3.0 tiene api_releases en lugar de pagina_ultima. CeltDV funciona igual con los valores por defecto. Para dejar de ver el aviso, corrige la clave o borra el archivo y CeltDV lo creará de nuevo con los valores actuales.

Si avisa de que celtdv.toml no está guardado en UTF-8, el archivo se editó con un programa que guarda en otra codificación, como Latin-1, y tiene alguna letra con tilde o una eñe. CeltDV lo lee igual y no toca el archivo. Si esas letras están en un comentario, no cambia nada más. Si están en un valor, por ejemplo en el nombre de la carpeta de destino, ese valor no se usa, porque ya no sería el que escribiste: la clave toma su valor por defecto y otro aviso la nombra. Los demás valores se usan como estén. Para que el aviso desaparezca, ábrelo con un editor y guárdalo en UTF-8.

Si dice que el servidor respondió con un código, por ejemplo 503, al pedir una dirección, normalmente es un fallo pasajero de GitHub. Vuelve a intentarlo más tarde con Buscar actualizaciones.

Si dice que un paquete supera el tamaño máximo configurado, sube megabytes_maximos_por_paquete en la sección general de celtdv.toml. Si dice que un programa pasa del máximo al descomprimirlo, sube megabytes_maximos_por_binario; si no hay motivo para que una herramienta haya crecido tanto, espera a la próxima publicación.

Si dice que yt-dlp no respondió y se detuvo la consulta, vuelve a pulsar Consultar formatos. Si la lista es muy larga o la conexión muy lenta, sube segundos_maximos_de_consulta.

Si al abrirse avisa de que una dirección de celtdv.toml descarga de un servidor que no es el origen oficial, alguien ha cambiado esa dirección a mano. Si no lo hiciste tú, borra celtdv.toml para que CeltDV lo cree de nuevo con las direcciones oficiales.

Si dice que la lista de huellas no tiene exactamente un archivo con un nombre, el proyecto de esa herramienta ha cambiado cómo nombra sus archivos. Pulsa Buscar actualizaciones más tarde; si se repite, cuéntalo en el repositorio del proyecto.

Si dice que una herramienta dice ser una versión y se pidió otra, y que no se instala, lo descargado no es lo que anunciaba la publicación. CeltDV conserva la versión que tenías. Pulsa Buscar actualizaciones más tarde.

Si dice que no hay ningún vídeo marcado para descargar, marca al menos un vídeo de la lista antes de pulsar Descargar. Si dice que ya hay una descarga en curso, espera a que termine o pulsa Detener.

Si dice que un programa terminó por una señal, el sistema lo cerró, normalmente por falta de memoria o porque otro programa lo detuvo. Vuelve a intentarlo.

Si aparece un error de red, no hay conexión o se agotó el tiempo de espera. Revisa la conexión, y si tu red es lenta, sube los tiempos de espera de la sección general de la configuración.

Si dice que la carpeta de destino no vale, la carpeta está vacía, no es una ruta completa, no existe o no tienes permiso para escribir en ella. Pulsa Explorar y elige una carpeta en la que puedas escribir.

Si dice que no se pudo crear una carpeta, seguramente la carpeta donde está el ejecutable es de solo lectura. Mueve CeltDV a una carpeta en la que puedas escribir.

Los errores de yt-dlp se explican en español en la primera línea del mensaje; debajo, tras «Detalle técnico:», va el texto original de yt-dlp, que también queda en el registro de errores. Si un vídeo da error porque exige iniciar sesión o una contraseña, porque es privado o porque tiene restricción de edad, CeltDV no lo puede descargar: no usa cuentas ni cookies. Hoy le pasa, por ejemplo, a las páginas de vimeo.com, que exigen sesión para que yt-dlp descargue sus vídeos; las direcciones del reproductor de Vimeo, las de player.vimeo.com, sí se descargan cuando el vídeo se puede incrustar. Si dice que la dirección no es de ningún sitio que yt-dlp sepa descargar, el sitio no está en la lista de sitios admitidos. Si dice que el vídeo no existe o que el sitio ha rechazado la descarga, comprueba la dirección o vuelve a intentarlo más tarde. Si dice que es un directo que no ha empezado o que ya terminó, vuelve cuando se pueda ver. Si dice que el sitio tardó demasiado en responder, vuelve a intentarlo más tarde.

Si dice que yt-dlp terminó con el código 1 por un motivo que CeltDV no reconoce, el detalle técnico de debajo es la última línea de error de yt-dlp, en inglés. Lo habitual es que no haya conexión, que la dirección no sea válida o que el sitio haya cambiado. Revisa la conexión y la dirección. Los detalles están en el área de progreso y en el registro de errores, el archivo errores.log de la carpeta registro dentro de celtdv-datos. Pulsa también Buscar actualizaciones, por si ya hay un yt-dlp nuevo que lo resuelva.

Si al pulsar Abrir carpeta en Linux dice que no hay ningún programa para abrir carpetas, tu sistema no tiene xdg-open ni gio. El mismo aviso dice la ruta de la carpeta, que puedes copiar y abrir a mano. Para que el botón funcione, instala el paquete xdg-utils de tu distribución.

Si CeltDV no abre su ventana y muestra un aviso de que no puede abrirla, el equipo no ofrece OpenGL 2.0 o posterior. Actualiza el controlador de la tarjeta gráfica o, si es una máquina virtual, activa en ella la aceleración 3D. El aviso queda también en el registro de errores.

Si avisa de que el historial estaba dañado, el archivo historial.json se escribió mal o se editó a mano. CeltDV lo ha apartado con un nombre que empieza por historial.json.danado, para que no se pierda, y el historial empieza vacío. Si avisa de que el historial no se pudo leer, el archivo sigue en su sitio y CeltDV no lo modifica hasta el próximo arranque: comprueba que ningún otro programa lo tenga abierto.
