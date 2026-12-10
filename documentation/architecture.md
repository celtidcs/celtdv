Arquitectura de CeltDV

Este documento explica cómo está organizado el código de CeltDV, qué hace cada parte y por qué se tomó cada decisión técnica.


Visión general

CeltDV es un único ejecutable de Rust que se apoya en tres herramientas externas guardadas junto a él: yt-dlp, que descarga; ffmpeg con ffprobe, que mezcla y cambia el contenedor; y deno, el motor de JavaScript que yt-dlp necesita para YouTube.

El código es una biblioteca, src/lib.rs, con módulos de una sola responsabilidad, y un programa principal mínimo, src/main.rs, que solo decide si se abre la ventana o el modo de inspección. La interfaz vive en el hilo principal y solo presenta y recoge datos. Todo el trabajo, que es instalar, descargar o consultar, se hace en hilos aparte a través del servicio, y los resultados vuelven a la interfaz por canales. Debajo del servicio están los módulos de lógica pura, que deciden sin tocar disco, red ni procesos y por eso se pueden probar solos.


Módulos

El módulo config lee y valida celtdv.toml. Los valores por defecto se escriben una sola vez, en src/configuracion_por_defecto.toml, cada uno con su comentario. El archivo del usuario se fusiona, clave a clave, sobre esos valores: lo que no se conoce, lo que falta, lo que no supera su validación y, en un archivo que no está en UTF-8, cada valor que quedó con el carácter de sustitución toma el valor por defecto y produce un aviso, que el contexto anota en el registro y la ventana muestra. El archivo del usuario no se reescribe nunca. Si la dirección de una herramienta no es de github.com, el servidor de donde salen las tres por defecto, se usa igual, porque el origen es configurable a propósito, pero se avisa: la integridad de ffmpeg y deno depende solo de la lista de huellas de ese mismo servidor.

El módulo componentes tiene una tabla con lo que distingue a cada herramienta: su identificador, su clave en celtdv.toml, la opción que muestra su versión, si su lista de huellas va firmada y, en cada plataforma, el paquete y los programas que trae. Añadir una herramienta es añadir una fila a esa tabla; unas comprobaciones que hace el compilador vigilan que la tabla esté completa y en orden. El módulo plataforma lee esa tabla para decidir, sin tocar el disco, qué programas aporta cada herramienta en Windows y en Linux, en qué formato se publican y con qué nombre se instalan.

El módulo rutas calcula las carpetas portables a partir de la ruta del ejecutable, que recibe desde fuera para poder probarlo con cualquier ruta.

El módulo instalador busca la última publicación de cada herramienta, decide si toca comprobarla, la descarga, calcula su huella mientras la descarga, la busca en la lista oficial, extrae solo los programas que espera, los prueba y los sustituye todos o ninguno, y guarda el estado de cada herramienta. Cada uno de esos pasos es un submódulo propio. Las consultas y las descargas toman un cerrojo de lectura mientras usan los programas, y pueden ir a la vez; la sustitución intenta tomarlo para escribir sin esperar y, si alguna lo tiene, deja la actualización para otra vez y lo dice. Al descomprimir, cada programa tiene un tamaño máximo, megabytes_maximos_por_binario, y el tar.xz se descomprime en un hilo aparte directamente hacia el lector del tar, sin escribir un tar intermedio. Si un paso falla y además falla la limpieza que lo sigue, se informa del primer fallo sin perder el segundo.

El módulo peticion contiene lo que pide el usuario: la URL validada, el formato, la calidad y la petición de descarga completa. El módulo argumentos construye con eso los argumentos de yt-dlp para consultar y para descargar, sin lanzar nada.

El módulo carpeta_destino comprueba, nada más recibirla, la carpeta que escribe el usuario: que sea una ruta completa, que exista, que sea una carpeta y que se pueda escribir en ella.

El módulo estado_descarga guarda el estado de la descarga, que puede ser inactiva, descargando, deteniéndose, completada, ya descargada, cancelada o fallida, y sus cambios permitidos. La interfaz solo lo cambia con sus métodos. También decide qué hacer al pulsar Detener, con el proceso detrás de una interfaz que las pruebas pueden simular. El módulo descarga_en_curso guarda ese estado junto con el control del proceso que ejecuta la descarga, desde que empieza hasta que termina, así que Detener llega siempre a ese proceso sin que la ventana tenga que pasárselo.

El módulo lista_descargas recorre una lista de descargas sin saber nada de la ventana ni de los procesos: antes de cada vídeo mira si hay que detener, anota cómo acaba cada uno, corta la lista entera si un vídeo se cancela y resume los fallos al final. La ventana le entrega el control de la descarga, y es ese mismo control el que descarga cada vídeo y el que dice si se pidió detener.

El módulo formatos interpreta la respuesta de yt-dlp a la consulta y devuelve las resoluciones reales de un vídeo o los vídeos de una lista.

El módulo proceso lanza yt-dlp por su ruta completa, reenvía su salida línea a línea y permite detenerlo. Guarda la marca de detener y el número del proceso bajo el mismo cerrojo, para que una petición de detener mientras el proceso arranca no se pierda. El proceso se recoge al terminar bajo ese mismo cerrojo, así que nunca se manda la orden de detener a un número que el sistema ya podría haber dado a otro proceso. En Linux, yt-dlp va en su propio grupo de procesos y se detiene el grupo entero; en Windows se termina el árbol de procesos con taskkill, y si taskkill falla se dice. La consulta de formatos también se puede detener, y el módulo tiempo_maximo la detiene si pasa de segundos_maximos_de_consulta.

El módulo parciales reconoce en la salida de yt-dlp los archivos que va a crear y calcula qué restos hay que borrar si se cancela. Solo borra dentro de la carpeta de destino de esa descarga.

El módulo descargado dice qué dejó una descarga, sus archivos finales y si ya existían, y reconoce la línea con que yt-dlp avisa de que el archivo ya estaba descargado. Como yt-dlp solo mira el nombre, el módulo decide además con el historial si ese archivo salió de la misma dirección; si no, el servicio vuelve a lanzar yt-dlp con el identificador del vídeo en el nombre del archivo. El módulo causa_de_ytdlp reconoce en la última línea de error de yt-dlp las causas que se repiten en cualquier sitio, como que haga falta iniciar sesión, que el vídeo sea privado o pida demostrar la edad, que el sitio no esté admitido, que el vídeo no exista, que sea un directo que no se puede ver, que el sitio rechace la descarga o tarde demasiado, para que el usuario las lea en español; el texto original va debajo como detalle técnico. El módulo rutas quita el prefijo extendido de Windows de las rutas que se muestran y de las que se guardan en el historial.

El módulo version_ffmpeg saca la versión completa de ffmpeg, por ejemplo n8.1.4, de la primera línea que escribe ffmpeg -version. El módulo colores_de_estado elige el color de cada estado de la descarga en el tema claro y en el oscuro y calcula su contraste con el fondo según las pautas de accesibilidad WCAG 2.1, que piden al menos 4,5 a 1. El módulo calendario convierte segundos en fecha civil UTC. El módulo sincronizacion toma los cerrojos de forma que un hilo que falló no bloquee a los demás. El módulo identidad guarda en un solo sitio el nombre y el repositorio del programa.

El módulo historial guarda el historial en JSON, con un número de versión del formato y escritura atómica. La versión 2 guarda el formato pedido tal cual y la 1, que lo guardaba ya escrito en texto, se sigue leyendo. Un archivo dañado se aparta y no impide arrancar.

El módulo aviso_de_version conecta la biblioteca aviso-version-github, que consulta en un hilo aparte si hay una versión nueva de CeltDV. El módulo red descarga las herramientas con el mismo cliente HTTPS de esa biblioteca, para no tener dos clientes; la petición está separada de la copia, que pone el tope de tamaño y avisa del progreso, y las peticiones pequeñas, como las listas de huellas, tienen su propio tiempo máximo.

El módulo inspeccion conecta la biblioteca inspeccion-egui. Con las opciones --inspeccion y --carpeta, la aplicación se maneja sin ventana por la entrada y la salida estándar, con sus datos dentro de la carpeta indicada y sin diálogos del sistema. La carpeta de destino que propone para las descargas también está dentro de ella, en la subcarpeta celtdv-inspeccion/descargas, en lugar de la carpeta Descargas del usuario.

El módulo icono dibuja el icono siempre igual, de modo que el mismo código produce el icono de la ventana y el de recursos/celtdv.ico.

El módulo servicio reúne la configuración, la plataforma, las carpetas, el cerrojo, el registro de errores y el historial en un contexto con las operaciones que usa la interfaz. Lo que toca el exterior le llega desde fuera: el reloj, quien ejecuta yt-dlp y quien abre carpetas, de modo que las pruebas los sustituyen por dobles. La interfaz no conoce el contexto, sino un rasgo, ServicioDeLaInterfaz, con esas operaciones; las pruebas de la interfaz usan un servicio simulado que no toca el disco.

Los módulos registro, textos y errores se ocupan del registro de errores en la carpeta portable, de todos los textos visibles, en español y con tildes, y de los errores tipados, con su contexto y su causa. Cada línea del registro empieza por la fecha y la hora UTC en formato ISO 8601, y cuando el archivo pasa de megabytes_maximos_del_registro se guarda como errores.log.1 y se empieza otro. Los errores llegan tipados hasta la interfaz, que es la única que los convierte en texto.

El módulo ui es la interfaz. No toca el disco ni la red: lanza las operaciones del servicio en hilos y recibe sus resultados por canales. También van en hilos detener una descarga o una consulta, abrir una carpeta, borrar el historial y leer las versiones instaladas, para que la ventana no se quede parada nunca. Sus submódulos separan la lógica de lo que se dibuja: formulario guarda y valida lo que escribe el usuario y la consulta en curso, componentes lleva el panel de las herramientas, registro_visible las líneas de progreso, puerto conecta la lista de descargas con la ventana, colores elige los colores de cada estado y vistas dibuja.


Decisiones técnicas

Portabilidad. La carpeta base es la del ejecutable. No se consultan APPDATA, la carpeta personal ni las carpetas XDG para guardar nada, y el PATH no se toca: yt-dlp recibe con sus opciones dónde está ffmpeg, dónde guardar su caché y dónde está deno, y no lee ninguna configuración del usuario.

Actualización con huella oficial. Cada herramienta se instala desde su última publicación oficial y se comprueba con la lista de huellas que publica ese mismo proyecto en esa misma publicación. El programa nuevo se ejecuta antes de sustituir al anterior, para que una publicación rota no deje la aplicación sin herramientas. La biblioteca aviso-version-github solo entiende versiones con tres números, y las etiquetas de ffmpeg no lo son, así que las herramientas usan su propio módulo de publicaciones.

Selección de formato. La resolución exacta se pide a yt-dlp con un filtro por altura y, si se eligió, por tasa de fotogramas máxima; la máxima de una lista, con una ordenación por resolución que no pasa de esa altura. Siempre se añaden las opciones de contenedor descritas en documentation/features.md, de modo que nunca se recodifica y nunca se pide un contenedor que no admita los códecs.

Una sola versión. La versión se declara solo en el Cargo.toml de la raíz, en la sección del espacio de trabajo. El programa y xtask la heredan, y el paquete toma la del programa. Una prueba de xtask falla si alguno de los dos vuelve a declarar la suya.

Extracción segura. Las rutas que vienen dentro de un zip o de un tar no deciden nunca dónde se escribe: solo se compara la última parte de cada ruta con los nombres esperados, y el contenido se copia a un nombre fijo.

Un solo cliente HTTPS. El aviso de versión y las descargas usan ureq con rustls, que no depende de OpenSSL en Linux. Para descomprimir el tar.xz de ffmpeg se usa lzma-rs, que también está escrito solo en Rust.


Estructura de carpetas

En el código fuente, la raíz contiene Cargo.toml, Cargo.lock, build.rs, que incrusta el icono en el ejecutable de Windows, LICENSE y README.md, la presentación del programa. La carpeta .cargo define el atajo cargo xtask. La carpeta src es el programa, con los módulos descritos arriba, y cada módulo guarda sus pruebas en un archivo aparte. La carpeta recursos contiene celtdv.ico y celtdv.rc, el icono del ejecutable, yt-dlp-public.key, la clave pública con que yt-dlp firma sus listas de huellas, y la carpeta licencias, con los textos de las licencias de las herramientas que viajan en el paquete. El archivo .gitattributes de la raíz impide que git cambie los finales de línea de esos textos, cuyas huellas están fijadas. La carpeta bibliotecas contiene aviso-version-github e inspeccion-egui, cada una con su código, sus pruebas, su licencia y un README que explica cómo se usa. La carpeta tests contiene las pruebas de integración con red y los datos de ejemplo. La carpeta xtask contiene las tareas de regenerar el icono, empaquetar y probar el paquete, cada una dividida en pasos con nombre que aparecen en el error si algo falla, y en empaquetado.toml, el origen, la dirección oficial y la huella de cada licencia. Y la carpeta documentation, esta documentación.

Junto al ejecutable, mientras se usa, están el archivo celtdv.toml y la carpeta celtdv-datos. Dentro de ella, la carpeta bin guarda yt-dlp, ffmpeg, ffprobe y deno con el estado de cada uno; la carpeta licencias, las licencias de las herramientas que trae el paquete; las carpetas cache-yt-dlp y cache-deno, las cachés de esos programas; la carpeta cache-graficos, la caché del controlador gráfico Mesa en Linux; la carpeta tmp, los temporales de las descargas; el archivo historial.json, el historial; y la carpeta registro, el registro de errores errores.log y, cuando se ha llenado alguna vez, el anterior, errores.log.1. Un historial dañado se aparta junto a él con el sufijo .danado y la hora.


Pruebas

Las pruebas unitarias se ejecutan con cargo test -p celtdv -p xtask y no usan la red ni dependen del reloj. Viven en un archivo aparte del código que vigilan. Entre otras cosas, prueban la instalación con una fuente de descargas simulada, con huellas incorrectas, programas que no arrancan, descargas en curso y falta de red; la sustitución con un disco simulado que falla a mitad; el análisis de las respuestas de ejemplo de yt-dlp guardadas en tests/datos; las transiciones del estado de la descarga y el recorrido de las listas; el historial, los parciales y el icono; la detención de un proceso justo mientras arranca; y que nada de lo que se publica contiene datos privados.

Las pruebas con red solo se compilan con la característica pruebas-de-red, que expone las dos funciones con opciones extra de yt-dlp que usan y que el programa no lleva. Se ejecutan con cargo test --test integracion_red --features pruebas-de-red -- --ignored --nocapture --test-threads 1. Instalan las herramientas en una carpeta temporal, descargan el audio de un vídeo corto de dominio público en una carpeta con un nombre que parece una plantilla de yt-dlp, consultan sus resoluciones, descargan la de 480 líneas y comprueban su altura con ffprobe, y descargan Mejor disponible completa y comprueban con ffprobe que el archivo es válido y que no queda nada más en la carpeta. Otra prueba descarga con un ffmpeg hijo que lee a la velocidad de reproducción, la detiene con ese ffmpeg vivo y comprueba que no queda ningún proceso ni ningún archivo de la descarga. El vídeo de prueba se puede cambiar con la variable de entorno CELTDV_URL_PRUEBA.

Para el linter, clippy se ejecuta con --all-features, así que también revisa las pruebas con red.

Las bibliotecas de la carpeta bibliotecas son dependencias por ruta y Cargo las trata como parte del espacio de trabajo. Para probarlas con su propio Cargo.lock, se copian fuera del árbol del proyecto y se ejecuta allí cargo test --locked.

El modo de inspección se explica en el README de la biblioteca inspeccion-egui. Cada respuesta de la sesión se lee antes de enviar la siguiente petición, y la sesión termina con la petición de salir.
