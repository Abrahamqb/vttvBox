> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: idioma de las fuentes

## AD-105: Idioma de audio por perfil

**Fecha** 2026-12-22

**Contexto.** El usuario pidió asociar un idioma a cada perfil para ver primero las fuentes en ese idioma, sin perder el orden por semillas. El protocolo de addons no tiene un campo de idioma de audio: solo hay texto libre. Se midieron 799 fuentes de 7 títulos conocidos: 138 declaran español, todas con la bandera de España o de México; 435 no declaran ningún idioma. La primera en español llegaba a quedar en el puesto 22.

**Decisión.**
- **Dato.** Una columna opcional en `profiles`. Los idiomas son español latino (`es-419`), español de España (`es-ES`), español sin precisar (`es`), inglés (`en`) y «otro»; los tres que se ofrecen en el perfil son latino, España e inglés.
- **Lectura.** `domain` lee el texto con un analizador propio y pequeño, junto al de semillas. Ninguna biblioteca revisada distingue latino de castellano. Primero aparta los subtítulos y exige palabras enteras. La bandera de México es latino; la de España es español sin precisar, salvo que el texto diga «castellano». «Dual» y «Multi» no dicen qué idiomas son, y sin señales el idioma es desconocido, nunca inglés.
- **Orden.** El idioma pesa más que el enlace directo y que las semillas, salvo con 0 semillas. No se oculta nada: más de la mitad de las fuentes no declara idioma.
- **Audio.** El reproductor prefiere el idioma al abrir. Latino y castellano suelen llevar la misma etiqueta, así que después se mira el nombre de la pista.

**Consecuencias.** Sustituye el orden de CA-17.10 y AD-76 solo para perfiles con idioma. Aprueba de HU-33 y RF-19.2 solo el idioma de audio, en el perfil y no en Configuración; los subtítulos siguen fuera. Una versión anterior de la aplicación no abre la base migrada, como en cada migración. Una etiqueta falsa o ausente en el texto coloca mal la fuente hasta que se comprueba (AD-106).

**Estado** Aprobada por el usuario el 2026-12-22.

## AD-106: Comprobar el idioma leyendo el principio del vídeo

**Fecha** 2026-12-22

**Contexto.** De las 42 fuentes con más semillas de los 7 títulos medidos, 30 no declaran idioma. MKV y MP4 llevan la lista de pistas con su idioma, y en MKV basta con el principio. Con cuatro torrents libres abiertos a la vez, el primer MB llegó en entre 1,3 y 4,5 segundos; uno sin nadie agotó la espera de 60.

**Decisión.** Se comprueban solas las 5 con más semillas que no digan su idioma, y las demás con un botón. El motor abre el torrent, lee la cabecera y lo cierra, con 15 segundos como máximo. El resultado se guarda en el dispositivo por torrent y archivo. Es la mezcla que pidió el usuario: automática para las primeras y manual para el resto.

**Sesión aparte.** Las comprobaciones usan una segunda sesión de `librqbit`, con su carpeta dentro de la del motor y hasta 5 a la vez. `librqbit` comparte cada torrent por su hash y pide por adelantado para el torrent entero, así que en la misma sesión una comprobación podría encoger la ventana de lo que se reproduce, o al revés. Se crea con la primera comprobación y se cierra con el motor. Cuesta un segundo nodo DHT. El analizador de MKV y MP4 es propio, sin dependencias, con topes de lectura, saltos y pistas.

**Privacidad.** Comprobar conecta el equipo a torrents que la persona quizá no elija, y los demás participantes pueden ver su dirección IP. Por eso solo ocurre con el motor encendido, que exige consentimiento (AD-34), el aviso lo explica y Privacidad permite apagar la automática. No contradice AD-34: el motor sigue apagado por defecto y sin puertos de escucha.

**Consecuencias.** Comprobar toda la lista se descartó: puede pasar de 150 torrents por título. Los enlaces directos no se comprueban. La etiqueta de un vídeo la escribe quien lo creó y puede faltar o ser falsa; si falta, el idioma queda desconocido.

**Estado** Aprobada por el usuario el 2026-12-22.

## AD-107: Audio y subtítulos por separado en el perfil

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

**Decisión.** Un solo interruptor del dispositivo, en General, apaga HU-64, HU-65 y HU-60 a la vez. Está encendido por defecto: sin idioma en el perfil, casi nada cambia. No borra lo elegido en los perfiles ni lo ya comprobado.

**Consecuencias.** «Comprobar automáticamente» sigue en Privacidad para quien quiere el idioma sin conectarse a fuentes que no reproduce. El aviso del motor de torrents menciona la comprobación también con el interruptor apagado, porque puede encenderse después.

**Estado** Activa.

## AD-103: Doblada y subtitulada en cada fuente

**Fecha** 2026-12-22

**Contexto.** La comprobación de AD-106 ya lee la lista de pistas del vídeo, que incluye los subtítulos. El usuario pidió decirlo con las palabras de un cine.

**Decisión.** La misma lectura devuelve audio y subtítulos, sin descargar más. «Doblada» compara el audio con el idioma original de TMDB, y sin ese dato no se afirma. «Subtitulada» exige una pista completa.

**Consecuencias.** Lo comprobado antes de este cambio no dice nada de subtítulos: se muestra su audio y no se vuelve a comprobar solo. La lista se sigue ordenando por el audio (AD-107). Las etiquetas las escribe quien creó el archivo y pueden faltar o ser falsas.

**Estado** Activa.

## AD-108: Unión de las dos versiones del idioma de las fuentes

**Fecha** 2026-12-22

**Contexto.** Dos personas hicieron a la vez la misma función en `develop`. Una (HU-58 y HU-59, AD-99 a AD-101) filtra, recuerda por perfil y elige la pista antes de que suene. La otra (HU-60 a HU-65, AD-102 a AD-107) comprueba el idioma dentro del torrent, activa subtítulos y no oculta nada. Con 799 fuentes reales reconocen el español por igual, 138 y 137 de 138, pero 435 no declaran idioma y el filtro las ocultaba. El usuario pidió quedarse con lo mejor de cada una.

**Decisión.**
- **Lista.** Una fila de pestañas por idioma, con el del perfil elegido y «Todas» al lado. Une el filtro de la primera y el orden de la segunda en un solo control: «Latino» junto a «Latino primero» decían casi lo mismo, y elegir en otro panel no dejaba ver el resultado. Lo que no se sabe va debajo, a la vista, y ahí se dirige la comprobación. Se renuncia a elegir varios idiomas a la vez.
- **«Multi audio»** no cuenta como el idioma pedido: no dice cuáles trae.
- **Menos semillas primero** se retira: pone delante lo que casi nadie comparte. «Todas» conserva el orden por semillas.
- **Pista.** El aviso `on_preloaded` de AD-100, con las reglas de HU-64 y HU-60.
- **Idiomas.** El tipo que conserva el código de cualquiera, con los doce de la primera como opciones.
- **Números.** HU-58, HU-59 y AD-99 a AD-101 son de la versión que se publicó antes. Las de la otra pasaron a HU-64, HU-65 y AD-105 a AD-107; sus commits conservan los números viejos.
- **Base de datos.** Las dos usaban la versión 10 con contenido distinto. Se conserva la publicada, y las propias van detrás. Una base de la otra versión se reconoce porque le falta la columna de la publicada: se añade y se sigue desde la versión siguiente.

**Consecuencias.** Sustituye a AD-99 en qué oculta el filtro y en el orden ascendente, a AD-101 en cómo se pregunta y a AD-107 en los idiomas ofrecidos. CA-58.3 a CA-58.8 y CA-64.3 se leen con CA-66.1 a CA-66.6. El usuario confirmó el 2026-12-22 que lo habló con quien hizo la primera versión.

**Estado** Activa.

## AD-110: Varios idiomas a la vez y listas largas fluidas

**Fecha** 2026-12-22

**Contexto.** Con 364 fuentes el usuario vio la lista lenta, y las pestañas no cabían en el panel. Pidió una lista donde elegir uno o varios idiomas, con la misma lógica. AD-108 había renunciado a elegir varios.

**Decisión.**
- **Idiomas.** Un botón sustituye a la fila de pestañas y abre los idiomas en el mismo panel. Con varios salen las fuentes que traen alguno. El orden, el grupo «No dicen su idioma» y lo que recuerda el perfil no cambian.
- **Guardado.** Un solo idioma se guarda como antes; varios, como una lista en el mismo campo. No hay migración: una versión anterior no entiende la lista y vuelve al audio del perfil.
- **Lectura.** El texto de cada fuente se lee una vez por informe. Antes se leía entero con cada comprobación de idioma.
- **Pintado.** Solo se pintan las filas cercanas a la vista, la primera y la enfocada. Las demás son huecos del mismo alto, como en la rejilla de AD-65.

**Consecuencias.** Sustituye a AD-108 en las pestañas y en elegir un solo idioma. Cambiar de idioma cuesta una pulsación más. En compilación de desarrollo y con 364 fuentes de prueba, un repintado pasa de 315 a 38 ms, y el que sigue a una comprobación, de unos 850 a unos 40 ms.

**Estado** Activa.

## AD-111: Dos opciones de español, sin «Castellano»

**Fecha** 2026-12-22

**Contexto.** La lista ofrecía Español, Castellano y Latino. El usuario preguntó si las dos primeras no eran lo mismo. Con varios idiomas a la vez (AD-110), «Español» equivale a marcar las otras dos.

**Decisión.** Las variantes se llaman «Español (Latino)» y «Español (España)» en las fuentes y las pistas. En el perfil, «Latino» y «España», porque el nombre largo no cabe en una ventana de 960 × 600. «Español» a secas deja de ofrecerse como filtro: una fuente que no precisa cuenta en las dos. Un perfil que lo tenía empieza con las dos marcadas. Las palabras que se reconocen en el texto de las fuentes, «castellano» incluida, no cambian.

**Consecuencias.** Lo guardado no se toca: se interpreta al leerlo. Una pista que solo dice «español» se sigue llamando así, y un perfil que tenía ese audio lo conserva.

**Estado** Activa.
