CeltDV

CeltDV es una aplicación de escritorio portable, escrita en Rust para Windows y Linux de 64 bits, que descarga vídeos, listas de reproducción o solo el audio a la carpeta que elijas. Por debajo trabaja con tres herramientas conocidas, yt-dlp, ffmpeg y deno, pero no tienes que instalar ninguna: CeltDV las trae en su paquete, comprueba que son las oficiales y las mantiene al día él solo.

Es portable de verdad. La configuración, las herramientas, sus cachés, el historial y el registro de errores viven en una carpeta al lado del ejecutable. No escribe en las carpetas de configuración del sistema ni en las de tu usuario, no modifica el PATH y puedes llevarlo en un pendrive o borrarlo sin dejar rastro.


Para qué sirve

El primer uso es descargar un vídeo en la resolución que tú elijas. Pegas la dirección del vídeo, pulsas Consultar formatos y CeltDV te enseña las resoluciones que de verdad ofrece ese vídeo, con su tasa de fotogramas cuando hay varias. Eliges una y se descarga exactamente esa. Si no quieres pensar, la opción Mejor disponible toma la mayor calidad.

El segundo es guardar solo el audio. Con la opción Solo audio, CeltDV extrae el sonido del vídeo y lo guarda en mp3 con la mejor calidad.

El tercero es descargar listas de reproducción enteras o en parte. Si la dirección es una lista, CeltDV muestra sus vídeos con una casilla cada uno, para que marques los que quieras, y los descarga en orden, uno detrás de otro, con una resolución máxima común para todos.

El cuarto es tener las herramientas siempre al día sin hacer nada. Cada cierto tiempo CeltDV mira si hay versiones nuevas de yt-dlp, ffmpeg y deno, las descarga de sus publicaciones oficiales, comprueba su huella sha256 con la lista que publica cada proyecto, y en el caso de yt-dlp también la firma de esa lista, y, antes de sustituir la versión que tenías, prueba que la nueva funciona.

Además, puedes detener una descarga en cualquier momento sin que queden archivos a medias, y todo lo que descargas queda anotado en un historial desde el que puedes abrir la carpeta de cada descarga.


Para qué no sirve

Contar solo lo que hace bien sería venderlo por encima de lo que da, así que aquí va la otra mitad.

No descarga lo que yt-dlp no sabe descargar. CeltDV no habla directamente con ningún sitio de vídeo: todo lo hace yt-dlp, y si un sitio cambia y yt-dlp todavía no se ha adaptado, la descarga fallará hasta que salga una versión nueva de yt-dlp, que CeltDV instalará en cuanto la encuentre.

No convierte el vídeo a otro formato. CeltDV guarda el vídeo con los mismos códecs con los que lo ofrece el sitio, sin recodificarlo, para no perder calidad ni tiempo, y siempre en un archivo mkv, un formato abierto y muy extendido que admite cualquier códec. Casi todos los reproductores lo abren, pero si tienes un aparato antiguo que solo lee mp4, tendrás que convertirlo tú con otro programa.

De ffmpeg y deno solo puede comprobar la huella sha256 oficial, porque no firman sus publicaciones; la firma de yt-dlp sí se comprueba. El detalle está en documentation/features.md, y los demás límites conocidos, en documentation/defectos-conocidos.md.


Puesta en marcha

Descarga el paquete de tu sistema desde la página de versiones publicadas del repositorio. En Windows es un archivo zip y en Linux un archivo tar.gz, y los dos llevan en el nombre la versión y el sistema. Descomprímelo en una carpeta en la que puedas escribir, por ejemplo una carpeta de tu usuario o un pendrive, y abre celtdv.exe en Windows o celtdv en Linux.

El paquete ya trae yt-dlp, ffmpeg y deno verificados, así que no necesitas conexión hasta que quieras descargar algo. El manual de uso, documentation/usage.md, explica la aplicación paso a paso.


Compilación y verificación

Para compilar CeltDV necesitas Rust 1.95 o posterior. La guía documentation/infrastructure/clone-guide.md explica cómo preparar un equipo, compilar, pasar las pruebas y crear el paquete portable, y los guiones documentation/infrastructure/setup.sh y documentation/infrastructure/setup.ps1 lo hacen por ti en Linux y en Windows.

Ninguna versión se da por buena sin superar, en Windows y en Linux, cuatro comprobaciones: el formato del código sin ninguna diferencia, el linter clippy con los avisos tratados como errores, todas las pruebas en verde y la auditoría de dependencias sin vulnerabilidades conocidas. Hay además unas pruebas con red, que no se ejecutan por defecto, que instalan las herramientas en una carpeta temporal y descargan y detienen descargas de verdad.


Estructura del código fuente

El programa es un único ejecutable de Rust. Su código está dividido en módulos pequeños, cada uno con una sola responsabilidad, y la lógica que decide está separada de la que lee y escribe en disco, lanza procesos o dibuja la ventana, para poder probarla sin nada de eso. La interfaz está hecha con egui y eframe.

La carpeta xtask contiene las tareas del proyecto escritas también en Rust: regenerar el icono, crear el paquete portable y probarlo. La carpeta bibliotecas contiene dos bibliotecas comunes del mismo autor, copiadas de su versión publicada con su código, sus pruebas y su licencia: aviso-version-github, que consulta en GitHub si hay una versión nueva de CeltDV, e inspeccion-egui, que permite manejar la ventana sin abrirla para las pruebas automáticas.

La versión se declara en un solo sitio, el Cargo.toml de la raíz, y sigue Semantic Versioning.


Guía de documentación

La carpeta documentation contiene lo que hace falta saber para usar la aplicación y para seguir trabajando en ella, y su README.md explica qué contiene cada documento. El manual de uso es documentation/usage.md, la referencia de funcionalidades es documentation/features.md, la arquitectura es documentation/architecture.md, el historial de cambios es documentation/changelog.md y los defectos conocidos están en documentation/defectos-conocidos.md.


Sobre Celtilander

Soy un usuario novel en el mundo de la programación y la IA. He «ayudado a crear» esta app y espero que a alguien le pueda servir para algo... sin más.

Lo que no funciona no lo escondo: está escrito en los defectos conocidos (https://github.com/celtidcs/celtdv/blob/main/documentation/defectos-conocidos.md). Si encuentras algo que no esté ahí, cuéntamelo.

Para realizar esta app he montado un sistema colaborativo y de consenso entre ChatGPT Codex, Claude Code y Gemini Antigravity. Yo puse la idea y dirigía el proyecto, mientras que ellos diseñaban, repartían y verificaban el trabajo. Ningún código fue revisado por el agente que lo había escrito, y una vez terminado todo debía ser aprobado por unanimidad. Hasta que no se conseguía el consenso, no se daba una tarea por concluida. Cuando por algún motivo no se llegaba a un consenso, era yo quien tomaba la decisión final, así que los fallos que pueda haber serán más míos que de ellos.

Saludos a todo el mundo.


Licencia

CeltDV es software libre, publicado con la licencia GPL-3.0 o posterior. El texto íntegro está en el archivo LICENSE, que también va en el paquete portable. El aviso de versión nueva usa la biblioteca aviso-version-github, del mismo autor y con la misma licencia, incluida en la carpeta bibliotecas, y el modo de inspección de la ventana usa la biblioteca inspeccion-egui, del mismo autor, con la misma licencia y en la misma carpeta. Según sus manifiestos, las dependencias de red tienen licencias permisivas: ureq y ureq-proto son MIT o Apache-2.0; rustls, Apache-2.0, ISC o MIT; rustls-webpki, ISC; rustls-pki-types, MIT o Apache-2.0; webpki-roots, CDLA-Permissive-2.0; ring, Apache-2.0 e ISC; y winreg, que solo se usa en Windows, MIT. La firma de yt-dlp se comprueba con rsa, MIT o Apache-2.0. Las herramientas que trae el paquete tienen sus propias licencias, que el paquete incluye en su carpeta de licencias: yt-dlp es de dominio público con The Unlicense, deno es MIT y la compilación de ffmpeg es la variante gpl de FFmpeg-Builds.

En corto: puedes usar el programa para lo que quieras, estudiar cómo funciona por dentro, modificarlo y repartirlo. La única condición es que si repartes una versión modificada, publiques también su código, con esta misma licencia.
