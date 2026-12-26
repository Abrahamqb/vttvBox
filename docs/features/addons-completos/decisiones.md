> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: addons completos

## AD-45: Las capacidades que faltan de los addons van en una feature nueva, como propuestas

**Fecha** 2026-12-21

**Contexto.** La prueba con addons externos (`docs/04-calidad.md`) mostró cinco capacidades que faltan: catálogos de addons, subtítulos de addons, pedir solo lo declarado, identificadores que no son de IMDb y aviso de streams descartados. El usuario aprobó registrarlas como propuestas, sin implementarlas todavía.

**Opciones.**
- A) Añadirlas a `primera-prueba-de-reproduccion` (donde viven HU-02, HU-03 y HU-05). Esa feature es la primera prueba, ya tiene criterios en `blocked` y reabrirla mezclaría un corte cerrado con trabajo nuevo.
- B) Añadirlas a `interfaz-adaptativa`. Esa feature es de interfaz; estas capacidades son de protocolo de addons y su ciclo de aprobación es distinto.
- C) Feature nueva `addons-completos`, con `requisitos.md`, `historias.md` y `decisiones.md`, numerando HU-35 a HU-39 a continuación de HU-34.

**Decisión.** C. Cada corte del repositorio es una feature con su propio ciclo de aprobación (`series-por-episodios`, `streams-por-torrent`), las cinco capacidades comparten origen y tocan la misma frontera (`infra-addons` y `application`), y las propuestas quedan aisladas hasta que el usuario las apruebe. Las historias refinan HU-02, HU-03 y HU-05 sin editarlas.

**Consecuencias.** Hay una carpeta más que mantener. Si el usuario aprueba una historia, se añade un plan y la decisión técnica correspondiente (por ejemplo, de dónde sale el identificador alterno de HU-38) antes de escribir código.

**Estado** Aprobada por el usuario el 2026-12-24.

## AD-46: Posible revisión de AD-28 por HU-36

**Fecha** 2026-12-21

**Contexto.** El código cita AD-28 (subtítulos que ofrece cada stream, con un tope por stream), y `docs/04-calidad.md` lo resume como "solo se usan los subtítulos que trae cada stream". El texto de AD-28 no está en ningún `decisiones.md` del repositorio ni en el índice de `docs/03-arquitectura.md` (salta de AD-26 a AD-30). HU-36 pediría subtítulos al recurso `subtitles` de los addons, lo que cambiaría ese comportamiento.

**Decisión.** No se cambia AD-28. Se anota HU-36 como posible revisión y, cuando el usuario la apruebe, se registrará una decisión nueva que reemplace o complemente AD-28. Contradicción preguntada al usuario (AGENTS.md, regla de la casa): se sigue sin esperar la respuesta.

**Actualización (2026-12-24).** AD-28 y AD-29 se reconstruyeron a partir del código (HU-85). El usuario las aprobó ese día.

**Consecuencias.** Mientras tanto, HU-36 es solo una propuesta y el código sigue como está.

**Estado** Sustituida por AD-126.

## AD-74: OpenSubtitles v3 como servicio de subtítulos de respaldo

**Fecha** 2026-12-21

**Contexto.** El usuario pidió "OpenSubtitles pro o el V3 por defecto" para cuando un addon o proveedor no traiga subtítulos. Contradice lo registrado: `AGENTS.md` §6 dice que la aplicación se distribuye sin ningún addon preinstalado, y RNF-02 exige 0 direcciones de addons preconfiguradas en el código. Por la regla de la casa del 2026-12-20 se acepta la solicitud, se pregunta y se registra aquí.

**Opciones.**
- A) Servicio interno de respaldo con OpenSubtitles v3, detrás de un puerto propio (`SubtitleFinder`). No es un addon instalado: no aparece en Configuración, no se consulta para streams y solo entrega texto de subtítulos.
- B) Preinstalar el addon v3 en la lista de addons. Contradice de lleno §6, y además la aplicación no pide subtítulos a los addons (HU-36, sin aprobar).
- C) La versión Pro. Necesita una configuración propia de cada usuario, así que no puede venir por defecto.

**Decisión.** A (pedido del usuario; la forma la propuso el asistente).
- Solo se consulta si el stream no trae subtítulos y el medio, ya cargado, no tiene pistas de subtítulos.
- Se ofrecen hasta 3 en español (`spa`) y 3 en inglés (`eng`). El servicio puede devolver más de 200 y se descargan al ofrecerlos. En los cinco títulos consultados el 2026-12-21 no apareció un código propio para español latino.
- Van primero los de nombre de archivo más parecido al texto de la fuente elegida, y al final los de copias grabadas en cine, cuyos tiempos no suelen servir. Es una aproximación: no garantiza la sincronía.
- En el selector se ven solo como "OpenSubtitles (es)" u "OpenSubtitles (en)" (pedido del usuario, 2026-12-21). Los del mismo idioma se distinguen por su orden.
- Los fallos se registran sin avisar en pantalla.

**Consecuencias.** Excepción a RNF-02, limitada a esta dirección. Al usarse el respaldo, el servicio recibe el identificador de IMDb del título (con temporada y episodio) y la dirección IP del usuario; no hay ajuste para apagarlo. Es un servicio de terceros sin garantía de disponibilidad, y sus condiciones de uso no se han revisado: hay que hacerlo antes de distribuir la aplicación. HU-36 sigue como propuesta.

**Resolución del usuario (2026-12-21).** OpenSubtitles v3 se queda como servicio interno de subtítulos de respaldo, encendido por defecto y como único servicio de subtítulos integrado. El código no cambia. `AGENTS.md` §6, RNF-02, RNF-02.1 y CA-02.2 recogen la excepción.

**Datos que salen hacia el servicio.** La dirección IP del usuario, el identificador de IMDb del título y, en un episodio, la temporada y el episodio. El nombre de la fuente solo se usa en el equipo para ordenar los resultados.

Configuración → Privacidad explica cuándo se consulta OpenSubtitles y qué datos recibe (CA-41.5).

**Estado** Aprobada por el usuario el 2026-12-21.

## AD-76: Lista de fuentes por semillas, sin errores por addon y solo a quien declara streams

**Fecha** 2026-12-21

**Contexto.** Petición directa del usuario sobre «Elegir fuente», que aprueba además HU-37.

**Decisión.**
- **Orden.** `StreamsReport::streams` mezcla los addons: directas (empiezan al momento) en su orden; torrents de más a menos semillas y, a igualdad, por resolución declarada; sin dato detrás; 0 semillas al final. El orden es estable.
- **Semillas y resolución.** Los addons las declaran solo en el texto. `domain` las lee (`Stream::seeders`, `Stream::resolution`) sin fallar ante texto raro: cuenta un número tras el icono de persona o brote, tras «Seeders:», «Seeds:» o «Semillas:», o delante de «seeders». El tamaño, el año y la calidad no llevan esas marcas. Se añade `proptest` (ya en el workspace) como dependencia de pruebas de `domain`.
- **Errores.** No se pintan por addon: cada fallo se registra con el nombre del addon y sin direcciones. Sin ninguna fuente hay un mensaje («no respondieron» si fallaron todos los consultados, «no hay fuentes» si alguno respondió) y «Reintentar». Los reintentos del adaptador no cambian y ningún addon se desactiva. Los errores del reproductor o del motor siguen arriba del diálogo.
- **HU-37.** Solo se piden streams a los addons cuyo manifiesto declara el recurso `stream` y el tipo del título. Los instalados antes de guardar esos datos se consultan. Los subtítulos de respaldo (HU-41) van por su propia vía y no cambian.

**Límites.**
- Se usan los nombres de recurso y los tipos globales que guarda AD-64, no los tipos propios de cada recurso.
- La lista aparece completa cuando han respondido todos o ha vencido su espera, como antes: no hay llegada por partes, así que no se mueve bajo el foco. Si se añade, el foco deberá seguir a la fuente y no a la posición (las claves de fila son hoy por posición). Desde el 2026-12-21 llegan por partes: ver AD-80.

**Estado** Activa. Sustituye el error por addon de CA-03.5, CA-03.6 y CA-37.4.

## AD-113: Lista de addons en un archivo JSON

**Fecha** 2026-12-22

**Contexto.** El usuario pidió exportar e importar los addons con JSON y dos botones en su apartado (HU-67).

**Decisión.**
- El formato es `{"addons": [{"name": "…", "manifestUrl": "…"}]}`. El nombre solo sirve para reconocer el addon; la versión, los recursos y los tipos se leen del manifiesto al importar.
- El puerto `AddonFile` está en `application` y el adaptador `JsonAddons` en `infra-store`. El selector de archivos es el del sistema, que ya da GPUI: no hay dependencias nuevas.
- Importar pasa por las mismas comprobaciones que instalar: aviso aceptado (RF-12.1) y manifiesto válido. Se consultan 8 a la vez.
- Los ya instalados se dejan como están, y ninguno se quita: importar solo agrega.
- Las direcciones se escriben completas, porque sin su configuración muchos addons no funcionan. Pueden llevar claves: se avisa junto a los botones y no se escriben en el registro.

**Límites.** El selector de archivos es del sistema y no se maneja con el mando. El archivo lo crea y lo elige la persona: la aplicación no trae ni enlaza ninguna lista (`AGENTS.md` §6).

**Estado** Activa.

## AD-126: Subtítulos de los addons instalados

**Fecha** 2026-12-23

**Contexto.** El usuario probó dos addons que ofrecen subtítulos y no hacían nada. Aprobó HU-36, que complementa AD-28: además de los que trae cada stream, se piden al recurso `subtitles` de los addons.

**Decisión.**
- Se consultan siempre que se reproduce, aunque el video ya traiga: la persona instaló el addon para eso. OpenSubtitles sigue siendo el último recurso (AD-74).
- Se eligen con la misma regla que los de OpenSubtitles (AD-74): 3 por idioma, español e inglés, los de nombre más parecido a la fuente primero. Un addon puede devolver casi 200 y cada uno que se ofrece se descarga.
- La espera es de 15 s y no los 45 de AD-124, porque retrasa a OpenSubtitles.
- Se activa solo el mejor para el perfil, con el orden de CA-60.3: medio, addons, OpenSubtitles.

**Consecuencias.** El addon recibe la dirección IP y el título o episodio, como ya pasa al pedirle fuentes; «Acerca de» lo dice. Los subtítulos en otros idiomas que ofrezca un addon no salen.

**Estado** Activa.

## AD-127: Catálogos de los addons en Películas y Series

**Fecha** 2026-12-23

**Contexto.** El usuario aprobó HU-35. Quedaba abierto dónde verlos: un addon declaraba 6 catálogos y otro, 70.

**Decisión.**
- Van en Películas y Series, tras un botón que abre la lista, y no como filas de Inicio: 70 filas taparían lo demás. Usan la misma rejilla, con su paginación.
- El elegido no se recuerda al cerrar la aplicación.
- Un título se abre por su identificador de IMDb, que el addon da como id, en `imdb_id` o en el enlace a su página. Los que no lo dicen se descartan y se anota cuántos (HU-38 sigue como propuesta).
- (Desde AD-168, a TMDB en vez de MetaHub.) La portada se pide a MetaHub por ese identificador, no a la dirección que dé el addon: así ningún servidor ajeno a la lista ya aprobada recibe la IP por mostrar una rejilla. Un título que MetaHub no tenga sale sin portada.
- El manifiesto se lee una vez por sesión, al entrar en la pantalla. No se guarda en la base.
- Los filtros propios de cada catálogo (`extra`) no se ofrecen, salvo la paginación.

**Consecuencias.** El addon recibe la IP al leer sus catálogos. Los nombres de los títulos salen en el idioma del addon, y su ficha, en el del proveedor.

**Estado** Activa.
