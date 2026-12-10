Documentación de CeltDV

Esta carpeta reúne todo lo que hace falta saber para usar CeltDV y para seguir trabajando en él. La presentación general del programa, con lo que hace, lo que no hace y su licencia, está en el README.md de la raíz del proyecto, que en el paquete portable está junto al ejecutable.


Qué contiene cada documento

El manual de uso, documentation/usage.md, explica la aplicación paso a paso para quien no la conoce: cómo descargar un vídeo, una lista o solo el audio, cómo funcionan los paneles de componentes y de historial, qué se puede cambiar en la configuración y qué hacer cuando algo falla.

La referencia de funcionalidades, documentation/features.md, describe con detalle técnico todo lo que hace el programa: la portabilidad, cómo se mantienen al día las herramientas, cómo se comprueba la firma de yt-dlp y por qué de ffmpeg y deno solo se puede comprobar la huella sha256, cómo se elige el contenedor del vídeo, cómo funciona el botón Detener y qué protecciones tiene contra un uso incorrecto.

La arquitectura, documentation/architecture.md, explica cómo está organizado el código, qué hace cada módulo, por qué se tomó cada decisión técnica y cómo se prueba.

El historial de cambios, documentation/changelog.md, recoge lo que cambia en cada versión.

Los defectos conocidos, documentation/defectos-conocidos.md, recogen los fallos y los límites que se conocen y lo que todavía no se ha podido comprobar.

En la carpeta documentation/infrastructure están los documentos para quien quiera compilar el programa o entender con qué se comunica. La visión general, documentation/infrastructure/overview.md, cuenta qué partes tiene CeltDV en marcha, dónde vive cada una y qué conexiones hace. Los requisitos, documentation/infrastructure/requirements.md, dicen qué hace falta para ejecutarlo y para compilarlo, con la lista de dependencias. Los servicios, documentation/infrastructure/services.md, describen cada herramienta externa, de dónde se descarga, cómo se comprueba y con qué argumentos se llama a yt-dlp. La guía de clonado, documentation/infrastructure/clone-guide.md, explica paso a paso cómo preparar un equipo, compilar, probar y crear el paquete, y los guiones documentation/infrastructure/setup.sh y documentation/infrastructure/setup.ps1 preparan el entorno de compilación en Linux y en Windows.
