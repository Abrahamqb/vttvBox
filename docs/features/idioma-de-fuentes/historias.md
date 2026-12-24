> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-feature

# Idioma de las fuentes

Pedida y aprobada por el usuario el 2026-12-22. Decisiones en [decisiones.md](decisiones.md).

## HU-64: Ver primero las fuentes en el idioma de mi perfil

Cubre: RF-19.2 (solo el idioma de audio), RF-04.

**Historia.** Como espectador, quiero que mi perfil tenga un idioma, para que al elegir fuente salgan primero las que lo traen y el vídeo arranque en él.

**Criterios de aceptación.**

1. CA-64.1: Al crear o editar un perfil se puede elegir Latino, España, Inglés o Sin preferencia. Los perfiles que ya existían quedan en Sin preferencia, y crear uno sigue pidiendo solo el nombre.
2. CA-64.2: Con idioma, «Elegir fuente» pone primero las fuentes que lo declaran. Para latino: latino, español sin precisar, español de España y el resto; para España, los extremos se intercambian. Dentro de cada grupo rige el orden de CA-17.10. Un torrent con 0 semillas sigue al final aunque esté en el idioma. Sustituido por CA-66.3 (2026-12-24).
3. CA-64.3: Dos botones sobre la lista eligen entre el idioma primero y más semillas, que es el orden de CA-17.10. Ninguno oculta fuentes. Pulsarlos no mueve el foco del botón y la lista vuelve arriba. Sin preferencia no aparecen y todo queda como antes. Con ellos siguen viéndose al menos tres fuentes enteras en Televisión a 1600 × 900 y escala de 125 % con el motor apagado, y seis en Escritorio a 1280 × 720. Sustituido por CA-66.1 (2026-12-24).
4. CA-64.4: Cada fila dice el idioma del audio si se conoce, también en su nombre accesible. Unos subtítulos en español no cuentan como audio en español, y una palabra del título tampoco.
5. CA-64.5: Si ninguna fuente declara el idioma, se dice y la lista queda con el orden de CA-17.10. Sustituido por CA-66.4 (2026-12-24).
6. CA-64.6: Al reproducir, suena la pista en el idioma del perfil si el vídeo la trae; entre varias en español se usa también el nombre de la pista. La persona puede cambiarla como siempre, y su elección no se deshace.
7. CA-64.7: Si el vídeo declara el idioma de todas sus pistas y ninguna es el del perfil, un aviso lo dice sin detener el vídeo, y el panel «Audio y subtítulos» ofrece elegir otra fuente. Con pistas sin idioma declarado no se avisa.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-105](decisiones.md#ad-105-idioma-de-audio-por-perfil).

## HU-65: Comprobar el idioma real de una fuente

Cubre: RF-04, RF-11.

**Historia.** Como espectador, quiero saber en qué idioma está una fuente que no lo dice, sin tener que reproducirla.

**Criterios de aceptación.**

1. CA-65.1: Con el motor de torrents encendido y un idioma en el perfil, al abrir «Elegir fuente» se comprueban solas las 5 fuentes por torrent con más semillas que no dicen su idioma. Con el motor apagado no se comprueba ninguna.
2. CA-65.2: Con el motor encendido, las demás fuentes por torrent sin idioma conocido tienen un botón «Comprobar idioma», con ratón, teclado y mando. Su icono no parece una descarga.
3. CA-65.3: La fila muestra que se está comprobando y después el idioma, o que no se pudo comprobar, y entonces se puede repetir. Cada comprobación termina en 15 segundos como máximo.
4. CA-65.4: Comprobar lee solo el principio del vídeo y, si hace falta, su final. No descarga el vídeo ni ocupa la ventana de caché de la reproducción.
5. CA-65.5: Un resultado no mueve las filas bajo la persona (AD-80). Lo que dice el vídeo vale más que lo que dice el addon.
6. CA-65.6: Los resultados se recuerdan en el dispositivo y esa fuente no se vuelve a comprobar. También se recuerda el idioma de las fuentes por torrent que se reproducen.
7. CA-65.7: Reproducir, cerrar el panel o apagar el motor cancela las comprobaciones pendientes. Reproducir una fuente que se está comprobando funciona igual que cualquier otra.
8. CA-65.8: El aviso para encender el motor explica la comprobación, y Configuración → Fuentes tiene un interruptor para la automática, encendido por defecto. El botón manual funciona con él apagado.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-106](decisiones.md#ad-106-comprobar-el-idioma-leyendo-el-principio-del-vídeo).

## HU-60: Ver en un idioma con subtítulos en otro

Cubre: RF-19.2 y HU-33 (subtítulos por defecto). Pedida por el usuario el 2026-12-22. Amplía CA-64.1.

**Historia.** Como espectador, quiero elegir en mi perfil el audio y los subtítulos por separado, para ver una película en inglés, o en su idioma original, con subtítulos en español sin activarlos cada vez.

**Criterios de aceptación.**

1. CA-60.1: El perfil tiene dos ajustes. Audio: Idioma original, Latino, España, Inglés, Japonés o Sin preferencia. Subtítulos: Ninguno, Latino, España o Inglés. Los perfiles que ya existían quedan sin subtítulos y con el audio que tuvieran.
2. CA-60.2: «Idioma original» usa el que da el proveedor de metadatos para ese título, en el orden de las fuentes y en la pista. Si no lo da, no hay preferencia y suena la pista por defecto del vídeo.
3. CA-60.3: Con subtítulos elegidos, se activan solos al empezar: primero la variante exacta, después español sin precisar y después la otra. Dentro de cada una, antes los completos que los de personas sordas, y antes los del vídeo que los del addon y los de OpenSubtitles. Los forzados y los de comentarios no se eligen.
4. CA-60.4: Si ni el vídeo ni el addon los traen en ese idioma, se buscan en OpenSubtitles aunque haya otros. Si tampoco están, un aviso lo dice y el vídeo sigue.
5. CA-60.5: Una pista mejor que llega tarde solo sustituye a la activada en los primeros 5 segundos y si aún no se vio ningún texto. Si no hay ninguna activada, entra la primera que sirva.
6. CA-60.6: Cambiar o quitar los subtítulos a mano detiene la elección automática hasta el siguiente vídeo.
7. CA-60.7: Los subtítulos elegidos se muestran aunque el audio acabe sonando en español.
8. CA-60.8: Con «Ninguno» nada cambia: ningún subtítulo se activa solo (CA-41.4).

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-107](decisiones.md#ad-107-audio-y-subtítulos-por-separado-en-el-perfil).

## HU-61: Apagar lo del idioma

Pedida por el usuario el 2026-12-22.

**Historia.** Como espectador, quiero poder apagar en Configuración todo lo del idioma, para usar la aplicación como antes.

**Criterios de aceptación.**

1. CA-61.1: Configuración → General tiene «Idioma de audio y subtítulos», encendido por defecto. Vale para el dispositivo, rige al momento y se recuerda.
2. CA-61.2: Apagado, el formulario de perfil solo pide el nombre, «Elegir fuente» va por semillas sin botones de orden, idioma en las filas ni comprobaciones, y el vídeo empieza con su audio por defecto y sin subtítulos. El ajuste de comprobar automáticamente no se muestra.
3. CA-61.3: Lo que eligió cada perfil se conserva y vuelve al encenderlo.

**Estado.** implementada (2026-12-22). Decisión [AD-102](decisiones.md#ad-102-un-interruptor-para-todo-lo-del-idioma).

## HU-62: Saber si una fuente está doblada o subtitulada

Cubre: RF-04, RF-07. Pedida por el usuario el 2026-12-22: «doblada al español o subtitulada, como el cine».

**Historia.** Como espectador, quiero ver en cada fuente si está doblada o subtitulada, y en qué idioma, para elegir como en la cartelera de un cine.

**Criterios de aceptación.**

1. CA-62.1: Al comprobar una fuente se leen también los subtítulos que trae el vídeo, en la misma lectura. Se recuerdan junto al audio, y también se leen al reproducirla.
2. CA-62.2: La fila dice «Doblada» con el idioma si el audio no es el original del título, y «Subtitulada» con el idioma si trae subtítulos completos. Puede decir las dos cosas. Los idiomas del perfil van primero.
3. CA-62.3: «Doblada» solo se dice si se conoce el idioma original. Si no, la fila dice el idioma del audio como hasta ahora.
4. CA-62.4: El texto del addon también vale para los subtítulos («Sub Español», «VOSE»). Lo que dice el vídeo vale más.
5. CA-62.5: Los subtítulos forzados y los de comentarios no hacen que una fuente sea «Subtitulada». Una fuente de la que no se sabe no dice «sin subtítulos»: la aplicación puede buscarlos aparte.
6. CA-62.6: El orden de la lista no cambia por los subtítulos. Los datos van también en el nombre accesible y no cambian el alto de la fila.
7. CA-62.7: Con el interruptor de HU-61 apagado no se muestra nada de esto.

**Estado.** implementada (2026-12-22), revisada; pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-103](decisiones.md#ad-103-doblada-y-subtitulada-en-cada-fuente).

## HU-66: Un solo filtro de idioma

Pedida por el usuario el 2026-12-22 tras comparar dos versiones de la misma función, hechas por separado: «saca lo mejor de cada uno». Une HU-58 y HU-59 de [interfaz adaptativa](../interfaz-adaptativa/historias.md) con HU-64, HU-65, HU-60 y HU-62.

**Historia.** Como espectador, quiero filtrar las fuentes por idioma sin perder de vista las que no dicen el suyo, y que cada perfil recuerde cómo lo dejé.

**Criterios de aceptación.**

1. CA-66.1: Sobre la lista hay un botón con los idiomas elegidos y cuántas fuentes hay (AD-110). Abre, en el mismo panel, una lista donde se marcan uno o varios: el idioma del perfil, «Todas», y los demás idiomas que hay en esa lista, cada una con su cuenta. Si el perfil está en español o no tiene idioma, las variantes del español van antes que los demás; el resto, de más a menos fuentes. No hay otro control de orden ni de filtro. Sin idioma en el perfil, la primera es «Todas», que quita los marcados; quitar el último también deja todas.
2. CA-66.2: Marcar un idioma lo guarda al momento, lleva las fuentes arriba y deja el foco en él. Los marcados llevan una marca. «Listo», Esc o el mando vuelven a las fuentes, con el foco en el botón. Los idiomas no cambian de sitio mientras el panel está abierto; los nuevos se añaden al final y las cuentas se actualizan.
3. CA-66.3: Con un idioma elegido van las fuentes que lo traen; con varios, las que traen alguno. El español se ofrece como Español (Latino) y Español (España), sin una opción aparte (AD-111). En cada una, las que solo dicen «español» van detrás de las exactas; con las dos marcadas, van mezcladas. «Todas» es el orden de CA-17.10, sin prioridad de idioma.
4. CA-66.4: Debajo, con el título «No dicen su idioma», siguen las que no lo declaran y las «multi audio», sin nada que pulsar para verlas. Si ninguna trae el idioma, se dice encima de ellas. Las de otros idiomas solo salen en su pestaña y en «Todas».
5. CA-66.5: La comprobación automática se dirige a las que no dicen su idioma, también sin idioma en el perfil. La que resulta traer el idioma de la pestaña sube a su grupo sin mover lo que se está mirando.
6. CA-66.6: La pestaña elegida se recuerda por perfil, entre títulos y al reabrir, y se borra con él. Si no se ha elegido ninguna, sigue al audio del perfil.
7. CA-66.7: La primera vez que entra un perfil sin nada elegido se le preguntan audio y subtítulos en una sola pantalla, con «Sin preferencia» y «Ninguno» como opciones válidas. No se vuelve a preguntar, ni a quien ya eligió. Se cambia al editar el perfil.
8. CA-66.8: El audio admite, además de los de CA-60.1, francés, italiano, alemán, portugués, coreano, chino, ruso e hindi, tras «Más idiomas».
9. CA-66.9: La pista de audio se elige antes de que suene ninguna.
10. CA-66.10: Un micrófono fino marca las dobladas, un altavoz el audio original y el recuadro de subtítulos los que trae. Las filas abrevian el idioma con su código: ES-MX, ES-ES, ES, EN, JA. «Doblada ES-MX» y «Sub. ES». El nombre accesible los dice enteros.
11. CA-66.11: Una base de datos creada por cualquiera de las dos versiones se abre con todos sus perfiles, preferencias, progreso y comprobaciones.
12. CA-66.12: El interruptor de HU-61 apaga también las pestañas y la pregunta.

**Estado.** implementada (2026-12-22), revisada; el botón y la selección múltiple, después de esa revisión. Pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisiones [AD-108](decisiones.md#ad-108-unión-de-las-dos-versiones-del-idioma-de-las-fuentes) y [AD-110](decisiones.md#ad-110-varios-idiomas-a-la-vez-y-listas-largas-fluidas).
