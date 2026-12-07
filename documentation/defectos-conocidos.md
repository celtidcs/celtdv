Defectos conocidos de CeltDV

Aquí se recogen los fallos y los límites que se conocen de CeltDV y lo que todavía no se ha podido comprobar. Si encuentras algo que no esté aquí, cuéntalo en el repositorio del proyecto.


Fallos conocidos

En la versión 0.3.0 no se conoce ningún fallo que siga abierto. Los que se encontraron durante su verificación están corregidos y cada uno tiene una prueba que lo vigila: Mejor disponible dejaba un mp4 roto con algunos vídeos, y ahora todo vídeo sale en mkv; Detener podía perderse si se pulsaba justo cuando arrancaba yt-dlp; nada comprobaba que el botón Detener de la ventana llegara al proceso de la descarga en curso, que el hilo que descarga recibiera el mismo control que usa Detener ni que una lista se parara entre dos vídeos; dos textos de la ventana se componían fuera del módulo de textos; la prueba de datos privados no admitía el título del apartado del autor en el README; y la versión estaba escrita en dos sitios. El historial de cambios, documentation/changelog.md, los cuenta con más detalle.


Límites conocidos

La firma criptográfica de las herramientas no se verifica, solo su huella sha256 oficial. yt-dlp publica una firma, pero las bibliotecas de Rust que podrían verificarla dependen hoy de una versión de otra biblioteca con una vulnerabilidad abierta. El motivo completo, con sus fuentes, está en documentation/features.md.

El vídeo sale siempre en mkv, nunca en mp4. Es una decisión para no recodificar, no perder calidad y no dejar archivos rotos, porque mkv admite cualquier códec. Casi todos los reproductores lo abren, pero algún aparato antiguo que solo lea mp4 no podrá reproducirlo sin convertirlo antes con otro programa.

CeltDV depende de yt-dlp para hablar con los sitios de vídeo. Si un sitio cambia y yt-dlp todavía no se ha adaptado, la descarga falla hasta que se publica un yt-dlp nuevo, que CeltDV instala en cuanto lo encuentra.

El aviso de versión nueva consulta las publicaciones del repositorio de CeltDV en GitHub. Mientras ese repositorio no tenga ninguna publicación, la consulta no encuentra nada; no molesta, pero lo anota en el registro de errores.

La consulta de las publicaciones de las herramientas usa la API de GitHub sin identificarse, que admite 60 consultas por hora desde la misma dirección de internet. En un uso normal sobra, porque cada herramienta se consulta como mucho una vez al día o al mes, pero si se agotara, CeltDV seguiría usando lo instalado y volvería a intentarlo en la siguiente comprobación.


Lo que todavía no se ha comprobado

La ventana en un escritorio real de Windows no se ha probado a mano: en las pruebas automáticas se maneja sin ventana, y en Linux se ha comprobado que abre y se mantiene abierta en un servidor gráfico virtual.

No se ha descargado todavía una lista de reproducción real de principio a fin. La lógica de las listas tiene sus pruebas, pero falta la prueba con una lista de verdad.

No se ha mirado a mano el icono de la ventana en un escritorio Wayland de Linux.

No se ha probado a arrancar el paquete en un equipo sin conexión desde el primer momento, aunque el paquete ya trae las herramientas para no necesitarla.
