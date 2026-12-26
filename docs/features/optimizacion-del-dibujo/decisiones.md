> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: optimización del dibujo

## AD-155: La medida sale de un script y de un contador en la aplicación
Date: 2026-12-24
Context: HU-110 pide medir CPU, GPU, memoria y fotogramas con una sola orden, sin tocar los datos reales. Windows da los tres primeros desde fuera; cuántas veces se dibuja la interfaz solo lo sabe la aplicación.
Options:
- A) Un programa ajeno que cuente fotogramas (PresentMon). Nada que añadir a la aplicación, pero hay que descargarlo y pide permisos.
- B) Un script de Python sin dependencias, `scripts/medir.py`, y un contador en `AppRoot` que solo anota si existe la variable `VTTVBOX_TEST_FRAMES`, como ya hace `VTTVBOX_TEST_SILENT` con el sonido.
Decision: B.
Consequences:
- El contador va también en la versión publicada, sin efecto si la variable no está.
- Cuenta dibujos de la interfaz, no fotogramas del vídeo.
- Cada toma parte de una copia de los datos de prueba y se comprueba qué vídeo abrió: si no, lo visto en una toma cambiaba el vídeo de la siguiente.
- Solo mide en Windows.
Status: active

## AD-161: El uso del equipo se lee con las API de Windows, desde la interfaz
Date: 2026-12-24
Context: HU-119 enseña cuánto usa la aplicación de procesador, gráfica y memoria, y el nombre exacto de lo que decodifica. Los datos del vídeo los da mpv; los del equipo, solo el sistema.
Options:
- A) Una dependencia multiplataforma (`sysinfo`). Da procesador y memoria en los tres sistemas, pero no el uso de la gráfica por proceso ni cuál decodifica, que son la parte que falta.
- B) Las API de Windows con `windows-sys`, que ya es dependencia: tiempos y memoria del proceso, contadores de rendimiento de la gráfica y el nombre de la tarjeta que el contador señala.
Decision: B, aprobada por el usuario el 2026-12-24, en `ui-gpui/src/system.rs`, junto al resto de integraciones nativas. Lo que cuenta el reproductor pasa por el puerto `Player` (`watch_stats` y `stats`).
Consequences:
- En Linux y macOS el panel enseña solo lo del vídeo hasta que alguien escriba su lectura (CA-119.6).
- Vía prevista en Linux, sin probar: procesador y memoria de `/proc/self`, nombre del procesador de `/proc/cpuinfo` y uso de la gráfica de `/proc/self/fdinfo`, que rellenan los controladores de Intel y AMD. El de NVIDIA necesita su propia biblioteca, NVML.
- Vía prevista en macOS, sin probar: procesador y memoria con las llamadas del sistema, nombre del procesador con `sysctl` y el de la gráfica con Metal. No se conoce una API pública que dé el uso de la gráfica por proceso: esa fila no saldría.
- No hay un trait en `application` para el equipo: solo existe una lectura y no es un proveedor externo. Si otro sistema necesita la suya, basta otro `Meter`.
- El procesador se da en % de todo el equipo, como el Administrador de tareas. `scripts/medir.py` lo da en % de un núcleo: no son comparables a simple vista.
- El nombre de la gráfica sale de la que está decodificando, no de la que dibuja: en un portátil con dos pueden ser distintas.
- Con el ajuste apagado no se lee nada. Encendido y con el panel cerrado solo se cuentan los fotogramas perdidos, una vez por segundo.
- Teclas nuevas del reproductor: I en el teclado y Atrás (Share en PlayStation) en el mando. El mapa de Atrás no se ha probado con un mando.
Status: active
