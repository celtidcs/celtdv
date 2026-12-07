Manual de uso de CeltDV

Este manual explica cómo usar CeltDV paso a paso, desde que descomprimes el paquete hasta que tienes tus vídeos en la carpeta que elijas.


Antes de empezar

No hace falta instalar nada. Descomprime el paquete de tu sistema en una carpeta en la que puedas escribir, por ejemplo una carpeta de tu usuario o un pendrive. El paquete de Windows es un archivo zip y el de Linux un archivo tar.gz.

El paquete ya trae yt-dlp, ffmpeg y deno verificados. Si en lugar del paquete usas solo el ejecutable, por ejemplo porque lo has compilado tú, la primera vez necesitarás conexión para que CeltDV descargue esas herramientas, que ocupan unos 300 MB en Windows y unos 450 MB en Linux.

Para abrir el programa, haz doble clic en celtdv.exe en Windows o ejecuta celtdv en Linux.


La primera vez que lo abres

Si faltan las herramientas verás la pantalla Preparando la aplicación mientras se descargan y se comprueban, con el progreso de cada una. Después aparece la ventana principal. En los arranques siguientes CeltDV mira en segundo plano si hay versiones nuevas, sin hacerte esperar.

Si algo falla, por ejemplo porque no hay conexión y tampoco hay herramientas, porque una huella no coincide o porque la configuración está mal escrita, verás una pantalla de error que explica la causa.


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

El panel Componentes muestra la versión instalada de yt-dlp, de ffmpeg y de deno, cuándo se comprobó cada una por última vez y cómo acabó esa comprobación. El botón Buscar actualizaciones las comprueba en ese momento, sin esperar a que toque. Mientras hay una descarga en marcha el botón está desactivado, porque las herramientas no se sustituyen a mitad de una descarga.


El historial

El panel Historial guarda cada descarga, tanto las completadas como las canceladas y las fallidas, con la fecha, el título, el formato, el resultado y la carpeta. El botón Abrir carpeta de cada entrada abre esa carpeta en el explorador de archivos, y el botón Borrar historial lo vacía.


La configuración

La configuración está en el archivo celtdv.toml, junto al ejecutable. Se puede abrir con cualquier editor de texto, y cada valor lleva al lado un comentario que lo explica.

La sección general contiene los tiempos de espera de la red, el tamaño máximo que se acepta para cada paquete descargado y la carpeta de destino inicial. Si la carpeta de destino se deja vacía, CeltDV propone tu carpeta de descargas.

La sección carpetas contiene los nombres de la carpeta de datos, que por defecto es celtdv-datos, y de sus subcarpetas. Cada valor tiene que ser un único nombre, sin barras y sin dos puntos seguidos.

Las secciones de cada componente, una para yt-dlp, otra para ffmpeg y otra para deno, dicen de dónde se consulta la última publicación, cómo se llama el archivo de cada sistema, dónde está la lista oficial de huellas y cada cuántas horas se comprueba. Por defecto, yt-dlp se comprueba cada 24 horas y ffmpeg y deno cada 30 días.

La sección del aviso de versión permite desactivar el aviso de que hay una versión nueva de CeltDV, poniendo el valor comprobar_version_nueva a false.

Si borras el archivo, CeltDV lo vuelve a crear con los valores por defecto la próxima vez que se abra. Si tiene un error, la pantalla de error dice qué valor falla.


Quitar CeltDV

Borra la carpeta donde lo descomprimiste, con el ejecutable, el archivo celtdv.toml y la carpeta celtdv-datos. No queda nada más en el sistema.


Problemas frecuentes

Si aparece un aviso de que la huella sha256 de un archivo no coincide, lo más probable es que la descarga se estropeara por el camino o que el archivo cambiara en el servidor. CeltDV no instala nada que no coincida y conserva la versión que tenías. Pulsa Buscar actualizaciones más tarde.

Si aparece un error de red, no hay conexión o se agotó el tiempo de espera. Revisa la conexión, y si tu red es lenta, sube los tiempos de espera de la sección general de la configuración.

Si dice que la carpeta de destino no vale, la carpeta está vacía, no es una ruta completa, no existe o no tienes permiso para escribir en ella. Pulsa Explorar y elige una carpeta en la que puedas escribir.

Si dice que no se pudo crear una carpeta, seguramente la carpeta donde está el ejecutable es de solo lectura. Mueve CeltDV a una carpeta en la que puedas escribir.

Si dice que yt-dlp terminó con el código 1, la dirección no es válida, el vídeo es privado o el sitio ha cambiado. Revisa la dirección. Los detalles están en el área de progreso y en el registro de errores, el archivo errores.log de la carpeta registro dentro de celtdv-datos. Pulsa también Buscar actualizaciones, por si ya hay un yt-dlp nuevo que lo resuelva.

Si avisa de que el historial estaba dañado, el archivo historial.json se escribió mal o se editó a mano. CeltDV lo ha apartado con el nombre historial.json.danado, para que no se pierda, y el historial empieza vacío.
