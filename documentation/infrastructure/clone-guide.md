Guía para reproducir el entorno desde cero

Esta guía explica, paso a paso, cómo preparar un equipo para compilar CeltDV, cómo pasar sus comprobaciones y cómo crear el paquete portable.


Instalar Rust

En Windows, descarga y ejecuta rustup-init.exe desde la página oficial de rustup (https://rustup.rs/). Acepta la instalación por defecto e instala las Build Tools de Visual Studio con C++ si te las pide. En Linux, ejecuta el instalador de la misma página e instala las bibliotecas de desarrollo que indica el guion documentation/infrastructure/setup.sh.

También puedes usar directamente los guiones documentation/infrastructure/setup.ps1 en Windows o documentation/infrastructure/setup.sh en Linux, que preparan todo eso y compilan.

Para comprobar que Rust está instalado, ejecuta rustc --version y cargo --version; los dos deben responder con su versión, que tiene que ser la 1.95 o posterior.


Obtener el código

Copia la carpeta del proyecto o clona el repositorio, y entra en ella con la terminal.


Compilar y comprobar

Para compilar el programa en modo de publicación, ejecuta cargo build --release. El ejecutable queda en la carpeta target/release.

Las cuatro comprobaciones que tiene que superar cualquier versión se ejecutan así. Las pruebas, con cargo test -p celtdv -p xtask. El linter, con cargo clippy -p celtdv -p xtask --all-targets --all-features -- -D warnings, que trata cualquier aviso como un error. El formato, con cargo fmt -p celtdv -p xtask --check, que no debe mostrar ninguna diferencia. Y la auditoría de dependencias, con cargo audit, que no debe encontrar ninguna vulnerabilidad; si no tienes cargo audit, se instala con cargo install cargo-audit.

Las pruebas con red, que descargan las herramientas y un vídeo de prueba en una carpeta temporal y lo borran todo al terminar, no se ejecutan por defecto. Se lanzan con cargo test --test integracion_red --features pruebas-de-red -- --ignored --nocapture --test-threads 1, y tardan unos minutos.

Las dos bibliotecas de la carpeta bibliotecas se prueban con su propio Cargo.lock: copia cada una a una carpeta fuera del proyecto y ejecuta allí cargo test --locked.


Crear y probar el paquete

Para crear el paquete portable, ejecuta cargo xtask empaquetar. La tarea compila en modo de publicación, copia el README.md y la documentación, descarga y comprueba yt-dlp, ffmpeg y deno, copia sus licencias desde la carpeta recursos/licencias del repositorio, comprobando la huella sha256 de cada una frente a la fijada en xtask/empaquetado.toml y sin descargarlas, y crea el paquete en la carpeta paquete dentro de target, o dentro de la carpeta que indique la variable CARGO_TARGET_DIR si la tienes definida. Al terminar muestra la ruta del paquete y su huella sha256.

Para probarlo, ejecuta cargo xtask probar-paquete seguido de la ruta del paquete. La tarea lo descomprime en una carpeta nueva y comprueba que está completo, que lleva exactamente las licencias fijadas, cada una con su huella, que cada documento que nombra la documentación está dentro del paquete y que cada herramienta arranca, y después abre CeltDV en modo de inspección, le pide su estado y lo cierra.


Ejecutar

Descomprime el paquete donde quieras y abre celtdv en Linux o celtdv.exe en Windows. Si en lugar del paquete copias solo el ejecutable de target/release a una carpeta vacía, la primera vez creará a su lado el archivo celtdv.toml y la carpeta celtdv-datos y descargará las herramientas. No hace falta instalar ninguna a mano ni tocar el PATH.


Comprobar que funciona

Pega la dirección de un vídeo, pulsa Consultar formatos, elige la carpeta, el formato y la resolución, y pulsa Descargar. Si todo va bien, el estado acaba en Completada y el archivo aparece en la carpeta elegida y en el historial.
