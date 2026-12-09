Arquitectura de CeltDV

Este documento explica cómo está organizado el código de CeltDV, qué hace cada parte y por qué se tomó cada decisión técnica.


Visión general

CeltDV es un único ejecutable de Rust que se apoya en tres herramientas externas guardadas junto a él: yt-dlp, que descarga; ffmpeg con ffprobe, que mezcla y cambia el contenedor; y deno, el motor de JavaScript que yt-dlp necesita para YouTube.

El código es una biblioteca, src/lib.rs, con módulos de una sola responsabilidad, y un programa principal mínimo, src/main.rs, que solo decide si se abre la ventana o el modo de inspección. La interfaz vive en el hilo principal y solo presenta y recoge datos. Todo el trabajo, que es instalar, descargar o consultar, se hace en hilos aparte a través del servicio, y los resultados vuelven a la interfaz por canales. Debajo del servicio están los módulos de lógica pura, que deciden sin tocar disco, red ni procesos y por eso se pueden probar solos.


Módulos

El módulo config lee y valida celtdv.toml. Los valores por defecto se escriben una sola vez, en src/configuracion_por_defecto.toml, cada uno con su comentario. El archivo del usuario se fusiona, clave a clave, sobre esos valores: lo que no se conoce, lo que falta, lo que no supera su validación y, en un archivo que no está en UTF-8, cada valor que quedó con el carácter de sustitución toma el valor por defecto y produce un aviso, que el contexto anota en el registro y la ventana muestra. El archivo del usuario no se reescribe nunca.

El módulo plataforma decide, sin tocar el disco, qué programas aporta cada herramienta en Windows y en Linux, en qué formato se publican y con qué nombre se instalan.

El módulo rutas calcula las carpetas portables a partir de la ruta del ejecutable, que recibe desde fuera para poder probarlo con cualquier ruta.

El módulo instalador busca la última publicación de cada herramienta, decide si toca comprobarla, la descarga, calcula su huella mientras la descarga, la busca en la lista oficial, extrae solo los programas que espera, los prueba y los sustituye todos o ninguno, y guarda el estado de cada herramienta. Cada uno de esos pasos es un submódulo propio. Un cerrojo compartido con las descargas hace que la sustitución espere si hay una descarga en marcha.

El módulo argumentos construye los argumentos de yt-dlp para consultar y para descargar, sin lanzar nada.

El módulo carpeta_destino comprueba, nada más recibirla, la carpeta que escribe el usuario: que sea una ruta completa, que exista, que sea una carpeta y que se pueda escribir en ella.

El módulo estado_descarga guarda el estado de la descarga, que puede ser inactiva, descargando, deteniéndose, completada, cancelada o fallida, y sus cambios permitidos. La interfaz solo lo cambia con sus métodos. También decide qué hacer al pulsar Detener, con el proceso detrás de una interfaz que las pruebas pueden simular. El módulo descarga_en_curso guarda ese estado junto con el control del proceso que ejecuta la descarga, desde que empieza hasta que termina, así que Detener llega siempre a ese proceso sin que la ventana tenga que pasárselo.

El módulo lista_descargas recorre una lista de descargas sin saber nada de la ventana ni de los procesos: antes de cada vídeo mira si hay que detener, anota cómo acaba cada uno, corta la lista entera si un vídeo se cancela y resume los fallos al final. La ventana le entrega el control de la descarga, y es ese mismo control el que descarga cada vídeo y el que dice si se pidió detener.

El módulo formatos interpreta la respuesta de yt-dlp a la consulta y devuelve las resoluciones reales de un vídeo o los vídeos de una lista.

El módulo proceso lanza yt-dlp por su ruta completa, reenvía su salida línea a línea y permite detenerlo. Guarda la marca de detener y el número del proceso bajo el mismo cerrojo, para que una petición de detener mientras el proceso arranca no se pierda. En Linux, yt-dlp va en su propio grupo de procesos y se detiene el grupo entero; en Windows se termina el árbol de procesos con taskkill.

El módulo parciales reconoce en la salida de yt-dlp los archivos que va a crear y calcula qué restos hay que borrar si se cancela.

El módulo historial guarda el historial en JSON, con un número de versión del formato y escritura atómica. Un archivo dañado se aparta y no impide arrancar.

El módulo aviso_de_version conecta la biblioteca aviso-version-github, que consulta en un hilo aparte si hay una versión nueva de CeltDV. Su submódulo descarga_https usa el mismo cliente HTTPS de esa biblioteca para descargar las herramientas, para no tener dos clientes.

El módulo inspeccion conecta la biblioteca inspeccion-egui. Con las opciones --inspeccion y --carpeta, la aplicación se maneja sin ventana por la entrada y la salida estándar, con sus datos dentro de la carpeta indicada y sin diálogos del sistema.

El módulo icono dibuja el icono siempre igual, de modo que el mismo código produce el icono de la ventana y el de recursos/celtdv.ico.

El módulo servicio reúne la configuración, la plataforma, las carpetas, el cerrojo y el historial en un contexto con las operaciones que usa la interfaz.

Los módulos registro, textos y errores se ocupan del registro de errores en la carpeta portable, de todos los textos visibles, en español y con tildes, y de los errores tipados, con su gravedad y su causa.

El módulo ui es la interfaz. No toca el disco ni la red: lanza las operaciones del servicio en hilos y recibe sus resultados por canales.


Decisiones técnicas

Portabilidad. La carpeta base es la del ejecutable. No se consultan APPDATA, la carpeta personal ni las carpetas XDG para guardar nada, y el PATH no se toca: yt-dlp recibe con sus opciones dónde está ffmpeg, dónde guardar su caché y dónde está deno, y no lee ninguna configuración del usuario.

Actualización con huella oficial. Cada herramienta se instala desde su última publicación oficial y se comprueba con la lista de huellas que publica ese mismo proyecto en esa misma publicación. El programa nuevo se ejecuta antes de sustituir al anterior, para que una publicación rota no deje la aplicación sin herramientas. La biblioteca aviso-version-github solo entiende versiones con tres números, y las etiquetas de ffmpeg no lo son, así que las herramientas usan su propio módulo de publicaciones.

Selección de formato. La resolución exacta se pide a yt-dlp con un filtro por altura y, si se eligió, por tasa de fotogramas máxima; la máxima de una lista, con una ordenación por resolución que no pasa de esa altura. Siempre se añaden las opciones de contenedor descritas en documentation/features.md, de modo que nunca se recodifica y nunca se pide un contenedor que no admita los códecs.

Una sola versión. La versión se declara solo en el Cargo.toml de la raíz, en la sección del espacio de trabajo. El programa y xtask la heredan, y el paquete toma la del programa. Una prueba de xtask falla si alguno de los dos vuelve a declarar la suya.

Extracción segura. Las rutas que vienen dentro de un zip o de un tar no deciden nunca dónde se escribe: solo se compara la última parte de cada ruta con los nombres esperados, y el contenido se copia a un nombre fijo.

Un solo cliente HTTPS. El aviso de versión y las descargas usan ureq con rustls, que no depende de OpenSSL en Linux. Para descomprimir el tar.xz de ffmpeg se usa lzma-rs, que también está escrito solo en Rust.


Estructura de carpetas

En el código fuente, la raíz contiene Cargo.toml, Cargo.lock, build.rs, que incrusta el icono en el ejecutable de Windows, LICENSE y este README. La carpeta .cargo define el atajo cargo xtask. La carpeta src es el programa, con los módulos descritos arriba, y cada módulo guarda sus pruebas en un archivo aparte. La carpeta recursos contiene celtdv.ico y celtdv.rc, el icono del ejecutable, yt-dlp-public.key, la clave pública con que yt-dlp firma sus listas de huellas, y la carpeta licencias, con los textos de las licencias de las herramientas que viajan en el paquete. El archivo .gitattributes de la raíz impide que git cambie los finales de línea de esos textos, cuyas huellas están fijadas. La carpeta bibliotecas contiene aviso-version-github e inspeccion-egui, con su código, sus pruebas y su licencia; su documentación para quien las integra no forma parte del repositorio. La carpeta tests contiene las pruebas de integración con red y los datos de ejemplo. La carpeta xtask contiene las tareas de regenerar el icono, empaquetar y probar el paquete, y en empaquetado.toml, el origen, la dirección oficial y la huella de cada licencia. Y la carpeta documentation, esta documentación.

Junto al ejecutable, mientras se usa, están el archivo celtdv.toml y la carpeta celtdv-datos. Dentro de ella, la carpeta bin guarda yt-dlp, ffmpeg, ffprobe y deno con el estado de cada uno; la carpeta licencias, las licencias de las herramientas que trae el paquete; las carpetas cache-yt-dlp y cache-deno, las cachés de esos programas; la carpeta cache-graficos, la caché del controlador gráfico Mesa en Linux; la carpeta tmp, los temporales de las descargas; el archivo historial.json, el historial; y la carpeta registro, el registro de errores errores.log.


Pruebas

Las pruebas unitarias se ejecutan con cargo test -p celtdv -p xtask y no usan la red ni dependen del reloj. Viven en un archivo aparte del código que vigilan. Entre otras cosas, prueban la instalación con una fuente de descargas simulada, con huellas incorrectas, programas que no arrancan, descargas en curso y falta de red; la sustitución con un disco simulado que falla a mitad; el análisis de las respuestas de ejemplo de yt-dlp guardadas en tests/datos; las transiciones del estado de la descarga y el recorrido de las listas; el historial, los parciales y el icono; la detención de un proceso justo mientras arranca; y que nada de lo que se publica contiene datos privados.

Las pruebas con red se ejecutan con cargo test --test integracion_red -- --ignored --nocapture --test-threads 1. Instalan las herramientas en una carpeta temporal, descargan el audio de un vídeo corto de dominio público en una carpeta con un nombre que parece una plantilla de yt-dlp, consultan sus resoluciones, descargan la de 480 líneas y comprueban su altura con ffprobe, y descargan Mejor disponible completa y comprueban con ffprobe que el archivo es válido y que no queda nada más en la carpeta. Otra prueba descarga con un ffmpeg hijo que lee a la velocidad de reproducción, la detiene con ese ffmpeg vivo y comprueba que no queda ningún proceso ni ningún archivo de la descarga. El vídeo de prueba se puede cambiar con la variable de entorno CELTDV_URL_PRUEBA.

Las bibliotecas de la carpeta bibliotecas son dependencias por ruta y Cargo las trata como parte del espacio de trabajo. Para probarlas con su propio Cargo.lock, se copian fuera del árbol del proyecto y se ejecuta allí cargo test --locked.

El modo de inspección se explica en el README de la biblioteca inspeccion-egui. Cada respuesta de la sesión se lee antes de enviar la siguiente petición, y la sesión termina con la petición de salir.
