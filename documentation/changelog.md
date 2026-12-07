Historial de cambios de CeltDV


Versión 0.3.0, del 6 de diciembre de 2026

Esta versión convierte el antiguo DownVideo en CeltDV: una aplicación portable para Windows y Linux de 64 bits, con licencia libre, que mantiene sus herramientas al día y descarga exactamente la resolución que eliges.

Lo nuevo. CeltDV funciona ahora también en Linux, además de en Windows, y es portable: la configuración, las herramientas, las cachés, los temporales, el historial y el registro de errores viven en una carpeta junto al ejecutable, y ya no se usa APPDATA, la carpeta personal ni las carpetas XDG. yt-dlp, ffmpeg y deno se actualizan solos desde sus publicaciones oficiales, comprobando la huella sha256 oficial de cada archivo, probando el programa nuevo antes de sustituir el anterior, cada uno con su intervalo, esperando si hay una descarga en marcha y siguiendo con lo instalado si no hay red. El panel Componentes muestra las versiones, cuándo se comprobaron y el botón Buscar actualizaciones. deno se usa como motor de JavaScript para yt-dlp, que hoy lo necesita para descargar de YouTube.

El botón Consultar formatos muestra las resoluciones reales del vídeo y descarga exactamente la elegida, sin recodificar y siempre en mkv, que admite cualquier códec, de modo que el archivo siempre es válido. Las listas de reproducción se muestran con una casilla por vídeo, los botones Marcar todos y Desmarcar todos y una resolución máxima común, y se descargan en orden indicando por qué vídeo van. El botón Detener termina yt-dlp y sus procesos hijos, borra los archivos a medias y deja la descarga como cancelada. La carpeta de destino se comprueba antes de empezar: tiene que ser una ruta completa, existir y admitir escritura, y se le pasa a yt-dlp aparte del nombre del archivo. La sustitución de los programas de una herramienta es completa o no es: o se sustituyen ffmpeg y ffprobe, o vuelven los dos anteriores.

Hay un historial de descargas, guardado en JSON con escritura atómica y visible en la ventana, con los botones Abrir carpeta y Borrar historial; si el archivo se daña, se aparta y no impide arrancar. CeltDV avisa cuando hay una versión nueva de sí mismo, con la biblioteca aviso-version-github, y el aviso se puede desactivar. El modo de inspección, con la biblioteca inspeccion-egui, permite manejar la ventana sin abrirla para las pruebas automáticas. El programa tiene icono propio, dibujado por código, en la ventana y en el ejecutable de Windows.

La tarea cargo xtask empaquetar crea el paquete portable, zip en Windows y tar.gz en Linux, con el ejecutable, la configuración, la documentación, las herramientas verificadas y sus licencias, y cargo xtask probar-paquete lo descomprime, comprueba que funciona y que cada documento que nombra la documentación está dentro del paquete. El programa tiene licencia GPL-3.0 o posterior, y una prueba impide publicar datos privados en el código o en la documentación. Hay pruebas unitarias de todos los módulos nuevos y pruebas de integración con red, que no se ejecutan por defecto, que instalan las herramientas, descargan una resolución elegida y la mejor disponible y las comprueban con ffprobe, y detienen una descarga con un ffmpeg en marcha.

Lo que cambia. El programa pasa a llamarse CeltDV, y el crate y el ejecutable, celtdv. egui y eframe suben de la versión 0.29 a la 0.37, con la accesibilidad activada, y hace falta Rust 1.95 o posterior. yt-dlp se ejecuta por su ruta completa, sin tocar el PATH y sin leer configuraciones del usuario, y la dirección del vídeo va siempre detrás de dos guiones. El código se ha dividido en módulos de una sola responsabilidad, con errores tipados y sin cierres inesperados en el código del programa, y todos los textos visibles están en un solo módulo y con tildes. Las conexiones HTTPS usan ureq con rustls, el mismo cliente que la biblioteca de avisos, en lugar de reqwest, sin depender de OpenSSL en Linux. zip sube de la rama 2 a la 9, que corrige varios avisos de seguridad. La documentación está escrita en prosa, sin marcas de formato.

Lo corregido. El porcentaje de progreso de la preparación ya no se queda atascado entre descargas. Se quitó una instrucción que podía cerrar la aplicación y se corrigieron las tildes de los textos. La carpeta de compilación target ya no se versiona. Mejor disponible ya no deja un mp4 roto cuando el vídeo original viene en un webm con códecs que mp4 no admite: ahora todo vídeo sale en mkv. Detener ya no se pierde si se pulsa justo mientras arranca yt-dlp, y llega siempre al proceso de la descarga en curso, también entre dos vídeos de una lista, con pruebas que lo vigilan. La versión se declara una sola vez, en el manifiesto de la raíz, y el paquete toma la del programa. Los textos del estado de una lista y de cada línea del historial se componen, como los demás, en el módulo de textos. La prueba de datos privados admite el nombre del autor solo en el título de su apartado del README, y vigila también que lo que se publica de las bibliotecas no hable del método de trabajo; la documentación de las bibliotecas para quien las integra no se publica con el programa.

Dependencias. Se añaden sha2, tar, lzma-rs, serde, serde_json, toml, nix, solo en Linux y para detener el grupo de procesos, embed-resource, para incrustar el icono en Windows, las dos bibliotecas propias de la carpeta bibliotecas, aviso-version-github 0.3.1 e inspeccion-egui 0.1.1, y tempfile, solo para las pruebas. Se quita reqwest. serde_json queda fijado en la versión 1.0.157, que corrige el aviso de seguridad RUSTSEC-2026-0649: la 1.0.154 no validaba el JSON al leer un RawValue desde un mapa.


Versión 0.2.0, del 29 de mayo de 2026

Lo nuevo. Las dependencias se instalaban solas al arrancar: si faltaban yt-dlp o ffmpeg, se descargaban en la carpeta CeltDV de APPDATA. Había una pantalla de preparación con el porcentaje de descarga y una pantalla de error si algo fallaba.

Lo que cambia. El botón Descargar solo se activaba al terminar la preparación.

Dependencias. Se añadieron reqwest 0.12, con su modo bloqueante, y zip 2.


Versión 0.1.0, del 29 de mayo de 2026

Primera versión, con Rust y egui y eframe 0.29: dirección del vídeo, carpeta de destino con el diálogo del sistema, formato de vídeo mp4 o de audio mp3, calidad máxima, registro del progreso en tiempo real e indicador de estado.
