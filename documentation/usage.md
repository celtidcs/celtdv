Manual de uso de CeltDV

Este manual explica cómo usar CeltDV paso a paso, desde que descomprimes el paquete hasta que tienes tus vídeos en la carpeta que elijas.


Antes de empezar

No hace falta instalar nada. Descomprime el paquete de tu sistema en una carpeta en la que puedas escribir, por ejemplo una carpeta de tu usuario o un pendrive. El paquete de Windows es un archivo zip y el de Linux un archivo tar.gz.

El paquete ya trae yt-dlp, ffmpeg y deno verificados. Si en lugar del paquete usas solo el ejecutable, por ejemplo porque lo has compilado tú, la primera vez necesitarás conexión para que CeltDV descargue esas herramientas, que ocupan unos 300 MB en Windows y unos 450 MB en Linux.

Para abrir el programa, haz doble clic en celtdv.exe en Windows o ejecuta celtdv en Linux.

En Linux, si quieres que CeltDV aparezca en el menú de aplicaciones y que el escritorio muestre su icono en la barra o en el dock, también en Wayland, puedes instalar los dos archivos que trae el paquete para ello. Es opcional y solo afecta a tu usuario. Copia CeltDV.desktop a la carpeta .local/share/applications de tu carpeta personal, abre la copia con un editor de texto y cambia la línea Exec=celtdv por Exec= seguido de la ruta completa del ejecutable, por ejemplo Exec=/opt/celtdv/celtdv. Copia CeltDV.png a la carpeta .local/share/icons/hicolor/256x256/apps de tu carpeta personal, creándola si no existe. El escritorio relaciona la ventana con esos archivos por su identificador, CeltDV. Para deshacerlo, borra las dos copias.


La primera vez que lo abres

Si faltan las herramientas verás la pantalla Preparando la aplicación mientras se descargan y se comprueban, con el progreso de cada una. Después aparece la ventana principal. En los arranques siguientes CeltDV mira en segundo plano si hay versiones nuevas, sin hacerte esperar.

Si algo falla, por ejemplo porque no hay conexión y tampoco hay herramientas o porque una huella no coincide, verás una pantalla de error que explica la causa.

Mientras se instalan o se comprueban las herramientas, el panel Componentes dice qué se está haciendo con cada una, y al terminar el área de progreso acaba con el resultado de cada herramienta.


Descargar un vídeo

Pega la dirección del vídeo en el campo URL del vídeo o de la lista de reproducción y pulsa Consultar formatos, o la tecla Enter. Al cabo de unos segundos aparecen el título del vídeo y las resoluciones que de verdad ofrece.

Elige la carpeta de destino. CeltDV te propone tu carpeta de descargas; puedes escribir otra o pulsar Explorar para buscarla. La carpeta tiene que existir y tienes que poder escribir en ella. Si no es así, al pulsar Descargar verás el motivo y no se descargará nada.

Elige el formato. Con la opción de vídeo eliges también una resolución de la lista, o Mejor disponible para la mayor calidad. Con Solo audio se guarda únicamente el sonido, en mp3.

Pulsa Descargar. En el área de progreso verás lo que va haciendo yt-dlp, línea a línea, y el estado pasará a En curso y, al terminar, a Completado, a Cancelada o a un mensaje de error.

El archivo se guarda con el título del vídeo como nombre. El vídeo sale siempre en mkv, con los códecs y la calidad originales, sin recodificar. El audio sale en mp3.


Detener una descarga

Mientras una descarga está en marcha puedes pulsar Detener. El estado pasa a Deteniendo, CeltDV termina yt-dlp y todo lo que haya lanzado, borra los archivos a medias y el estado queda en Cancelada. En la carpeta de destino no queda nada de esa descarga. Si estabas descargando una lista, se detiene también el resto de la lista.


Descargar una lista de reproducción

Pega la dirección de la lista y pulsa Consultar formatos. CeltDV muestra los vídeos de la lista, cada uno con una casilla. Marca los que quieras, o usa los botones Marcar todos y Desmarcar todos.

Elige la resolución máxima. Como cada vídeo de una lista puede tener resoluciones distintas, aquí no se elige una exacta sino un máximo: cada vídeo se descarga con la mayor resolución que tenga sin pasar de ese máximo. También puedes elegir Mejor disponible.

Pulsa Descargar. Los vídeos se descargan en orden, uno detrás de otro, y el estado indica por cuál va, por ejemplo vídeo 2 de 5. Si alguno falla, los demás siguen, y al final se resume cuántos no se pudieron descargar.


El panel de componentes

El panel Componentes muestra la versión instalada de yt-dlp, de ffmpeg y de deno (la de ffmpeg sale del nombre de su archivo oficial, por ejemplo n8.1), cuándo se comprobó cada una por última vez y cómo acabó esa comprobación. El botón Buscar actualizaciones las comprueba en ese momento, sin esperar a que toque. Mientras hay una descarga en marcha el botón está desactivado, porque las herramientas no se sustituyen a mitad de una descarga.


El historial

El panel Historial guarda cada descarga, tanto las completadas como las canceladas y las fallidas, con la fecha, el título, el formato, el resultado y la carpeta. El botón Abrir carpeta de cada entrada abre esa carpeta en el explorador de archivos, y el botón Borrar historial lo vacía. Las líneas que no caben en el ancho de la ventana se recortan con puntos suspensivos; al pasar el ratón por encima se ve la línea entera.


La configuración

La configuración está en el archivo celtdv.toml, junto al ejecutable. Se puede abrir con cualquier editor de texto, y cada valor lleva al lado un comentario que lo explica. CeltDV no reescribe nunca este archivo. Si al abrirse encuentra una clave que no conoce, una que falta o un valor que no es válido, usa para ella el valor por defecto, arranca igual y lo dice en el área de progreso y en el registro de errores, nombrando la clave.

La sección general contiene los tiempos de espera de la red, el tamaño máximo que se acepta para cada paquete descargado y la carpeta de destino inicial. Si la carpeta de destino se deja vacía, CeltDV propone tu carpeta de descargas.

La sección carpetas contiene los nombres de la carpeta de datos, que por defecto es celtdv-datos, y de sus subcarpetas. Cada valor tiene que ser un único nombre, sin barras y sin dos puntos seguidos.

Las secciones de cada componente, una para yt-dlp, otra para ffmpeg y otra para deno, dicen dónde está la página de su última publicación, de dónde se descarga, cómo se llama el archivo de cada sistema, dónde está la lista oficial de huellas y cada cuántas horas se comprueba. Por defecto, yt-dlp se comprueba cada 24 horas y ffmpeg y deno cada 30 días.

La sección del aviso de versión permite desactivar el aviso de que hay una versión nueva de CeltDV, poniendo el valor comprobar_version_nueva a false.

Si borras el archivo, CeltDV lo vuelve a crear con los valores por defecto la próxima vez que se abra. Si tiene un error, CeltDV usa el valor por defecto en su lugar y avisa de qué clave falla.


Quitar CeltDV

Borra la carpeta donde lo descomprimiste, con el ejecutable, el archivo celtdv.toml y la carpeta celtdv-datos. No queda nada más en el sistema.


Problemas frecuentes

Si aparece un aviso de que la huella sha256 de un archivo no coincide, lo más probable es que la descarga se estropeara por el camino o que el archivo cambiara en el servidor. CeltDV no instala nada que no coincida y conserva la versión que tenías. Pulsa Buscar actualizaciones más tarde.

Si aparece un aviso de que la firma de la lista de huellas de yt-dlp no es válida, CeltDV no instala ese yt-dlp y conserva el que tenías. Puede ser una descarga estropeada o una lista manipulada. Pulsa Buscar actualizaciones más tarde y, si el aviso se repite, cuéntalo en el repositorio del proyecto.

Si al abrirse CeltDV avisa de que ignora una clave de celtdv.toml o de que falta otra, el archivo tiene un error de escritura o es de una versión anterior; por ejemplo, el de la versión 0.3.0 tiene api_releases en lugar de pagina_ultima. CeltDV funciona igual con los valores por defecto. Para dejar de ver el aviso, corrige la clave o borra el archivo y CeltDV lo creará de nuevo con los valores actuales.

Si avisa de que celtdv.toml no está guardado en UTF-8, el archivo se editó con un programa que guarda en otra codificación, como Latin-1, y tiene alguna letra con tilde o una eñe. CeltDV lo lee igual y no toca el archivo. Si esas letras están en un comentario, no cambia nada más. Si están en un valor, por ejemplo en el nombre de la carpeta de destino, ese valor no se usa, porque ya no sería el que escribiste: la clave toma su valor por defecto y otro aviso la nombra. Los demás valores se usan como estén. Para que el aviso desaparezca, ábrelo con un editor y guárdalo en UTF-8.

Si aparece un error de red, no hay conexión o se agotó el tiempo de espera. Revisa la conexión, y si tu red es lenta, sube los tiempos de espera de la sección general de la configuración.

Si dice que la carpeta de destino no vale, la carpeta está vacía, no es una ruta completa, no existe o no tienes permiso para escribir en ella. Pulsa Explorar y elige una carpeta en la que puedas escribir.

Si dice que no se pudo crear una carpeta, seguramente la carpeta donde está el ejecutable es de solo lectura. Mueve CeltDV a una carpeta en la que puedas escribir.

Si dice que yt-dlp terminó con el código 1, el mensaje sigue con la causa que dio yt-dlp, su última línea de error. Lo habitual es que no haya conexión, que la dirección no sea válida, que el vídeo sea privado o que el sitio haya cambiado. Revisa la conexión y la dirección. Los detalles están en el área de progreso y en el registro de errores, el archivo errores.log de la carpeta registro dentro de celtdv-datos. Pulsa también Buscar actualizaciones, por si ya hay un yt-dlp nuevo que lo resuelva.

Si al pulsar Abrir carpeta en Linux dice que no hay ningún programa para abrir carpetas, tu sistema no tiene xdg-open ni gio. El mismo aviso dice la ruta de la carpeta, que puedes copiar y abrir a mano. Para que el botón funcione, instala el paquete xdg-utils de tu distribución.

Si CeltDV no abre su ventana y muestra un aviso de que no puede abrirla, el equipo no ofrece OpenGL 2.0 o posterior. Actualiza el controlador de la tarjeta gráfica o, si es una máquina virtual, activa en ella la aceleración 3D. El aviso queda también en el registro de errores.

Si avisa de que el historial estaba dañado, el archivo historial.json se escribió mal o se editó a mano. CeltDV lo ha apartado con el nombre historial.json.danado, para que no se pierda, y el historial empieza vacío.
