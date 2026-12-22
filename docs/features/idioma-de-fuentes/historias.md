# Idioma de las fuentes

Pedida y aprobada por el usuario el 2026-12-22. Decisiones en [decisiones.md](decisiones.md).

## HU-58: Ver primero las fuentes en el idioma de mi perfil

Cubre: RF-19.2 (solo el idioma de audio), RF-04.

**Historia.** Como espectador, quiero que mi perfil tenga un idioma, para que al elegir fuente salgan primero las que lo traen y el vídeo arranque en él.

**Criterios de aceptación.**

1. CA-58.1: Al crear o editar un perfil se puede elegir Latino, Castellano, Inglés o Sin preferencia. Los perfiles que ya existían quedan en Sin preferencia, y crear uno sigue pidiendo solo el nombre.
2. CA-58.2: Con idioma, «Elegir fuente» pone primero las fuentes que lo declaran. Para latino: latino, español sin precisar, español de España y el resto; para España, los extremos se intercambian. Dentro de cada grupo rige el orden de CA-17.10. Un torrent con 0 semillas sigue al final aunque esté en el idioma.
3. CA-58.3: Dos botones sobre la lista eligen entre el idioma primero y más semillas, que es el orden de CA-17.10. Ninguno oculta fuentes. Pulsarlos no mueve el foco del botón y la lista vuelve arriba. Sin preferencia no aparecen y todo queda como antes. Con ellos siguen viéndose al menos tres fuentes enteras en Televisión a 1600 × 900 y escala de 125 % con el motor apagado, y seis en Escritorio a 1280 × 720.
4. CA-58.4: Cada fila dice el idioma del audio si se conoce, también en su nombre accesible. Unos subtítulos en español no cuentan como audio en español, y una palabra del título tampoco.
5. CA-58.5: Si ninguna fuente declara el idioma, se dice y la lista queda con el orden de CA-17.10.
6. CA-58.6: Al reproducir, suena la pista en el idioma del perfil si el vídeo la trae; entre varias en español se usa también el nombre de la pista. La persona puede cambiarla como siempre, y su elección no se deshace.
7. CA-58.7: Si el vídeo declara el idioma de todas sus pistas y ninguna es el del perfil, un aviso lo dice sin detener el vídeo, y el panel «Audio y subtítulos» ofrece elegir otra fuente. Con pistas sin idioma declarado no se avisa.

**Estado.** en progreso (2026-12-22). Decisión [AD-99](decisiones.md#ad-99-idioma-de-audio-por-perfil).

## HU-59: Comprobar el idioma real de una fuente

Cubre: RF-04, RF-11.

**Historia.** Como espectador, quiero saber en qué idioma está una fuente que no lo dice, sin tener que reproducirla.

**Criterios de aceptación.**

1. CA-59.1: Con el motor de torrents encendido y un idioma en el perfil, al abrir «Elegir fuente» se comprueban solas las 5 fuentes por torrent con más semillas que no dicen su idioma. Con el motor apagado no se comprueba ninguna.
2. CA-59.2: Con el motor encendido, las demás fuentes por torrent sin idioma conocido tienen un botón «Comprobar idioma», con ratón, teclado y mando. Su icono no parece una descarga.
3. CA-59.3: La fila muestra que se está comprobando y después el idioma, o que no se pudo comprobar, y entonces se puede repetir. Cada comprobación termina en 15 segundos como máximo.
4. CA-59.4: Comprobar lee solo el principio del vídeo y, si hace falta, su final. No descarga el vídeo ni ocupa la ventana de caché de la reproducción.
5. CA-59.5: Un resultado no mueve las filas bajo la persona (AD-80). Lo que dice el vídeo vale más que lo que dice el addon.
6. CA-59.6: Los resultados se recuerdan en el dispositivo y esa fuente no se vuelve a comprobar. También se recuerda el idioma de las fuentes por torrent que se reproducen.
7. CA-59.7: Reproducir, cerrar el panel o apagar el motor cancela las comprobaciones pendientes. Reproducir una fuente que se está comprobando funciona igual que cualquier otra.
8. CA-59.8: El aviso para encender el motor explica la comprobación, y Configuración → Privacidad tiene un interruptor para la automática, encendido por defecto. El botón manual funciona con él apagado.

**Estado.** en progreso (2026-12-22). Decisión [AD-100](decisiones.md#ad-100-comprobar-el-idioma-leyendo-el-principio-del-vídeo).
