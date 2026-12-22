# Decisiones: idioma de las fuentes

## AD-99: Idioma de audio por perfil

**Fecha** 2026-12-22

**Contexto.** El usuario pidió asociar un idioma a cada perfil para ver primero las fuentes en ese idioma, sin perder el orden por semillas. El protocolo de addons no tiene un campo de idioma de audio: solo hay texto libre. Se midieron 799 fuentes de 7 títulos conocidos: 138 declaran español, todas con la bandera de España o de México; 435 no declaran ningún idioma. La primera en español llegaba a quedar en el puesto 22.

**Decisión.**
- **Dato.** Una columna opcional en `profiles`. Los idiomas son español latino (`es-419`), español de España (`es-ES`), español sin precisar (`es`), inglés (`en`) y «otro»; los tres que se ofrecen en el perfil son latino, España e inglés.
- **Lectura.** `domain` lee el texto con un analizador propio y pequeño, junto al de semillas. Ninguna biblioteca revisada distingue latino de castellano. Primero aparta los subtítulos y exige palabras enteras. La bandera de México es latino; la de España es español sin precisar, salvo que el texto diga «castellano». «Dual» y «Multi» no dicen qué idiomas son, y sin señales el idioma es desconocido, nunca inglés.
- **Orden.** El idioma pesa más que el enlace directo y que las semillas, salvo con 0 semillas. No se oculta nada: más de la mitad de las fuentes no declara idioma.
- **Audio.** El reproductor prefiere el idioma al abrir. Latino y castellano suelen llevar la misma etiqueta, así que después se mira el nombre de la pista.

**Consecuencias.** Sustituye el orden de CA-17.10 y AD-76 solo para perfiles con idioma. Aprueba de HU-33 y RF-19.2 solo el idioma de audio, en el perfil y no en Configuración; los subtítulos siguen fuera. Una versión anterior de la aplicación no abre la base migrada, como en cada migración. Una etiqueta falsa o ausente en el texto coloca mal la fuente hasta que se comprueba (AD-100).

**Estado** Aprobada por el usuario el 2026-12-22.

## AD-100: Comprobar el idioma leyendo el principio del vídeo

**Fecha** 2026-12-22

**Contexto.** De las 42 fuentes con más semillas de los 7 títulos medidos, 30 no declaran idioma. MKV y MP4 llevan la lista de pistas con su idioma, y en MKV basta con el principio. Con cuatro torrents libres abiertos a la vez, el primer MB llegó en entre 1,3 y 4,5 segundos; uno sin nadie agotó la espera de 60.

**Decisión.** Se comprueban solas las 5 con más semillas que no digan su idioma, y las demás con un botón. El motor abre el torrent, lee la cabecera y lo cierra, con 15 segundos como máximo. El resultado se guarda en el dispositivo por torrent y archivo. Es la mezcla que pidió el usuario: automática para las primeras y manual para el resto.

**Sesión aparte.** Las comprobaciones usan una segunda sesión de `librqbit`, con su carpeta dentro de la del motor y hasta 5 a la vez. `librqbit` comparte cada torrent por su hash y pide por adelantado para el torrent entero, así que en la misma sesión una comprobación podría encoger la ventana de lo que se reproduce, o al revés. Se crea con la primera comprobación y se cierra con el motor. Cuesta un segundo nodo DHT. El analizador de MKV y MP4 es propio, sin dependencias, con topes de lectura, saltos y pistas.

**Privacidad.** Comprobar conecta el equipo a torrents que la persona quizá no elija, y los demás participantes pueden ver su dirección IP. Por eso solo ocurre con el motor encendido, que exige consentimiento (AD-34), el aviso lo explica y Privacidad permite apagar la automática. No contradice AD-34: el motor sigue apagado por defecto y sin puertos de escucha.

**Consecuencias.** Comprobar toda la lista se descartó: puede pasar de 150 torrents por título. Los enlaces directos no se comprueban. La etiqueta de un vídeo la escribe quien lo creó y puede faltar o ser falsa; si falta, el idioma queda desconocido.

**Estado** Aprobada por el usuario el 2026-12-22.

## AD-101: Audio y subtítulos por separado en el perfil

**Fecha** 2026-12-22

**Contexto.** El usuario preguntó por qué solo había tres idiomas y cómo ver en inglés con subtítulos en español. Pidió contrastarlo con otro modelo, que propuso mantener dos ajustes, añadir «Idioma original», no perder qué idioma es cada «otro» y limitar los cambios automáticos.

**Decisión.**
- **Dos ajustes**, no combinaciones con nombre, que se multiplican y dejan casos fuera.
- **Idioma original**, que resuelve cualquier idioma sin una lista larga. Sale de `original_language` de TMDB. Cinemeta no lo da, así que allí equivale a no tener preferencia.
- **Idiomas.** El dominio conserva el código de cada idioma en lugar de reducirlo a «otro», para no tener que volver a comprobar fuentes al ofrecer más. La lista completa de idiomas queda fuera hasta que haga falta.
- **Variantes en OpenSubtitles.** En 9 títulos consultados el 2026-12-22 hay 161 subtítulos `spa` y 4 `spl` (latino); ninguno `spn`. `spa` no dice cuál es, y no se trata como castellano.
- **La persona manda.** Lo automático termina con su primera elección, y pasados 5 segundos no se cambia una pista por otra mejor.

**Consecuencias.** Cambia CA-41.4 y HU-05 solo para quien eligió subtítulos en su perfil, y CA-41.2: el respaldo se consulta también cuando hay subtítulos pero no en el idioma pedido. Muchas veces los subtítulos saldrán en un español sin precisar aunque se pida latino. La lista de fuentes se sigue ordenando solo por el audio.

**Estado** Activa.

## AD-102: Un interruptor para todo lo del idioma

**Fecha** 2026-12-22

**Contexto.** El usuario pidió que lo nuevo del idioma fuera opcional desde Configuración.

**Decisión.** Un solo interruptor del dispositivo, en General, apaga HU-58, HU-59 y HU-60 a la vez. Está encendido por defecto: sin idioma en el perfil, casi nada cambia. No borra lo elegido en los perfiles ni lo ya comprobado.

**Consecuencias.** «Comprobar automáticamente» sigue en Privacidad para quien quiere el idioma sin conectarse a fuentes que no reproduce. El aviso del motor de torrents menciona la comprobación también con el interruptor apagado, porque puede encenderse después.

**Estado** Activa.

## AD-103: Doblada y subtitulada en cada fuente

**Fecha** 2026-12-22

**Contexto.** La comprobación de AD-100 ya lee la lista de pistas del vídeo, que incluye los subtítulos. El usuario pidió decirlo con las palabras de un cine.

**Decisión.** La misma lectura devuelve audio y subtítulos, sin descargar más. «Doblada» compara el audio con el idioma original de TMDB, y sin ese dato no se afirma. «Subtitulada» exige una pista completa.

**Consecuencias.** Lo comprobado antes de este cambio no dice nada de subtítulos: se muestra su audio y no se vuelve a comprobar solo. La lista se sigue ordenando por el audio (AD-101). Las etiquetas las escribe quien creó el archivo y pueden faltar o ser falsas.

**Estado** Activa.
