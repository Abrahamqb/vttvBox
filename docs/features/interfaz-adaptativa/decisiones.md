> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones de interfaz adaptativa

## AD-38: Dirección visual e interacción de la interfaz adaptativa

**Fecha** 2026-12-20

**Contexto.** vttvBox necesita una identidad visual propia y una interfaz que se pueda recorrer en escritorio y a distancia. GPUI es la interfaz nativa principal (AD-10). La experiencia comprende Inicio, fichas, fuentes, reproductor, catálogo, búsqueda, biblioteca, perfiles y configuración.

**Decisión aprobada por el usuario.** Los [doce mockups originales](diseno.md) son la referencia para la composición, jerarquía y recorrido de cada pantalla. El modo Escritorio usa navegación lateral. El modo Televisión usa navegación superior. La interfaz admite ratón, teclado y mando, con foco visible al navegar por teclado o mando. Ambos modos presentan las mismas funciones y conservan el contexto de navegación al cambiar de presentación.

Los fondos generales de la interfaz serán sólidos y neutros, sin degradados decorativos genéricos ni halos sintéticos. **Corrección del 2026-12-21, del usuario** ("Yo no tengo problemas con los degradados, pero hay unos que se ven muy forzados y genéricos de IA"): Se permiten degradados sobrios con una función clara (leer texto sobre una foto, fundir una imagen con el fondo, separar planos), en tonos del fondo o sacados de la propia imagen. Siguen fuera los decorativos genéricos: manchas de color, morado-azul, texto con degradado, halos, brillos y botones o tarjetas con degradado. No hay comprobación automática: se juzga mirando la pantalla. Esta regla prevalece sobre los fondos de los PNG. Se conserva el cristal translúcido aprobado para paneles y controles superpuestos, incluidos los controles del reproductor sobre el video; es un tratamiento localizado y no un fondo ambiental. Las imágenes del contenido se usan en sus áreas correspondientes. Cuando haya texto o controles sobre una imagen o un fotograma, se puede poner un velo local de color y opacidad uniformes para darles contraste. El desenfoque local detrás de paneles translúcidos queda pendiente de verificación en GPUI; si no es viable, afecta al rendimiento o no da contraste suficiente, se eleva la opacidad o se usa una superficie sólida.

**Tono sacado de la foto (2026-12-21, usuario: «si la foto de una película es verde, el degradado se puede adaptar»).** En Inicio, película y serie, el oscurecido y el fondo de la página donde acaba la foto usan un tono muy oscuro sacado de la propia foto (`theme::photo_tint`): un solo matiz, el que más pesa a la izquierda y abajo, sin contar casi negros, casi blancos ni grises; saturación limitada al 45 % y luminosidad fija al 10 %. Sin un matiz claro se usa el fondo neutro. Se calcula una vez por foto, sobre una copia de 48 px y fuera del hilo de la interfaz, y se guarda junto a la imagen en memoria. El cambio de tono dura 250 ms; mientras la foto siguiente carga se mantiene el color anterior, sin pasar por el neutro. El botón principal, la barra lateral, los textos y el anillo de foco no se tiñen, y las demás pantallas no cambian. Para leer el JPEG se activa la característica `jpeg` de `image`, que ya era dependencia; no entra ninguna nueva.

**Consecuencias.** El tratamiento visual se mantiene en `ui-gpui`. Los servicios de datos, reproducción y persistencia se consumen mediante los puertos y casos de uso de `application`. Los mockups orientan el diseño de las vistas. Los datos de muestra, las políticas de cambio automático de modo y los controles que requieren capacidades nuevas deberán concretarse en sus historias. La [evaluación técnica](viabilidad.md) identifica las capacidades disponibles y las pruebas pendientes.

**Estado** Activa.

**2026-12-21, el oscurecido sin líneas.** Un degradado de GPUI solo tiene dos paradas y, con una sola capa, se veía una línea donde empezaba a aclarar sobre fotos muy blancas. El lateral y el pie son ahora cuatro capas escalonadas cada uno. Bajo el texto el lateral sigue dando 0,72 (4,5:1 sobre blanco).

## AD-39: Conciliación de los mockups con los requisitos vigentes

**Fecha** 2026-12-20

**Contexto.** En la revisión de los [requisitos de la interfaz adaptativa](requisitos.md#contradicciones-y-huecos) se identificaron seis diferencias entre las referencias visuales y el comportamiento requerido o pendiente de definir. Se consultaron al usuario el 2026-12-20. Ese día aprobó mostrar la sinopsis al enfocar o pasar el ratón (C-1) y el crédito discreto a TMDB en Inicio (C-2).

| Referencia | Diferencia | Resolución | Estado |
| --- | --- | --- | --- |
| C-1 | RF-02 y CA-01.2 requieren póster, nombre y sinopsis por título. Las tarjetas de Inicio y Catálogo de los mockups 01 y 07 no muestran la sinopsis. | Mantener el póster y el nombre en la tarjeta y mostrar la sinopsis del título al enfocarlo con teclado o mando, o al pasar el ratón. | Revertida por el usuario (2026-12-21). |
| C-2 | Las referencias omiten la atribución que piden RF-10 y CA-01.4. AD-19 la sitúa en el pie de la interfaz principal. | Mostrar el crédito de TMDB de forma discreta y legible en el pie de Inicio. Repetirlo en Configuración → Acerca de. | Aprobada (en Acerca de, el 2026-12-24). |
| C-3 | Las referencias no ubican el control de torrents de RF-11 ni la marca de las fuentes que lo requieren (HU-07 y HU-08). | Ubicar el encendido y apagado en Configuración → Privacidad y marcar qué fuentes necesitan el motor. Mantener el motor apagado al iniciar y pedir consentimiento explícito antes de encenderlo desde Configuración o desde una fuente. | Aprobada (2026-12-21). |
| C-4 | La barra superior del modo Televisión carece de un acceso a Configuración. | Abrir Configuración desde el menú del avatar, accesible con ratón, teclado y mando. | Aprobada (2026-12-24). |
| C-5 | La ficha del mockup 02 muestra 4K y HDR como atributos del título. Esos datos corresponden a una fuente concreta. | Mostrar 4K y HDR en la fila de la fuente únicamente cuando el addon o el stream los declaren para esa fuente. | Aprobada (2026-12-24). |
| C-6 | El mockup 11 presenta el cambio automático de modo activado y RF-23 deja pendiente la regla de detección. | Ofrecer la elección manual de Escritorio o Televisión. Dejar el cambio automático para cuando se apruebe un criterio de detección. | Aprobada (2026-12-24). |

**Estado** Todas aprobadas por el usuario, las últimas el 2026-12-24, salvo C-1, que revirtió el 2026-12-21.

**2026-12-21, C-1 revertida por decisión del usuario.** Tras probar la aplicación, el usuario rechaza la sinopsis superpuesta en la tarjeta de póster. La tarjeta muestra póster, nombre y «año · género», y al enfocarla o pasar el ratón solo cambia el realce. La sinopsis que piden RF-02 y CA-01.2 se lee en la ficha del título (y en el destacado de Inicio), ya no por cada elemento de las listas: esa contradicción queda registrada y aceptada por el usuario. CA-15.5 y CA-21.5 se ajustan.

**2026-12-21, C-3 aprobada.** El usuario pidió quitar de la cabecera «Motor de torrents: … / Activar / Apagar». El control queda solo en Configuración → Privacidad. El aviso de consentimiento se desacopla del control: se superpone a la ventana desde cualquier pantalla que pida encender el motor (una fuente torrent), y nunca se enciende sin aceptarlo (AD-34).

**Aprobado el 2026-12-21, pendiente de interfaz.** HU-27 (Configuración → Acerca de) y HU-15 (crédito de Inicio) mostrarán el logotipo aprobado y la atribución de TMDB. [Requisitos de atribución de TMDB](https://developer.themoviedb.org/docs/faq#what-are-the-attribution-requirements)

**2026-12-21, HU-27.** C-3 (torrents en Privacidad) y C-2 en Acerca de aplicadas por defecto y aprobadas por el usuario el 2026-12-24 ([AD-62](#ad-62-configuración-por-secciones-de-hu-27)). El logotipo de TMDB no se incluye: no se pudo leer la licencia de sus recursos.

**2026-12-21, HU-10.** C-6 (solo elección manual de modo, sin cambio automático) y C-4 (Configuración desde el avatar en televisión) aplicadas por defecto y aprobadas por el usuario el 2026-12-24 ([AD-63](#ad-63-modo-televisión-y-selector-de-modo-de-hu-10)).

**2026-12-21, HU-16.** C-5 (4K y HDR solo en la fila de la fuente que los declara, nunca como atributo de la ficha) aplicada por defecto, aprobada por el usuario el 2026-12-24 ([AD-67](#ad-67-ficha-de-película-de-hu-16)).

## AD-40: Revisión independiente de V2 hecha por Claude Sonnet en lugar de Codex

**Fecha** 2026-12-20

**Contexto.** El [plan](plan.md) asigna a Codex la revisión independiente de las pruebas de la fase 0. Codex alcanzó su límite de uso el 2026-12-20 y no estuvo disponible para revisar V2 (vídeo a pantalla completa, `experiments/spikes/fullscreen-video/README.md`).

**Decisión aprobada por el usuario.** La revisión de V2 la hizo Claude Sonnet con contexto limpio, en lugar de Codex. Es un desvío del plan aprobado y queda anotado al final del README del spike. Codex puede volver a revisar V2 cuando esté disponible, y su revisión prevalece si discrepa.

**Consecuencias.** La independencia es menor que la prevista en el plan, porque el revisor es de la misma familia de modelos que escribió el spike. Los criterios que la revisión dejó como `blocked` no cambian de estado por este desvío.

**Estado** Activa hasta que Codex repita la revisión.

## AD-41: Vía del mando para HU-13 (WinMM y XInput con `windows-sys`)

**Fecha** 2026-12-20

**Contexto.** HU-13 exige leer un mando en Windows dentro de GPUI y AD-35 exige justificar toda dependencia nueva. V1 (`experiments/spikes/gamepad/README.md`) probó las vías con el mando genérico del usuario, que es DirectInput y no lo ve XInput.

**Decisión aprobada por el usuario.** WinMM como vía principal y XInput para los mandos que lo expongan, ambas mediante `windows-sys` 0.61.2. Esa versión ya está en el `Cargo.lock` del producto (Microsoft, licencia MIT o Apache-2.0), así que no se añade ninguna dependencia nueva.

**Implementación de B2 (2026-12-21).** `ui-gpui` declara la versión ya resuelta de `windows-sys` para Windows con `Win32_Foundation`, `Win32_Media_Multimedia` y `Win32_UI_Input_XboxController`. Se conserva un solo mando activo hasta que falle una lectura. Cada búsqueda toma el primer mando XInput disponible para conservar su mapa estándar o el primer WinMM disponible si XInput no encuentra ninguno. Esto evita emitir la misma pulsación por ambas vías. WinMM usa POV continuo cuando el mando lo declara y discreto en los demás casos. En ambas vías las diagonales exactas de la cruceta favorecen la horizontal en los dos sentidos. Un error de lectura reanuda la búsqueda. Al conectar, los botones sostenidos requieren una nueva pulsación. El canal tiene una sola ranura. Si está llena, el sondeo fusiona los comandos pendientes por ranura con los de la siguiente muestra y los reintenta. GPUI despacha las acciones únicamente en la ventana activa y cierra el canal al cerrar la ventana.

**Límites de B2.** WinMM usa un único mapa, 1 = aceptar y 2 = volver, verificado solo con el mando genérico del usuario. Otros mandos WinMM pueden tener los botones cambiados. Se añadirá un mapa por dispositivo (`wMid`/`wPid`) cuando haya otro mando para verificarlo. Durante la búsqueda, un slot XInput fantasma de Steam o DS4Windows también tiene siempre prioridad sobre WinMM.

**Consecuencias.** Quedan `blocked` y se reobservan en HU-13: cruceta frente a stick, repetición física al mantener y conexión en caliente. La vía XInput es una extrapolación sin observación: el mando del usuario es DirectInput y no se probó XInput con un dispositivo real, así que queda `blocked`. CA-13.1 (mando de disposición estándar) sigue sin observarse. Los criterios de HU-13 de `docs/04-calidad.md` siguen `blocked`, porque son de la historia de producción.

**2026-12-24, WinMM solo se consulta si Windows ve un mando.** Sin mando, cada consulta a la primera posición de WinMM deja abiertas 11 claves del registro, y la búsqueda se repite cuatro veces por segundo. Antes de consultarla se mira la lista de dispositivos de entrada de Windows (Raw Input), que no deja nada abierto, y se busca uno declarado como joystick o gamepad. Se descartó espaciar la búsqueda, porque solo hacía la fuga más lenta. Un mando que Windows no declare como joystick ni gamepad ya no se detecta por WinMM. La verificación con el mando genérico del usuario es anterior a este cambio: hay que repetirla (CA-13.7). Se corrige como CA-13.6.

**Estado** Activa. Evidencia: `experiments/spikes/gamepad/README.md`.

## AD-42: Controles del reproductor para el hito M2 (banda translúcida sin desenfoque)

**Fecha** 2026-12-20

**Contexto.** V2 (`experiments/spikes/fullscreen-video/README.md`) midió el vídeo a pantalla completa con controles encima, el coste del desenfoque y la resolución de presentación.

**Decisión aprobada por el usuario.** Para el hito M2, los controles son una banda translúcida `#111315` al 72 % sin desenfoque, sobre un búfer de 960 × 540 presentado a pantalla completa. A 1080p también se sostuvo el umbral con medio de 480p, pero con 73 % de un núcleo frente a unos 30 %. El desenfoque local por CPU queda como mejora posterior: depende del render por software y desaparece si se pasa a render por GPU para 4K.

**Consecuencias.** Sin medir: 4K real, decodificación de 1080p real y 60 fps. Los criterios de HU-18 de `docs/04-calidad.md` siguen `blocked`, porque son de la historia de producción. Esta decisión concreta la que AD-38 dejó abierta sobre el desenfoque. Los constructores de cristal (banda, panel flotante y velo) y los radios se añaden con HU-17, HU-18 y HU-19, cuando haya quien los use: `theme.rs` conserva solo lo que se consume.

**Estado** Activa. Evidencia: `experiments/spikes/fullscreen-video/README.md`.

**Integración de HU-18 (2026-12-21).** Una sola ventana mantiene la ficha en memoria y dedica todo el área de contenido a `PlayerView` mientras reproduce. Pantalla completa alterna el modo nativo de GPUI y Volver restaura el modo previo. La película vuelve a sus fuentes y el episodio a la temporada que lo abrió. El título y la banda se pintan con `deferred` y `occlude`. Las teclas y las acciones del mando comparten saltos de 10 s y pasos de volumen de 5 puntos porcentuales. El arrastre previsualiza la posición y ejecuta un salto al soltar. «Ver de nuevo» vuelve a abrir la misma fuente, incluidos los subtítulos externos, porque el puerto ignora los saltos en `Ended` (AD-51).

**Actualización (2026-12-21).** El búfer pasa a 1920 × 1080 con decodificación por GPU (AD-72), confirmado como respaldo por AD-154 (2026-12-24). La banda sin desenfoque no cambia.

La selección de pistas que ofrecía la vista anterior se conserva en un diálogo de la banda para medios con varias pistas de audio o con subtítulos. Las flechas recorren sus opciones mientras está abierto (AD-44, AD-50). La banda también admite M para silenciar y T para abrir o cerrar Pistas. HU-19 completará la pantalla de pistas.

**Revisión de HU-18, HU-17 y HU-13 (2026-12-21).** La corrigió Claude Sonnet porque Codex no tiene cuota hasta las 11:02 (mismo desvío que AD-40). La banda solo se oculta en `Playing`, `Paused` o `Ended`: una espera o un error la mantienen, y un fallo nuevo la devuelve. El panel de pistas se apila sobre la banda dentro del mismo contenedor y sigue su altura si se parte en dos filas. `selectable` pasó a `widgets/selectable.rs`, con lo que `player` ya no depende de `movie_view`. Mantener izquierda o derecha repetiría el salto de 10 s cada 120 ms (80 s por segundo); decisión: entre dos saltos de teclado o mando hay 500 ms de pausa (unos dos saltos por segundo al mantener), sin pausa en los botones ni en el diálogo de pistas. Si se quiere otro valor, es `SEEK_COOLDOWN` en `player/view.rs`.

## AD-43: Vistas existentes en la raíz de ui-gpui y revisores de HU-11 y HU-14

**Fecha** 2026-12-20

**Contexto.** La reorganización de HU-14 creó `screens/` y movió solo el catálogo. Las vistas `addons_panel`, `movie_view`, `series_view` y `torrent_panel` siguen en la raíz de `crates/ui-gpui/src`.

**Decisión aprobada por el usuario.** Esas vistas se quedan en la raíz y cada historia que las toque las mueve a `screens/`, para no mezclar un traslado masivo con cambios de comportamiento. Además, HU-11 la implementó Claude Sonnet y la revisión de HU-14 la hizo Claude Opus, en lugar de Codex, por decisión del usuario del 2026-12-20 de no esperar a Codex (mismo desvío y misma salvedad de independencia que AD-40).

**Consecuencias.** Hasta entonces la estructura es mixta. La revisión de Codex, cuando esté disponible, prevalece si discrepa.

**Estado** Activa.

## AD-44: Acciones de navegación de HU-11 (cuatro `Move*`, sin Tab, una ventana, foco inicial)

**Fecha** 2026-12-21

**Contexto.** La revisión independiente de HU-11 dejó cuatro puntos de diseño que conviene poder revertir.

**Decisión aprobada por el usuario.**
- El movimiento se expresa con cuatro acciones unitarias (`MoveUp`, `MoveDown`, `MoveLeft`, `MoveRight`) y no con `Move(dir)`, porque una acción con datos obliga a añadir `serde` y `schemars` a `ui-gpui`.
- No se enlazan Tab ni Shift+Tab por ahora: `diseno.md` las menciona, pero ningún criterio de HU-11 las exige.
- Se supone una sola ventana: el estado de foco es un global único.
- `AddonsPanel` ya no se enfoca solo al arrancar: el foco inicial es la primera película (CA-11.5).
- Los diálogos viven en una pila con origen propio, y un diálogo sin elementos pintados no atrapa el teclado.
- Ampliación (2026-12-21, tras la observación de la fase A): los diálogos son modales. Con un diálogo abierto, una capa transparente (`deferred` con `occlude`) absorbe los clics sobre todo lo demás y el diálogo se pinta encima, de modo que un clic fuera no activa elementos de detrás ni abre otro diálogo. El origen de cada diálogo se fija con el foco real del primer fotograma tras abrirlo y no cambia por clics posteriores. Si no hay catálogo, el foco de partida cae en el primer elemento pintado, y si el elemento enfocado deja de pintarse el foco pasa al siguiente (o al anterior si era el último).
- Corrección tras la re-observación de la fase A (2026-12-21). La pasada que asigna el foco se ejecuta después de que GPUI registre los botones diferidos. Al abrir un diálogo, el foco entra en su opción de partida («No acepto» en ambos avisos). Las flechas, la activación, la herencia del foco y Esc se limitan al diálogo superior. Al cerrarlo, se restaura su origen o el vecino que siga pintado en el ámbito de origen. La raíz despacha la activación sin tomar prestada su entidad para que una fila del catálogo pueda actualizarla.
- Corrección de D-01 y D-02 (2026-12-21). Cada película o episodio abierto tiene su propio desplazamiento de fuentes. «Volver» es el foco de partida mientras la ficha no tiene fuentes seleccionables. Si completa la carga mientras «Volver» sigue enfocado, el foco se conserva ahí.
- Corrección tras la revisión cruzada de la fase A (2026-12-21). Si Enter llega con la fila enfocada fuera del área visible, solo la revela y la activación queda para la siguiente pulsación. La serie sin episodios a la vista (cargando, fallida o vacía) también arranca en «Volver». Abrir una pantalla toma el origen del foco real, no el del último fotograma. La clave de foco de «Quitar» usa la dirección del addon, no su posición. Cada lista tiene su propio desplazamiento, renovado al cambiar de temporada o de reproducción.

**Consecuencias.** Enlazar direcciones desde un archivo de teclas exigiría pasar a una acción con datos. Con varias ventanas habría que mover el estado de foco a la ventana. El anillo usa `.focus` y no `.focus_visible`, porque este último depende de una tecla física y ocultaría el anillo cuando el foco lo mueva el mando.

**Estado** Activa.

## AD-47: El plan se reorganiza en una pista de backend previa y una de frontend

**Fecha** 2026-12-21

**Contexto.** El plan pareaba en cada fase una pantalla con otra y construía el backend dentro de la misma historia que la pantalla. El usuario no quiere priorizar algo que llegue crudo.

**Decisión aprobada por el usuario.** "No quiero darle prioridad a algo que llegue crudo; si hay que hacer cosas de backend, hazlas antes de ir al frontend". El plan queda en dos pistas en paralelo, una por herramienta y con una entrega en curso por pista:
- Backend (B1 a B10: perfiles, mando, puerto del reproductor, modo, catálogo, detalles, favoritos, progreso, colecciones y búsqueda), con migraciones 002 a 006 sin cambiar de dueño de número.
- Frontend: cada pantalla empieza solo con su backend cerrado (pruebas en verde y revisión cruzada). El orden de pantallas se mantiene salvo HU-12, HU-27 y HU-28, que no tienen backend y se adelantan; HU-13 queda como cableado tras B2.
- Revisión cruzada: quien implementa una pista revisa la otra. Por defecto Codex hace el backend y Claude el frontend.
- La observación en pantalla baja a una por fase, corta y con lista de pasos, a cargo de un agente o del usuario. Foco, teclado, navegación y estados se cubren con pruebas automáticas de GPUI.
- El modelo se elige por la complejidad real de la tarea: Opus vale para revisiones o depuración difíciles (corrección del usuario del 2026-12-21: no forzar modelos débiles para ganar tiempo). Lo que se evita es el desperdicio: observaciones largas paso a paso en pantalla, rondas repetidas e informes largos.

**Consecuencias.** Las letras de fase de B a J del plan anterior dejan de existir y se redefinen (B a H, más Z). El frontend puede esperar al backend, lo que se mitiga con las historias sin backend. Revertir es volver a parear historias por fase.

**Estado** Activa.

## AD-48: Soporte de pruebas de GPUI para la navegación

**Fecha** 2026-12-21.

**Decisión.** Activar `test-support` de GPUI 0.3.0 en las dependencias de desarrollo de `ui-gpui`. `TestAppContext` permite probar el despacho de teclas, el foco y los clics con la plataforma de prueba de GPUI.

**Consecuencia.** `Cargo.lock` incorpora las dependencias transitivas de la característica. Las compilaciones de la aplicación sin pruebas conservan su configuración de GPUI.

## AD-49: Perfiles locales y migraciones SQLite

**Fecha** 2026-12-21.

**Decisión.** Los nombres de perfil son únicos sin distinguir mayúsculas, como decidió el usuario. Al crear o renombrar se eliminan los espacios exteriores, se rechazan los caracteres de control y se admiten de 1 a 24 caracteres Unicode. SQLite aplica `UNIQUE` con una colación Unicode registrada en cada conexión, para cubrir también nombres como «Álvaro» y «álvaro». La colación usa `unicase` 2.10.0, ya presente en el lockfile como dependencia transitiva. `infra-store` hereda `unicase` del workspace y habilita `collation` en `rusqlite`. `unicase` mantiene la comparación Unicode y tiene licencia MIT o Apache-2.0.

La colación `PROFILE_NAME` solo existe en el proceso de la aplicación. Las operaciones sobre `profiles` que la requieren fallan en otras herramientas SQLite con «no such collation sequence». Al actualizar `unicase` hay que ejecutar `REINDEX profiles` desde una conexión que registre la colación actualizada.

Elegir un perfil solo comprueba que su identificador existe en la lista. El perfil activo vive en memoria de la UI. La base nueva empieza sin perfiles y los addons siguen siendo globales.

**Persistencia.** `PRAGMA user_version` numera las migraciones. Una transacción inmediata lee la versión, aplica las migraciones pendientes y actualiza la versión con su cambio de esquema. La 001 conserva la tabla `addons` y la 002 crea `profiles` con identificadores que no se reutilizan. Se rechazan versiones futuras. Cada conexión activa `foreign_keys`. Las tablas futuras con datos del perfil usarán `profile_id REFERENCES profiles(id) ON DELETE CASCADE` para eliminar solo los datos del perfil borrado.

**Estado** Implementada en B1, pendiente de revisión cruzada.

## AD-50: Convenciones de ratón de HU-12 (resaltado único, fila con botones solo para el ratón)

**Fecha** 2026-12-21.

**Decisión.**
- Todo elemento activable se resalta al pasar el ratón con un solo fondo, `theme::hover()` (`#32373C`, con el contraste del texto probado en `theme`), y puntero de mano. Filas y botones lo toman de `theme::pointer`, que usa ese único token; la fila elegida de una lista conserva su relleno de selección.
- `widgets::row::scroll_row` es la fila horizontal desplazable: la rueda la mueve de lado y los botones «‹» y «›» avanzan o retroceden el 80 % del ancho visible sin pasar de los extremos. Una flecha cuyo sentido no puede mover (una sola temporada, extremo alcanzado, ventana ensanchada) se muestra deshabilitada: sin resaltado, sin mano y sin efecto al pulsarla. Cada elemento de la fila no pasa del ancho visible y su texto se parte en líneas, para que un nombre largo no quede siempre «oculto». Los botones son solo para el ratón y no entran en el recorrido de flechas ni del mando, que ya recorren los elementos de la fila con `Spot::in_list` y la desplazan hasta mostrarlos. La usa por ahora la fila de temporadas, que antes se partía en varias líneas; las filas de pósters de HU-15 y HU-21 la reutilizarán.

**2026-12-21 (AD-68).** Las flechas van superpuestas a los extremos para no desplazar los elementos; la que no puede mover ya no se pinta, en lugar de mostrarse deshabilitada.
- Los avisos (addons y torrents) se cierran con su botón de rechazo «No acepto»; no se añade un «Cerrar» redundante. Los diálogos nuevos de HU-17, HU-19 y HU-24 llevan su propio botón de cierre visible, y el botón de cierre reutilizable se extrae cuando haya un segundo diálogo que lo comparta. Los paneles integrados en la pantalla (addons, pistas) no son superpuestos y no se cierran. CA-12.4 pertenece al reproductor de HU-18.
- Corrección de HU-11 hallada al probar los clics: la sonda de cada elemento enfocable se fija a la esquina superior izquierda. Sin los bordes, en un botón de bloque quedaba debajo del texto y su rectángulo (usado por las flechas y por `Item::hidden`) no coincidía con lo pintado.

**Consecuencias.** El aspecto del resaltado se observa al final de la fase B. Cambiar el color es tocar un token. Si las flechas de la fila deben ser alcanzables con teclado o mando, hay que registrarlas como elementos enfocables y aceptar que entren en el recorrido.

**Estado** Implementada en HU-12; revisión cruzada aplicada (repintado al revelar un elemento oculto, ancho máximo por elemento, flechas deshabilitadas).

**2026-12-21, botones en píldora (petición del usuario).** El botón principal (`widgets::button::primary_button`, marfil con texto oscuro e icono de reproducir) y el secundario de cristal (`glass_button`) no usan `theme::pointer`: bajo el puntero el marfil se oscurece a `theme::ivory_hover()` (contraste probado en `theme`) y el cristal toma `theme::hover()`. Cada uno lleva 5 px de aire transparente para que el anillo de foco, que se pinta por dentro y en color de texto, caiga sobre el fondo y no sobre el marfil.

**2026-12-21, «Quitar» de «Continuar viendo» (encargo).** Solo se ve con el puntero sobre su tarjeta o con el foco en ella o en el propio botón. Se sigue pintando y ocupa su sitio, así que nada se mueve y las flechas y el mando llegan a él. La confirmación no cambia.

## AD-51: Saltos precisos y controles de audio en el puerto del reproductor

**Fecha** 2026-12-21.

**Contexto.** B3 prepara HU-18 y reutiliza la cola de órdenes y el hilo de reproducción de AD-24. El salto de 10 s de CA-18.4 admite 1 s de tolerancia.

**Decisión.** `Player` admite saltos absolutos y relativos en segundos. El adaptador pide saltos precisos con `seek` en libmpv (`absolute+exact` y `relative+exact`). Así el salto relativo parte de la posición del reproductor al ejecutar la orden, sin calcularla a partir de la última lectura de la interfaz. [Manual de mpv](https://mpv.io/manual/stable/#playback-control)

`PlaybackInfo` reutiliza posición y duración y expone el volumen de 0 a 100 y el silencio por separado. El adaptador lee y escribe `volume` y `mute` en el mismo hilo, de modo que silenciar y restaurar conserva el volumen. Ignora valores no finitos y posiciones absolutas negativas, y limita el volumen al rango. El rechazo de un control se registra sin pasar la reproducción a `Failed`.

Los saltos se ignoran sin medio activo, durante la carga y en `Ended`. Para `Ended`, HU-18 ofrecerá «Ver de nuevo» o deshabilitará la barra de progreso. Cada medio nuevo empieza reproduciendo aunque el anterior estuviera en pausa.

**Estado** Implementada en B3 con revisión cruzada aplicada.

## AD-52: Modo de pantalla como preferencia del dispositivo

**Fecha** 2026-12-21.

**Decisión.** El modo de HU-10 (escritorio o televisión) es del dispositivo, no del perfil: describe la pantalla en la que corre la aplicación, ni el plan ni HU-10 lo ligan a un perfil y CA-10.5 pide conservarlo al reabrir. Se guarda en la tabla `settings (key, value)` de la migración 003 (AD-49), con la clave `display_mode` y los valores `desktop` y `television`. Sin fila, o con un valor que no se reconoce, el modo es escritorio. La tabla clave-valor admite las siguientes preferencias del dispositivo sin otra migración. `application` expone `ManageSettings` sobre el puerto `SettingsStore`.

**Estado** Implementada y cerrada en B4. La revisión la hizo Codex por la cuota disponible de Claude. Los valores ilegibles se tratan como ausentes y los errores de SQLite se propagan.

## AD-53: Selector de perfiles de HU-23 (raíz de la ventana, avatares y flujo)

**Fecha** 2026-12-21.

**Decisión.**
- La ventana tiene una raíz propia, `AppRoot` (`app.rs`), que muestra el selector o el catálogo del perfil elegido. El perfil activo es un valor en memoria de esa raíz (AD-49). Cada vez que se elige uno se crea un `CatalogView` nuevo con ese perfil, y el selector vuelve a pedir la lista al cambiar de perfil. `input::reset` olvida diálogos y orígenes de foco al cambiar de raíz. El avatar bloquea el cambio mientras el motor de torrents arranca o se apaga. Si está activo, se espera a que el panel complete el apagado antes de volver al selector (CA-07.5). Al salir del catálogo se detiene la reproducción.
- Sin perfiles solo se puede crear el primero, con un campo de nombre y nada más (CA-23.1, CA-23.3), y al crearlo se entra directo al catálogo. Con perfiles, «Añadir perfil» abre un diálogo y el perfil nuevo solo se lista. El selector se desplaza verticalmente para alcanzar «Editar perfiles» cuando hay varias filas. Al editar, «Guardar» queda debajo del centro del campo de nombre y recibe el foco con Abajo. Eliminar abre una confirmación encima, con «Cancelar» como foco de partida, y borra con el caso de uso. Si era el último, vuelve a pedir el primero.
- El avatar es un círculo sólido con la inicial en mayúscula. El tono sale del id del perfil entre seis, todos con contraste de 4,5:1 con el texto (`theme::avatar`, probado). Sin imágenes. El resaltado del ratón sobre un avatar es un borde y no el gris de `theme::hover`, para que no pierda su color. El foco usa el anillo sólido de HU-11 (CA-23.8).
- Los diálogos llevan un velo plano y uniforme (`theme::scrim`, `#111315` al 85 %) detrás: no es un degradado y no afecta al resto de las superficies (AD-38).
- Los errores de nombre vacío, largo o repetido salen bajo el campo con el mensaje del caso de uso, y se quitan al seguir escribiendo.
- El campo de texto es el mínimo que ya tenía el panel de addons (`addons_panel::edit_text`: teclas, retroceso y pegar, sin cursor ni selección). HU-28 lo reemplaza por el campo reutilizable.
- Las llamadas a `ManageProfiles` se hacen en el hilo de la interfaz: el almacén es SQLite local y responde en microsegundos (`shortcut` en el código).
- El avatar de arriba a la derecha vuelve al selector (CA-23.5). Desde HU-09 lo pinta `shell::avatar` (AD-61).

**Consecuencias.** Si el almacén local no abre, el selector muestra el error y ofrece «Reintentar». La raíz reabre SQLite en segundo plano y recupera los servicios de perfiles, addons y fuentes con la misma conexión.

**Estado** Cerrada tras aplicar la revisión cruzada. La observación de los criterios de HU-23 en pantalla queda para el cierre de la fase B.

Codex aplicó las correcciones de la revisión por la cuota disponible de Claude, implementador original.

## AD-54: Géneros, paginación y destacado de TMDB

**Fecha** 2026-12-21.

**Decisión.** Catálogo solicita los géneros localizados de cada tipo a TMDB y una página de descubrimiento por llamada, con orden de popularidad descendente y filtro opcional por identificador de género. La ficha de cada resultado hace referencia al primer género declarado, cuyo nombre se obtiene de la lista ya cargada. Si falta el género, el campo queda ausente. La continuación usa el total de páginas del proveedor y el límite de 500 de TMDB. Se conserva aunque AD-17 deje la página vacía. [Películas](https://developer.themoviedb.org/reference/discover-movie), [series](https://developer.themoviedb.org/reference/discover-tv), [límite de páginas](https://developer.themoviedb.org/docs/errors).

Inicio reutiliza las dos listas de populares de AD-16. El destacado es la primera película de su fila que cumple AD-17 y tiene año, para que pueda abrir directamente la elección de fuentes. Si ninguna cumple, el destacado queda ausente. Las llamadas reutilizan el cliente, su tiempo de espera, el límite de tamaño y los reintentos con backoff para fallos transitorios, incluido HTTP 429. [Límites de uso de TMDB](https://developer.themoviedb.org/docs/rate-limiting).

**Estado** Implementada en B5. Revisión ponytail aplicada por Claude (2026-12-21).

## AD-55: Favoritos y pendientes por perfil

**Decisión.** `ManageLibrary` recibe el perfil y la lista en cada operación. La migración 004 crea `library_entries` con borrado en cascada desde `profiles` (AD-49). La combinación de perfil, lista, tipo de título e ID de TMDB es única. El ID de TMDB se guarda como texto decimal para conservar todo el rango de `u64`.

Cada lista se lee en orden de alta de su fila. Repetir el alta conserva la fila original y quitar y volver a añadir coloca el título al final. La tarjeta guarda el nombre y la referencia opcional al póster, de modo que se puede listar localmente sin pedir de nuevo los metadatos del título.

La raíz de la ventana asocia el servicio de B7 al perfil elegido y lo retira al volver al selector. El panel «Agregar a» presenta una lista de destinos con su pertenencia y actualiza el marcado tras guardar. Así, HU-26 puede incorporar sus destinos al mismo panel. Mi biblioteca lee la lista al abrir la pestaña y la actualiza al quitar un título o volver de su ficha. Las bajas se aplican al pulsar «Quitar» o desmarcar. Un título puede volver a añadirse desde su ficha.

**Estado** Implementada en B7. Revisión ponytail aplicada por Claude (2026-12-21).

## AD-56: Progreso e historial por perfil

**Decisión.** La migración 005 crea una fila por perfil, tipo e ID de TMDB, temporada y episodio. Reutiliza los datos de tarjeta de B7, guarda el ID como texto decimal y borra en cascada al eliminar el perfil (AD-49 y AD-55). La temporada y el episodio pueden estar ausentes. El índice distingue la ausencia de la temporada 0 de especiales.

`ManageProgress` recibe la posición y la duración en segundos, como el puerto del reproductor, junto con la fecha de captura en milisegundos Unix. La actualización conserva una sola fila y descarta capturas anteriores a la guardada. La duración admite ausencia. El historial incluye las entradas con la marca `watched`, que se activa al guardar una posición del 90 % o más y no se desactiva (migración 007). «Continuar viendo» muestra las entradas cuya posición actual no alcanza el 90 %, así que un título visto y vuelto a ver a medias aparece en ambas listas con la posición nueva. Ambas listas se ordenan por fecha descendente y comparten la operación de eliminación. Los datos de reproducción guardados son la posición, la duración y la fecha.

**Estado** Implementada en B8. Revisión ponytail aplicada por Claude (2026-12-21): Codex no tiene cuota hasta las 11:02. Se añadió la marca pegajosa `watched`, con prueba de regresión 95/100 a 10/100.

**Integración en GPUI (HU-25, 2026-12-21).** El reproductor captura el perfil y la identidad del título al abrir la reproducción. Guarda el avance cada cinco segundos, al observar por primera vez el umbral de visto y al salir, antes de detener el medio. También guarda al liberar la vista o cerrar la aplicación. El guardado final termina en la misma llamada que sale del reproductor. Se reutiliza `chrono` del workspace para registrar la hora Unix y mostrar la fecha local.

Mi biblioteca tiene Resumen e Historial. Resumen usa una fila reutilizable con tarjetas de texto sobre fondo sólido para permitir que Inicio la monte en HU-15. Favoritos, Pendientes y Colecciones se incorporan cuando tengan contenido funcional. Quitar requiere confirmación y borra el avance y visto de la entrada en las dos pestañas.

Continuar reconstruye la identidad del título o el episodio, consulta HU-17 y pide elegir fuente. El reproductor envía un único salto cuando el medio llega a `Playing` o `Paused`. Espera hasta que el reloj del medio esté a 5 s o menos del destino, con un máximo de 10 s. Si se sale antes de que el salto se refleje, conserva el avance guardado mientras la espera siga activa. «Ver de nuevo» comienza desde el inicio cuando la última posición alcanzó el 90 %. El guardado y la reanudación funcionan también desde la ficha actual de episodios.

**Estado de GPUI.** Implementada, con revisión cruzada aplicada.

**2026-12-21, texto del avance (encargo).** La fila dice «Quedan 45 min» o, sin duración, «Visto hasta 1 h 41 min», en lugar de «Continuar · 101:40».

## AD-57: Fichas de películas y series desde TMDB

**Decisión.** La ficha pide los créditos y las recomendaciones junto con el detalle de TMDB mediante `append_to_response`. Las secciones omitidas o nulas se convierten en `None` o listas vacías. La dirección de película se toma de los créditos de dirección de CA-16.2. Para una serie se conserva el número de temporadas informado por TMDB y, si hay duraciones de referencia, se toma la primera positiva. El selector y los episodios mantienen el orden y los nombres alternativos de AD-32. Las recomendaciones usan las tarjetas de AD-17. [Detalle con recursos anexos](https://developer.themoviedb.org/docs/append-to-response).

El fondo, los retratos del reparto y las miniaturas de episodios usan rutas de imagen validadas y los tamaños `w1280` (antes `w780`, AD-70), `w185` y `w300`, respectivamente. Las consultas reutilizan el tiempo de espera, el límite de tamaño y los reintentos del cliente de B5. [Rutas de imágenes en TMDB](https://developer.themoviedb.org/docs/image-basics), [detalle de temporada](https://developer.themoviedb.org/reference/tv-season-details).

**Estado** Implementada en B6. Revisión ponytail aplicada por Claude (2026-12-21).

## AD-58: Colecciones por perfil

**Decisión.** `ManageCollections` recibe el perfil en cada operación. Los nombres siguen la validación de los perfiles de AD-49 y son únicos dentro del perfil según la colación Unicode `PROFILE_NAME`. Si se actualiza la colación, se ejecuta también `REINDEX collections`.

La migración 006 crea `collections` y `collection_titles`. Borrar el perfil borra sus colecciones y borrar una colección borra sus títulos. Favoritos y Pendientes conservan sus propias filas (AD-55). La tarjeta y la clave de título se reutilizan de B7. Las colecciones se listan en orden de creación con su recuento. Los títulos conservan el orden de alta para que el primero determine la portada. Repetir un alta conserva la tarjeta original.

El nombre y el recuento se dibujan debajo de la portada, así que el texto no necesita velo. «Agregar a» crea la colección vacía y muestra su casilla para que la incorporación del título sea explícita. Los diálogos de nombre reutilizan el campo de HU-28.

**Estado.** B9 cerrada con revisión ponytail aplicada. La interfaz de HU-26 está implementada (2026-12-21) y cerrada tras la revisión cruzada, que aplicó Claude en lugar de Codex por cuota: el doble de la tienda rechaza nombres repetidos, hay pruebas de nombre repetido en ambos formularios y de teclado con 30 colecciones, y «Agregar a» muestra el nombre validado. Queda anotado, sin hacer, reemplazar las consultas por colección (portadas y marcado) por una consulta única, lo que exige ampliar el puerto `CollectionStore`.

## AD-59: Búsqueda de títulos en TMDB

**Decisión.** Todo pide la primera página de búsqueda múltiple y conserva las películas y series en el orden de TMDB. Películas y Series piden la primera página de su búsqueda específica. Los resultados reutilizan la conversión a `Title` de B5, con año y póster opcionales. Las solicitudes llevan el texto recortado y los parámetros del cliente. El puerto carece de acceso a datos de perfiles. [Búsqueda múltiple](https://developer.themoviedb.org/reference/search-multi), [películas](https://developer.themoviedb.org/reference/search-movie), [series](https://developer.themoviedb.org/reference/search-tv).

El caso de uso registra un identificador por consulta antes de ejecutar la petición en segundo plano. La pantalla aplica la respuesta solo si su identificador sigue vigente. Borrar el texto invalida la búsqueda anterior y evita otra llamada. Los fallos de conexión y el tiempo de espera agotado se informan por separado de los errores HTTP o de respuesta. Se reutilizan los límites y reintentos de B5.

**Estado.** Implementada en B10. Revisión ponytail aplicada por Claude (2026-12-21).

## AD-60: Diálogo de fuentes sobre la ficha

**Decisión.** HU-17 inicia la consulta al abrir «Elegir fuente» y crea un desplazamiento nuevo cada vez. La consulta conserva la medición, el paralelismo y los plazos de AD-25. Con cero addons, el resultado queda vacío aunque el título carezca de identificador de IMDb.

El panel de cristal de AD-38 conserva el foco dentro del diálogo. Durante la carga, «Cerrar» es la única acción del diálogo. Si llegan fuentes, el foco inicial pasa a la primera fila. Esc devuelve el foco a «Reproducir». Elegir un episodio abre sus fuentes directamente y cerrarlas devuelve el foco a la temporada. El reproductor conserva el retorno de AD-42.

El selector conserva la calidad, HDR, tamaño, semillas, origen e idiomas tal como los addons los declaran en el nombre o la descripción. Del protocolo también muestra el tamaño positivo de `behaviorHints.videoSize` y los idiomas de los subtítulos declarados. Para los torrents, la selección conserva el aviso de AD-34 como diálogo superior y la reproducción espera a que arranque el motor. Cerrar el selector cancela la selección pendiente.

**Estado.** Implementada en HU-17, pendiente de revisión cruzada.

## AD-61: Barra lateral compacta de HU-09 (destinos y pantallas existentes)

**Fecha** 2026-12-21.

**Decisión.**
- `shell/` reúne los seis destinos (Inicio, Buscar, Películas, Series, Biblioteca, Configuración), la barra y el avatar. El destino activo es un campo de `CatalogView`, que ya sabe cuándo se reproduce: al reproducir devuelve solo el reproductor, así que la barra no se pinta (CA-09.5). El selector de perfiles es otra raíz y no la incluye. Sin crate ni entidad nueva.
- La barra es la compacta de 64 px de `diseno.md`, flotante, en una píldora de superficie sólida. El activo lleva el relleno sólido del acento con el icono oscuro (CA-09.2); un fondo blanco como el del mockup taparía el anillo de foco, que usa el color del texto. Los iconos son SVG de Lucide (ISC) incrustados con `svg().data`, sin `AssetSource`, y el nombre accesible es un tooltip con la etiqueta. GPUI no ofrece API de accesibilidad.
- Los destinos sin pantalla muestran su nombre y «Esta sección aún no tiene pantalla.». Inicio muestra las dos listas y el panel de addons de hoy; Películas y Series, su lista. Buscar, Biblioteca y Configuración quedan vacíos hasta HU-22, HU-24 a HU-26 y HU-27. El panel de torrents sigue en la cabecera (C-3 de HU-27).
- Elegir un destino con una ficha abierta la cierra y deja el foco en el elemento de la barra (`input::forget_screen` descarta su origen). Volver desde una ficha usa el retorno de HU-11 y regresa a la misma fila (CA-09.6): no hay pila nueva.
- Sin destino elegido por el catálogo, el foco de partida cae en el primer elemento pintado, que ahora es la barra.

**Consecuencias.** Quedan fuera la barra expandida de 208 px, la marca lateral del activo y la ubicación bajo el logotipo del mockup (la barra va centrada en vertical), porque ninguna historia las exige. HU-10 reemplaza la barra por la superior en televisión.

**Estado.** Implementada en HU-09, pendiente de revisión cruzada.

**2026-12-21, petición del usuario (mockup 01).** El destino activo pasa de relleno de acento a relleno marfil con icono oscuro. La objeción anterior (un relleno claro taparía el anillo de foco) se resuelve con el aire de 5 px alrededor del círculo: el anillo se pinta fuera de él. La barra crece (círculos de 46 px, iconos de 26 px) y es de cristal (`video_glass`), porque en Inicio flota sobre la foto del destacado.

## AD-62: Configuración por secciones de HU-27

**Fecha** 2026-12-21.

**Decisión.**
- `settings/mod.rs` pinta el menú (General, Perfiles, Addons, Privacidad, Acerca de) y la sección elegida. La sección es un campo de `CatalogView`, que dura la sesión, y por eso se conserva al volver (CA-27.7). Se recorre con los mismos `Spot` que la barra: teclado, ratón y mando.
- **C-3 aplicada por defecto, aprobada por el usuario el 2026-12-24.** Privacidad aloja el control del motor de torrents y su aviso (CA-27.5, CA-07.1 a CA-07.5 intactos: arranca apagado y pide consentimiento). La cabecera lo conserva fuera de Privacidad porque el aviso de las fuentes (AD-34) lo necesita pintado; con Privacidad a la vista la cabecera lo cede, para no duplicar el control.
- **C-2 en Acerca de aplicada por defecto, aprobada por el usuario el 2026-12-24** (aprobada el 2026-12-21 en AD-39 «pendiente de interfaz»). Acerca de muestra «Metadatos e imágenes: TMDB» y el aviso obligatorio, y tres apartados (Términos de uso, Retiro de contenido, Contacto) con texto provisional marcado «Pendiente» (AGENTS.md §6: antes de cualquier distribución pública).
- **Sin logotipo de TMDB.** La FAQ de TMDB exige uno de sus logotipos aprobados, pero la página de recursos (`themoviedb.org/about/logos-attribution`) respondió 403 y no se pudo leer su licencia. Hasta confirmarla no se descarga ni se incluye ningún recurso; queda el texto. Pendiente: el usuario aprueba la licencia o aporta el recurso.
- **Contradicciones, registradas y seguidas sin esperar:** CA-27.2 prohíbe una sección sin control, pero CA-27.1 y la petición piden General; General muestra «Aún no hay ajustes en esta sección.» hasta que HU-10 añada el selector de modo. CA-27.6 dice que Acerca de no se implementa sin aprobación; la aprobación de TMDB de AD-39 y la petición del usuario la cubren, y los apartados legales son provisionales.
- **2026-12-21, C-3 aprobada por el usuario; reemplaza el primer punto sobre la cabecera.** La cabecera ya no pinta el control en ninguna pantalla. `TorrentPanel::control` (estado, Activar y Apagar) solo lo llama Privacidad, y el `render` del panel es únicamente el aviso, superpuesto con velo y montado una vez en la raíz de `CatalogView`, que observa el panel. Así el consentimiento aparece sobre una ficha o una fuente sin el control pintado.
- Perfiles lleva a la gestión de HU-23 con «Cambiar de perfil» (el mismo cierre ordenado del motor que el avatar). Addons reutiliza el panel actual hasta HU-28.

- **Excepción explícita a CA-27.2 (revisión cruzada, 2026-12-21).** «Acerca de» no tiene controles: es la página informativa que aloja la atribución de TMDB y los apartados legales provisionales. Se conserva, porque AD-39 aprobó la atribución en la aplicación y AGENTS.md §6 exige los términos antes de distribuir. Es la única sección exenta; Perfiles, Addons, Privacidad y General conservan al menos un control. Si el usuario retira la aprobación, se quita la sección, no se le inventa un control.

**Estado.** Implementada en HU-27 y revisada: la excepción de «Acerca de» queda registrada.

## AD-64: Addons con aviso previo y campo de texto de HU-28

**Fecha** 2026-12-21.

**Decisión.**
- `widgets/text_field.rs` es el campo de texto único: una entidad con cursor, selección (Mayús, Ctrl+A y ratón), copiar, cortar, pegar en una línea y entrada del sistema por `EntityInputHandler` (IME). Sustituye al campo mínimo de `addons_panel::edit_text` y al del nombre de perfil de HU-23, que ahora usa el mismo. Mueve y borra por grafema (`unicode-segmentation`, ver más abajo).
- `settings/addons.rs` reemplaza a `addons_panel.rs`: campo con ejemplo `https://ejemplo.invalid/manifest.json`, aviso «Antes de instalar» con la casilla «Entiendo los riesgos», Cancelar e Instalar, y «Addons instalados». Instalar no se pinta como botón activo ni es alcanzable hasta marcar la casilla y escribir una dirección. Un error conserva la dirección, el borde del campo pasa a error y la casilla sigue marcada. Quitar pide confirmación en un diálogo cuyo foco de partida es Cancelar.
- **El panel ya no está en Inicio.** Addons se gestiona solo en Configuración, Addons. Los avisos de HU-11 (diálogo `addons`) ahora son la confirmación de quitar.
- **Contradicción resuelta con B11.** HU-28 se planificó sin backend. La ampliación aprobada toma la versión, los nombres de los recursos y los tipos globales del manifiesto validado por `stremio-core`. La migración 008 añade esos campos y conserva las filas y su orden. Los recursos y tipos se guardan como listas JSON con `serde_json` del workspace. La lista omite los campos vacíos y volver a instalar la misma dirección los actualiza en su fila.
- `addons_panel.rs` se borró con la revisión cruzada: `player/` (HU-19) importa los botones de `widgets/button.rs`.
- CA-28.10, mando y teclado: operables con las mismas acciones que el mando (flechas y Activar), probado con ellas; el teclado en pantalla de televisión llega con HU-22 y por eso el pie «en televisión se escribe con el teclado en pantalla» queda `blocked`.
- Corrección durante la observación: pulsar en un campo vacío colocaba el cursor dentro del marcador de posición y escribir abortaba la aplicación. La línea de mouse solo se usa si corresponde al texto actual; prueba de regresión `clicking_the_empty_field_does_not_land_inside_the_placeholder`.

- **Revisión cruzada (2026-12-21).** Una edición ordinaria cierra la composición (`marked`): Ctrl+A y Cortar con IME activo dejaba un rango fuera del texto. El pegado y la composición comparten una regla: se recorta a 4096 caracteres antes de normalizar y cada salto de línea, CRLF incluido, pasa a un espacio. Pruebas de regresión `an_edit_ends_the_composition_so_no_range_is_left_outside_the_text` y `paste_and_composition_share_the_one_line_rule_and_the_size_limit`.
- **Dependencia nueva: `unicode-segmentation` 1.** Sin ella, `ñ` descompuesta, `🙂` y `👩‍💻` (varios puntos de código) pedirían varios pasos para moverse o borrarse, y los límites por carácter son un error de usabilidad del campo de texto libre (prueba `moves_and_deletes_by_grapheme`). Ya estaba en `Cargo.lock` en la versión 1.14.0 como dependencia de `gpui`, así que no suma código nuevo al binario; solo pasa a ser directa de `ui-gpui`. Mantenimiento activo (crate de la organización `unicode-rs`), licencia MIT o Apache-2.0 (AD-35: no limita).

**Estado.** Cerrada en HU-28 con la ampliación B11 y la revisión cruzada aplicada. `blocked`: composición con un IME nativo real (solo se probó el contrato de `EntityInputHandler`). La observación de los campos en la aplicación se registra en CA-28.11.

## AD-63: Modo televisión y selector de modo de HU-10

**Fecha** 2026-12-21.

**Decisión.**
- `CatalogView` lee el modo con `ManageSettings` (AD-52) al abrirse, así que cada perfil que entra lo recupera, y lo cambia sin reiniciar: guarda y repinta en el mismo gesto. Si no se puede guardar, rige durante la sesión y se registra una advertencia. `ManageSettings` llega por `StoreServices`.
- Selector en Configuración, General (`settings/general.rs`): dos tarjetas con una maqueta de la disposición (columna lateral o barra arriba), la activa con relleno de selección, borde de acento y la palabra «Activo». Se alcanza con teclado, ratón y mando como el resto.
- Barra superior (`shell/topbar.rs`): Inicio, Películas, Series, Mi lista (la Biblioteca), Buscar y el avatar, con el nombre en texto. Sustituye a la lateral y comparte con ella las mismas claves de foco y las mismas pantallas, por eso CA-10.6 se cumple sin duplicar nada.
- Escala de televisión: un solo factor (`theme::scale`, 1,25) sobre el rem de la ventana. Todo lo medido en rem (texto, márgenes, controles) crece a la vez; no hay tokens duplicados. El avatar pasó de 40 px a `size_10` (2,5 rem), idéntico en escritorio.
- **C-6 aplicada por defecto, aprobada por el usuario el 2026-12-24.** Solo elección manual; el cambio automático por dispositivo no se implementa (falta criterio de detección, RF-23).
- **C-4 aplicada por defecto, aprobada por el usuario el 2026-12-24.** En televisión el avatar abre Configuración, porque sin ese acceso la persona no podría volver a Escritorio. El cambio de perfil se alcanza desde Configuración, Perfiles. En escritorio el avatar sigue abriendo el selector de perfiles (CA-23.5).
- **Contradicción, registrada y seguida sin esperar:** CA-09.4 y CA-23.5 dicen que el avatar abre el cambio de perfil; CA-10.4 (propuesta C-4) lo manda a Configuración en televisión. Se prefiere C-4 solo en ese modo.
- **No implementado:** el escalado de objetivos de foco por pantalla fuera del rem (medidas en px de pantallas existentes) y el margen seguro del 5 % de diseno.md; llegan con la revisión de las 12 pantallas de la fase Z. CA-10.3 espera a HU-22.

- **Revisión cruzada (2026-12-21).** Prueba `enter_switches_the_mode_in_both_directions_and_keeps_the_focus` (`settings/general.rs`). El contenedor lateral vacío en televisión vive en `catalog.rs`: queda anotado en el plan para HU-21.

**Estado.** Cerrada en HU-10. `blocked`: mando físico (CA-10.3 espera a HU-22).

**2026-12-21, destino activo (encargo).** En la barra superior va en marfil, como en la lateral, con aire alrededor para el anillo de foco.

## AD-65: Catálogo de Películas y Series y tarjeta de póster de HU-21

**Fecha** 2026-12-21.

**Decisión.**
- **Dónde vive.** La rejilla está en `screens/catalog/browse.rs`, módulo hijo de `catalog.rs` (el plan decía `catalog.rs`): así toca los campos privados de `CatalogView` sin abrirlos y el archivo principal no crece. La tarjeta es `widgets/poster_card.rs` (`poster_card`, `Card`, `WIDTH`, `HEIGHT` en rem), reutilizable por HU-16 y HU-15.
- **Servicio.** `Services.discover` (`DiscoverCatalog` sobre el mismo `TmdbClient`) entrega géneros y páginas por género, ordenadas por popularidad (CA-21.3). Las imágenes siguen siendo las de AD-54: w342, 2 MiB y 10 s de tiempo de espera.
- **Ventana de filas propia, no `uniform_list`.** `uniform_list` solo pinta lo visible y no permite una fila de más para la navegación con flechas. Cada fila es un hijo del contenedor de desplazamiento (el índice del hijo es el de la fila, que es lo que pide `Spot::in_list`); se pintan las filas visibles, una más a cada lado y la del foco, y las demás son huecos de altura fija. `measure()` es una función pura con prueba propia.
- **Límites de memoria y red.** Como máximo 6 descargas de póster a la vez y 120 pósters decodificados; al pasar de 120 se libera el más antiguo (`Arc<Image>::remove_asset`). Un póster que falla no se vuelve a pedir mientras siga cargado el título. Se piden solo los pósters de la ventana. Se cargan 2 filas antes del final (`PREFETCH`) y nunca dos veces la misma página (`generation` descarta respuestas de otro género).
- **Orientación del foco.** `nav::next` prefiere lo que está enfrente (vecino que solapa en el eje cruzado) sobre uno en diagonal, y `Nav::neighbour` prefiere un vecino de la misma lista con desplazamiento. Sin eso, Abajo desde una tarjeta saltaba a la barra lateral y Arriba desde la primera fila visible saltaba a los chips. La misma lista se detecta comparando `ScrollHandle::bounds()`; es un atajo marcado con `shortcut:` en el código.
- **Repintado.** `window.refresh()` se ignora mientras se pinta; la sonda de la rejilla usa `request_animation_frame()` cuando cambia la ventana.
- **Sinopsis (C-1, revertida el 2026-12-21 por decisión del usuario, ver AD-39).** La tarjeta ya no superpone la sinopsis: se quitaron el velo, `theme::poster_veil` y su prueba. Con el foco o el puntero encima solo cambia el realce (anillo y fondo `theme::hover`). Los dos primeros «límites conocidos» y las capturas de abajo describen el diseño anterior.
- **Chips.** El género activo lleva «✓» además del relleno (no solo color). «Todo» quita el filtro.
- **Estados.** Cargando, vacío (con «Ver todo»), error con «Reintentar» y sin conexión («Sin conexión con TMDB. Revisa tu red e inténtalo de nuevo.», para `MetadataError::Unavailable`). La aplicación sigue operativa en todos. El registro anota solo el tipo y el número de títulos, sin direcciones ni datos personales.
- **No se muestran** «Filtros» ni otros órdenes (CA-21.3). Inicio conserva sus dos listas hasta HU-15; se quitó `Destination::has_screen`, que ya no se usa.

**Límites conocidos (aceptados).**
- Un póster liberado de la rejilla se vuelve a descargar al volver a verlo. Los de Inicio no se liberan (se cargan fuera de la rejilla, como antes). Sus fotos de fondo sí: ver AD-68.
- En televisión, el contenedor lateral vacío que dejó HU-10 sigue en `catalog.rs`, anotado para la revisión de la fase Z.

**Evidencia (Windows, versión release, TMDB real, ventana de 1100 por 760).**
- Memoria: Inicio, unos 407 a 420 MB. Película, primera página, unos 420 MB. Al recorrer 800 pasos de rueda (unos 1 044 títulos en 56 páginas) sube a unos 507 MB hacia el paso 120 y se queda entre 507 y 514 MB (unos 90 MB sobre Inicio), con una deriva de unos 7 MB en los 680 pasos siguientes.
- Conexiones TCP establecidas: 29 en Inicio, 30 o 31 en la primera página y **31 de pico** durante todo el recorrido; bajan a 6 o 9 en reposo.
- Capturas con los pósters pixelados (neutralidad, regla 6): `evidencia/hu21-01-peliculas-sinopsis-al-pasar-el-raton.png` y `evidencia/hu21-02-genero-activo-sinopsis-al-enfocar.png`.
- Comparación con el mockup 07: encabezado, chips con flechas ‹ ›, rejilla de cinco columnas y pie «año · género» coinciden. Difieren la ausencia del botón «Filtros» y del orden (CA-21.3) y el ancho sobrante a la derecha, vacío.

**Revisión cruzada (2026-12-21).** Cupo de pósters sobre las URL aún no pedidas (un póster fallido ya no bloquea el séptimo); los pósters fallidos ocupan lugar en el tope de 120 y al salir pueden pedirse de nuevo; «Reintentar» también en el pie cuando falla una página posterior a la primera; títulos deduplicados por ID al incorporar cada página; `generation` se sustituye por la página en vuelo por (género, página): una respuesta se acepta si sigue siendo la esperada, así Acción, Drama, Acción comparte la petición; las imágenes del catálogo se liberan al cerrar la vista o cambiar de perfil; `input::is_focused` consulta el foco por clave y se quitó el alias de prueba.

**Estado.** Implementada y revisada. `blocked`: mando físico y modo televisión observados en pantalla.

## AD-66: Pantalla de búsqueda y teclado en pantalla de HU-22

**Fecha** 2026-12-21.

**Decisión.**
- **Dónde vive.** `screens/search.rs` guarda el estado (`Search`, un campo de `CatalogView`, como `Library`) y pinta la pantalla; `widgets/osk.rs` es el teclado, sin lógica de búsqueda. El texto, el filtro y los resultados viven en `CatalogView`, así que sobreviven a abrir una ficha y a cambiar de destino (CA-22.7). La búsqueda usa `SearchTitles` de B10 (AD-59): `Services.search` lleva el `SearchProvider` (el mismo `TmdbClient`).
- **Una sola petición por consulta.** El campo se observa y, tras 300 ms sin cambios, se lanza la consulta recortada. Un texto que no cambia la consulta recortada no pide nada, y vaciar el campo invalida la anterior y no llama a la red. Cambiar de chip busca al instante. La respuesta vigente la decide `SearchTitles::accept`; la red no se cancela, como dice AD-59.
- **Teclado en pantalla.** Letras de la A a la Z y la Ñ, «123» (cambia a 1 a 0 y la tecla pasa a «ABC»), Espacio y Borrar. Cada tecla es un elemento enfocable (`osk/<tecla>`), así que flechas, ratón y mando la recorren con la misma navegación. Escribe en minúsculas, en el cursor del campo (`TextField::insert` y `backspace`, que respetan la selección y el grafema). Está siempre visible, en escritorio y en televisión: la historia permite ocultarlo en escritorio y no se añadió el interruptor. Sustituido por [AD-98](#ad-98-filtros-en-marfil-y-teclado-en-pantalla-solo-con-mando-en-escritorio) en Escritorio.
- **Foco.** Al elegir Buscar, `input::focus_initial` pide el foco de partida y el campo es el elemento inicial (CA-22.1). Esto cambia la prueba de la barra superior, que esperaba el foco en la barra. «✕» vacía el campo y le devuelve el foco.
- **Resultados.** La tarjeta de HU-21 con «año · Película» o «año · Serie», en una rejilla que se ajusta al ancho con su propio desplazamiento. Los pósters pasan por el mismo cupo de descargas que el catálogo (`fetch_posters`).
- **Estados.** Vacío («Escribe el nombre…»), «Buscando…», sin resultados con el texto buscado, y error con «Reintentar» (sin conexión o respuesta inválida). La barra sigue operativa en todos.
- **Se quitó** `shell::empty_state`: con Buscar ya no queda destino sin pantalla.
- **Identificador de los chips.** El identificador de elemento de los chips es `search-chip-<clave>`: con `movies` y `series` a secas chocaba con los de la barra lateral y el clic del chip no llegaba.

**No incluido.** Chip Personas (HU-31), búsquedas recientes del mockup 08, atajo Ctrl+K (ninguna historia lo pide), paginación de resultados (solo la primera página, AD-59).

**Evidencia (Windows, TMDB real, ventana de 1100 por 760 y 1500 por 840).** `evidencia/hu22-01-escritorio-acentos.png` (escritorio, «acción» con teclado físico) y `evidencia/hu22-02-television-teclado-en-pantalla.png` (televisión, «mar» con el teclado en pantalla y ratón), con los pósters pixelados (neutralidad, regla 6). El pegado de « órbita » llegó recortado a TMDB.

**2026-12-21, después (revisión de Codex).** Editar el texto invalida en el acto la petición en vuelo y quita los resultados anteriores («Buscando…»): antes, la respuesta de la consulta vieja se aceptaba durante la pausa de 300 ms y se podía abrir un título equivocado.

**Estado.** Implementada, pendiente de revisión cruzada. `blocked`: mando físico.

## AD-67: Ficha de película de HU-16

**Fecha** 2026-12-21

**Contexto.** HU-16 sustituye la presentación de `movie_view.rs` por `screens/movie.rs` (AD-57 aporta fondo, géneros, duración, dirección, reparto y recomendaciones; AD-38, el velo; AD-65, la tarjeta).

**Decisión.**
- La lógica de reproducción, fuentes, «+» y progreso se queda en `MovieView`; `screens/movie.rs` solo pinta y carga la ficha de TMDB (`Detail`). Un fallo de TMDB deja la ficha básica (nombre, año, sinopsis, botones).
- El texto va sobre un velo uniforme local (`theme::backdrop_veil`, `#111315` al 90 %) en tres paneles (datos, reparto, «Más como esta»); el resto de la foto queda a la vista. Una prueba calcula el contraste sobre los píxeles del velo con una foto blanca (peor caso): el texto principal y el secundario superan 4,5:1 (CA-14.3). Sin degradados ni halos.
- Las secciones opcionales (duración, géneros, dirección, reparto, «Más como esta») no se pintan si TMDB no las da, y no queda un título sin contenido.
- Elegir un título de «Más como esta» apila la ficha actual en `CatalogView::trail`; Volver o Esc desapila y `input::close_screen` devuelve el foco a la tarjeta elegida.
- Se conserva `from_library` (y `Watch::from_progress`): las pruebas de HU-25 exigen que cerrar fuentes o reproductor tras reanudar vuelva directo a Mi biblioteca. Simplificarlos cambiaría ese comportamiento; queda como deuda de HU-25 hasta decidirlo.

**Sustituido en parte por AD-70** (presentación, retratos y capturas).

## AD-68: Inicio de HU-15

- **Dónde vive.** `screens/home.rs`, módulo hijo de `catalog.rs` (toca los campos privados de `CatalogView`, como `browse.rs`). Sustituye las dos columnas de Inicio, que se eliminan.
- **Destacados.** `BrowseCatalog::load_home` devuelve ahora hasta cinco películas con año (`Home.featured: Vec<Title>`), para tener indicadores (CA-15.3). Se cambian con clic, flechas o mando sobre los indicadores y Enter; no hay rotación automática.
- **Reproducir** abre la ficha con el diálogo de fuentes (`open_from_library`, de modo que cerrarlo vuelve a Inicio). «Más información» abre la ficha.
- **Continuar viendo** reutiliza `widgets::continue_row` con su propia lista y desplazamiento en `Library`, que se recarga al entrar en Inicio y al cerrar una ficha. Es local: también se ve sin conexión.
- **Sin conexión** muestra el mensaje y «Reintentar» (vuelve a pedir `load_home`); la barra y el resto siguen funcionando.
- **Crédito de TMDB.** Se conserva el pie común de la ventana (texto y aviso de TMDB); el logotipo aprobado en AD-39 sigue pendiente.
- **Teclado y mando** desplazan la página (AD-69).

**2026-12-21, portada a sangre completa (petición del usuario, mockup 01).**

- La foto de fondo del destacado (`w1280`, mismo límite de tamaño, espera y reintentos) ocupa todo el ancho de la ventana, detrás de la barra lateral y de la cabecera, sin caja alrededor del texto. Encima: título grande, «año · duración · género» con lo que haya, sinopsis de hasta tres líneas, Reproducir y «Más información» (la píldora de cristal en lugar del «+» del mockup).
- Los indicadores son puntos abajo a la derecha, con el activo alargado en marfil. El inactivo llega a 3:1 sobre la portada velada (prueba en `theme`).
- «Continuar viendo» usa tarjetas apaisadas con la foto del título y la barra de progreso encima. La foto se pide para las 8 primeras entradas; el resto muestra su nombre.
- La cabecera (marca y avatar; en televisión, además, la barra superior) flota sobre la foto y sube con la página. Las demás pantallas conservan su disposición.
- El crédito de TMDB va al final del contenido de Inicio, no como pie fijo. Sustituye al punto «Crédito de TMDB» de arriba; el logotipo sigue pendiente.
- Las flechas ‹ › de las filas van superpuestas a los extremos, visibles mientras se pueda mover en su sentido (CA-12.2), y no desplazan los pósteres respecto al título.
- En Inicio la barra lateral se centra en la portada y bajo la marca, no en la ventana (AD-61); en ventanas bajas puede pasar de su borde.

**2026-12-21, después.** El velo uniforme de la portada pasa a ser el oscurecido funcional de AD-70 (`theme::photo_shade`); lo que sigue sobre el velo queda superado.

**2026-12-21, memoria (revisión de Codex).** Inicio solo conserva las fotos de fondo de los destacados y de las ocho primeras entradas de «Continuar viendo». La que sale suelta los bytes, el tono, la imagen decodificada y su textura, y se vuelve a pedir si regresa.

**Contradicciones con lo registrado.** El velo (`theme::photo_veil`, el de AD-70) cubre toda la foto, cuando CA-14.3 y `diseno.md` (pantalla 1) piden limitarlo al área del texto; manda la petición del usuario y AD-38 se cumple (un solo color y opacidad, sin degradados). Sin degradado, la portada termina en un borde recto, a diferencia del mockup.

**Diferencias con el mockup 01.** Título en la familia del sistema, sin logotipo de la marca ni foto de perfil, y tarjetas de «Continuar viendo» con nombre y «Quitar» debajo.

Capturas con TMDB real y el arte pixelado: portada a 1920 (`hu15-03-inicio-portada-1920.png`), filas (`hu15-04-filas-1920.png`) y ventana de 1100 por 760 (`hu15-05-inicio-1100.png`).

## AD-69: El foco por teclado y mando desplaza la página

**Fecha** 2026-12-21

**Contexto.** En la ficha y en Inicio el foco podía quedar fuera de la ventana: `Spot` solo admite una lista y la página vertical lleva dentro filas horizontales (CA-11.2). Era el límite conocido de AD-67 y el pendiente de AD-68.

**Decisión.**
- El contenedor vertical se marca con `input::page`; todo lo que se pinta dentro lo desplaza al recibir el foco, sin que filas ni tarjetas cambien.
- El desplazamiento se calcula con el rectángulo del elemento, no con el índice de la sección: lo mínimo para verlo con 3 rem de margen (el título de su sección) y, si cabe sin desplazar, la página vuelve arriba.
- En vertical se busca vecino primero en la lista, luego en la página. Sin vecino, la página avanza el 80 % (así se llega a lo que no toma el foco, como el reparto). Por abajo no se sale de la página; por arriba, solo estando arriba del todo.
- En horizontal, fuera de la propia fila no se salta a algo que no se ve, incluido lo que quedó fuera de la ventana, como la cabecera que sube con la página.

**Consecuencias.** `home.rs` y `catalog.rs` reciben el cambio mínimo (un `ScrollHandle` y `input::page`).

## AD-70: Fichas con la foto a sangre completa

**Fecha** 2026-12-21

**Contexto.** El usuario probó la app y pidió fichas a la altura de los mockups 02 y 06: foto a sangre completa y texto directamente sobre ella, sin cajas grises.

**Decisión.**
- La foto de fondo cubre toda la ventana, bajo la cabecera y la barra lateral (`CatalogView` la pinta detrás de todo), con un único velo negro uniforme (`theme::photo_veil`, `#000000` al 56 %). Es la opacidad mínima con la que `text()` llega a 4,5:1 si la foto es blanca; la prueba falla con un paso menos. Sin degradados ni halos (AD-38).
- Sobre la foto solo va `text()`: el texto secundario exigiría un velo del 70 %. La jerarquía la dan el tamaño y el peso. Las tarjetas de «Más como esta» usan `poster_card_over_photo`: en el resto de pantallas su año sigue en texto secundario.
- Reparto con retratos circulares de TMDB (`w185`) o la inicial, hasta 6 personas. La foto de fondo pasa a `w1280`. `poster()` acepta ahora `w185` y `w300`: antes rechazaba las miniaturas de episodio y por eso nunca se veían.
- Reproducir es el botón principal compartido y «+» el circular de cristal; «← Volver» va sin caja.
- Las fichas no repiten la atribución a TMDB al pie (CA-16.7); sigue en el resto de pantallas.

**Contradicciones con lo registrado.** El velo cubre toda la foto, cuando CA-14.3 pide limitarlo al área que rodea el texto, y sustituye los tres paneles de AD-67, que además decía «sin retratos» y hasta 8 personas. Manda la petición del usuario (regla de AGENTS.md); queda pendiente de su aprobación.

**Diferencias con el mockup 02.** Sin «Ver tráiler» ni 4K/HDR (C-5). El título usa la familia del sistema (diseno.md), sin serifa ni espaciado. «Más como esta» usa la tarjeta de póster compartida (AD-65), no tarjetas apaisadas.

**2026-12-21, oscurecido funcional (petición del usuario; corrige AD-38 y resuelve lo pendiente de este registro).**

- `theme::photo_shade` es el único constructor, usado por Inicio, película y serie: una capa densa a la izquierda, plana hasta donde acaba la columna de texto y que se aclara después, y otra abajo que funde la foto con la página. Arriba a la derecha la foto queda limpia. Sustituye a `theme::photo_veil`, el velo uniforme.
- La opacidad bajo el texto es del 72 %: con una foto blanca el texto pasa de 4,5:1. La columna de texto acaba a 48 rem del margen y nunca pasa del 60 % del ancho. Hay pruebas del color y de la geometría a 1920 por 1080, 1100 por 760 y en televisión.
- La foto ya no es un fondo fijo de la ventana: es la banda superior de la página y sube con ella, igual que en Inicio. Así las filas van sobre el color de fondo y el texto nunca pasa por la parte limpia. La cabecera sube con la página, así que el contenido ya no se corta bajo ella.
- Pósteres y miniaturas se alinean con el título de su fila y tienen las esquinas redondeadas.
- El color de las capas y de la página ya no es fijo: sale de la foto (AD-38).

**2026-12-21, sinopsis y títulos (encargo).** La sinopsis de la ficha ocupa como mucho cuatro líneas; si no cabe, acaba en «…» y «Leer más» la muestra entera. El destacado de Inicio suma el «+» de «Agregar a» (HU-24). Su título tiene un relleno inferior compensado, porque `line_clamp` recortaba los descendentes.

## AD-71: Ficha de serie: tarjetas de episodio, foco de partida y «Continuar»

**Fecha** 2026-12-21

**Decisión.**
- Los episodios son una fila de tarjetas apaisadas (miniatura de TMDB, ✓, avance, número, nombre y duración), en lugar de la lista con desplazamiento propio.
- Las pestañas son texto subrayado y la temporada se elige con un botón «Temporada N» que abre la lista en un diálogo (mockup 06). Con píldoras, una serie de 28 temporadas ocultaba los episodios.
- El foco de partida es el botón principal. Mientras no está, espera en «Volver» (`Spot::meanwhile`) y pasa a él al aparecer si la persona no lo movió. Sin episodio posible se queda en «Volver».
- «Continuar» parte del último episodio visto: a medias, ese; terminado, el siguiente, pasando a la temporada siguiente (nunca a los especiales). Con la serie terminada vuelve a «Reproducir». La ficha se abre en la temporada por la que se va. Antes, los terminados se ignoraban (amplía CA-20.6).

**2026-12-21, después (revisión de Codex; sustituye al límite conocido anterior).**
- «Continuar» y «Reproducir» solo eligen episodios que TMDB lista y que ya se emitieron. `Episode.aired` lo calcula `infra-meta` con `air_date` y la fecha UTC de hoy (`chrono`, que ya usaba el proyecto, ahora también en ese crate). Sin fecha, o con una mal formada, cuenta como no emitido. Sin ningún episodio posible no hay botón y el foco empieza en «Volver».
- La ficha se abre en la temporada del último visto y, si ya no queda nada después, carga la siguiente. Ya no se supone que empieza en el episodio 1. Lo mismo al volver del último episodio de una temporada.
- Con la serie terminada, o si lo que sigue aún no se emitió y es de otra temporada, «Reproducir» apunta a la primera temporada regular. Sin progreso, la ficha abre en la primera regular y no en los especiales.

**Diferencias con el mockup 06.** Sin «Ver tráiler»; el desplegable es un diálogo centrado y la fila conserva sus flechas de ratón (CA-12.2).

## AD-72: Reproducción que espera datos: lectura por adelantado, aviso de carga, GPU y 1080p

**Fecha** 2026-12-21

**Contexto.** El usuario vio torrents reales quedarse en un fotograma con el botón en «Pausar», y la imagen borrosa a pantalla completa. Se probó con medios sintéticos de `ffmpeg`, un sembrador local y Sintel (Creative Commons).

- **Observado.** Un torrent se lee por `vttvbox://`, que mpv no trata como red: leía 1,1 s por adelantado, así que cualquier pausa de datos dejaba la imagen quieta con el estado en «reproduciendo». Volvía sola al llegar datos.
- **Observado con dos sembradores.** Si el par que tiene la pieza en el punto de lectura deja de responder, la lectura se bloquea unos 10 u 11 s hasta que librqbit lo descarta. A mitad de reproducción, con la descarga muy por delante, no se notó.
- **No reproducido.** Un bloqueo permanente, ni la causa de que el enjambre del usuario dejara de entregar. El guardado de progreso cada 5 s (HU-18, HU-25) no se ejercitó en estas pruebas.

**Decisión.**

- `cache=yes`: mpv lee por adelantado también los torrents (hasta 150 MiB). Con un corte de 12 s a 33 Mbps y el búfer lleno no se perdió imagen.
- El puerto entrega `PlaybackInfo.buffering`; la vista dice «Cargando… N %» (o los segundos transcurridos al arrancar) y la banda no se oculta.
- Del torrent solo se abre un archivo con extensión de video; la lista de archivos se mira antes de descargar o crear nada. Si trae programas, `PlaybackInfo.warning` lo avisa y la reproducción espera en pausa. Desde AD-77 ya no espera: se avisa con una notificación breve.
- `hwdec=auto-copy-safe`: la GPU decodifica y copia el fotograma a memoria (compatible con el render por software); si no puede, mpv usa la CPU. Sustituye a `hwdec=no` de AD-24.
- El búfer sube de 960 × 540 a 1920 × 1080. **Contradice AD-42, que el usuario aprobó; lo confirmó el 2026-12-24 como respaldo (AD-154).** Se aplica porque el usuario ve la película borrosa y 1080p con GPU mantiene la entrega. Para revertirlo basta cambiar `FRAME_WIDTH` y `FRAME_HEIGHT`.

**Evidencia.** i5-10300H y GTX 1650 Ti, medios sintéticos servidos por HTTP, ejecuciones de unos 30 s en la ventana real. CPU en % de un núcleo, rango de una a cuatro ejecuciones por celda. La dispersión es grande (el equipo no estaba aislado), así que valen el orden de magnitud y no la cifra. Los fps cuentan fotogramas entregados a la vista, no presentados.

| Medio | 960 × 540, CPU (antes) | 960 × 540, GPU | 1920 × 1080, CPU | 1920 × 1080, GPU (ahora) |
| ----- | ---------------------- | -------------- | ---------------- | ------------------------ |
| H.264 480p, 30 fps | 26 a 28 | 28 a 33 | sin medir | 62 a 67 |
| H.264 1080p, 8 Mbps, 24 fps | 22 a 63 | 12 a 45 | 34 a 41 | 16 a 46 |
| HEVC 10 bits 2160p, 20 Mbps, 24 fps | 130 a 165 | 80 a 115 | 170 a 225 | 170 a 172 |
| HEVC 10 bits 2160p, 60 Mbps, 24 fps | 232 | 83 | 376 | 173 |

La entrega media fue la del medio en las ejecuciones contadas (24 o 30 fps), salvo dos de 480p con GPU en la primera tanda (26 y 27) que en la segunda dieron 30. En el reproductor sin ventana los fotogramas perdidos fueron de 0 a 6 por ejecución, salvo el 4K de 60 Mbps a 1080p sin GPU (17).

**Consecuencias.**

- El tamaño tiene dos costes: un medio de 480p usa más del doble de CPU sin ganar nitidez (es la razón que dio AD-42) y el 4K de 20 Mbps usa algo más que antes. Dibujar al tamaño del video, con 1080p como tope, evitaría el primero; no se hace aquí.
- Sin medir: 60 fps, presentación en el monitor y una pantalla mayor que 1080p.
- Para la ventana de caché acotada que sigue: mpv va hasta 150 MiB por delante de lo que se ve (y guarda 50 MiB detrás), librqbit prioriza 32 MiB más allá de la lectura, el índice de MKV o MP4 puede estar al final del archivo, y librqbit crea en disco un archivo vacío por cada entrada no elegida.
- La medición de conexión de la aplicación (33 a 41 Mbps) queda muy por debajo de la descarga real del registro del usuario (unos 360 Mbps). No se cambia aquí.

**Estado** Activa. El tamaño del búfer, pendiente de la confirmación del usuario.

**Actualización (2026-12-21): dibujo al tamaño del video.** El fotograma se dibuja al tamaño al que se ve el video (`dwidth` y `dheight` de mpv, ya con su proporción), reducido si pasa de 1920 × 1080. Resuelve la primera consecuencia. Sin tamaño conocido se usa el tope.

Medido en el mismo equipo, sin ventana (libmpv real y un consumidor que recoge los fotogramas), medio sintético de `ffmpeg` con audio mudo, tres ejecuciones de 25 s por celda. CPU en % de un núcleo. No incluye la subida de la imagen a GPUI, que también crece con el tamaño.

| Medio | Antes (siempre 1920 × 1080) | Ahora |
| ----- | --------------------------- | ----- |
| H.264 480p, 30 fps | 61 a 66 | 21 a 31 (854 × 480) |
| H.264 1080p, 24 fps | 23 a 45 | 30 a 52 (mismo tamaño y código; es la dispersión del equipo) |

Consecuencias: los subtítulos se dibujan al tamaño del video, así que en un video de poca resolución se amplían con él y se ven menos nítidos; y en un video más ancho que 16:9 caen sobre la imagen y no en una banda negra [inferido, sin observar en la ventana].

## AD-79: Vocabulario y avisos de la interfaz

Usar fuente, Agregar, Quitar, Eliminar, Biblioteca, Audio y subtítulos, video, ← Volver y Activar o Desactivar según la acción. Los errores visibles se eligen por tipo en la UI. Un aviso solo aparece si cambia lo que la persona ve o puede hacer. Esta regla sustituye el aviso de programas de AD-77 y conserva la notificación por partes omitidas y los consentimientos obligatorios.

## AD-80: Las fuentes llegan addon a addon sin mover la fila

**Fecha** 2026-12-21

**Contexto.** «Elegir fuente» esperaba a todos los addons, hasta 45 s si uno iba lento. Sustituye el límite de AD-76 sobre la lista completa.

**Decisión.**
- `ListStreams` se parte en `prepare`, `ask` (un addon) y `record`; la interfaz lanza una tarea por addon. Soltarlas cancela: lo que ya estaba en la red termina solo y se descarta.
- Cada fila se identifica por addon y posición en su respuesta, no por su lugar en la lista.
- «Tocado» es haber movido el foco con flechas o mando, haber desplazado la lista o haber movido el puntero sobre una fila. Sin tocar, el foco sigue a la primera fila. Tocado, se queda quieta la fila bajo el puntero, si no la enfocada visible, si no la primera visible.
- El desplazamiento se corrige entre el cálculo del diseño y el pintado (`Hook` en `screens/sources.rs`), así que no hay un fotograma con el salto. El panel tiene alto fijo mientras hay fuentes o se buscan.
- Un clic de ratón en los 500 ms siguientes a que se muevan las filas se ignora, salvo en la fila que estaba bajo el puntero.
- La calidad de la conexión (AD-25) solo se anota cuando responden todos: elegir o cerrar antes deja la anterior.

**Límites.**
- En una lista tocada se añade al final un hueco del alto de la lista, para poder mantener la fila en listas cortas; se puede desplazar hasta él.
- Cada addon ocupa un hilo del ejecutor de fondo de GPUI mientras responde. En Windows es el pool del sistema, que crece; en Linux tiene tantos hilos como núcleos y muchos addons lentos harían cola. No se ha medido.
- `for_movie` y `for_episode` quedan para las pruebas del caso de uso; la interfaz usa `prepare` y `ask`.

**Estado** Activa.

## AD-86: Controles habituales solo con icono

**Fecha** 2026-12-22

**Contexto.** `diseno.md` pide etiqueta visible en las acciones principales. El usuario pidió sustituir texto por iconos porque lo considera ruido visual, y aprobó dejar sin texto también pausar, silenciar y pantalla completa.

**Decisión aprobada por el usuario.**
- Los controles de HU-50 son una excepción a esa regla. Su nombre sigue siendo accesible y se ve al pasar el ratón o enfocarlos.
- Los iconos son de Lucide (ISC), el juego de la barra lateral, incrustados en `widgets/icon.rs`. No hay dependencia nueva. El trazo es fino (1,5 sobre 24, en lugar del 2 de Lucide) e igual en todos, por petición del usuario, para acompañar las líneas finas de la interfaz.
- «← Volver» de AD-79 pasa a ser el icono y la palabra en las fichas, y solo el icono en el reproductor.
- En el reproductor, el mando llega a silenciar y a pantalla completa con botones propios (Y y Menú), no haciendo enfocable la banda: las flechas ya saltan y cambian el volumen (CA-13.2, CA-18.8). Este punto lo sustituye AD-162.
- Ampliación del usuario (2026-12-22): silenciar y volumen se unen en un control cuya barra solo aparece al usarlo, y «Audio y subtítulos» pasa a ser solo icono. Deja sin efecto CA-44.3.

**Consecuencias.** Los atajos Y y Menú no se anuncian en pantalla. En mandos leídos por WinMM, sin disposición estándar, dependen del orden de botones del fabricante.

**Estado** Activa.

## AD-87: Botones de icono sin caja y foco fino solo con teclado o mando

**Fecha** 2026-12-22

**Contexto.** El usuario pidió botones transparentes con solo el icono, y quitar el contorno grueso de foco o hacerlo transparente, más fino en televisión por el mando. `diseno.md` pedía un contorno sólido de 3 px y CA-11.2 un indicador siempre visible.

**Decisión.**
- Un botón de solo icono no pinta fondo ni borde en reposo; el fondo suave aparece con el ratón.
- La línea de foco baja de 3 a 1,5 px en los dos modos (2,5 desde AD-125). Conserva el color del texto y el contraste de 3:1 (RNF-07.1).
- Se oculta mientras se usa el ratón y vuelve con la primera tecla o botón del mando (con el mando, 4 px desde AD-162). No se quita del todo: sin ella, con el mando no se sabe qué está elegido.
- La regla es la misma en Escritorio y Televisión. Depende de lo último que se usó, no del modo.

**Consecuencias.** CA-11.2 y CA-10.7 pasan a leerse «con teclado o mando». `diseno.md` queda sustituido en el grosor.

**Estado** Activa; interpretación de la petición por confirmar por el usuario al verla.

## AD-88: Página neutra y degradado corto bajo la foto

**Fecha** 2026-12-22

**Contexto.** El usuario pidió menos degradado tras la portada y que abajo mande el color de la aplicación, no el de la portada. El 2026-12-21 había pedido que el degradado se adaptara a la foto (AD-38).

**Decisión.** Se conservan las dos peticiones: el tono de la foto queda solo en el oscurecido lateral, sobre la propia foto. El pie del degradado y la página usan `theme::bg()`, y el pie baja del 55 % al 30 % de la banda como máximo. Se aplica también a las fichas, que tenían el mismo efecto, para que abrir un título no cambie el color de la aplicación.

**Consecuencias.** Sustituye el «fondo de la página» teñido de AD-38 y el fundido de 250 ms del color de página.

**Estado** Activa. Extenderlo a las fichas es una interpretación por confirmar por el usuario.

## AD-89: Inicio continuo por género

**Fecha** 2026-12-22

**Contexto.** El usuario pidió desplazamiento infinito en Inicio, hacia los lados y hacia abajo.

**Decisión.** Las filas usan `DiscoverCatalog::page`, el mismo caso de uso de Películas y Series, y se añaden filas por género al bajar. No hay puertos ni dependencias nuevas.

**Consecuencias.** «Infinito» significa hasta agotar lo que ofrece el proveedor: no se repiten filas ni títulos para simular un final que no llega. Un título puede salir en filas de géneros distintos. Hay más peticiones al proveedor cuanto más se baja; se piden de una en una por fila. La rueda vertical sobre una fila mueve solo la página: antes movía las dos a la vez, y con tantas filas estorbaba. Sustituye a AD-50 en ese punto. Los géneros que TMDB no traduce se traducen en el adaptador.

**Estado** Activa.

## AD-90: Elegir fuente como panel lateral de filas cortas

**Fecha** 2026-12-22

**Contexto.** Cada fuente ocupaba hasta ocho líneas con datos repetidos, y el texto de la ficha se leía a través del panel. El usuario pidió rediseñarlo.

**Decisión.** Panel lateral a la derecha con velo, filas de dos líneas y una zona fija con el texto completo de la fuente enfocada. No se expande la fila enfocada, porque movería la lista (AD-80). El pie con los atajos se conserva, adaptado a lo que se está usando (AD-94).

**Consecuencias.** Sustituye el diálogo centrado de 640 px. El orden de AD-76 y las reglas de AD-80 se conservan.

**Estado** Activa.

## AD-91: La atribución de los metadatos solo va en Acerca de

**Fecha** 2026-12-22

**Contexto.** El usuario pidió quitar del todo el crédito de TMDB de las pantallas, porque parece publicidad y TMDB es opcional. AGENTS.md (sección 6) y RF-10 exigen cumplir la atribución de TMDB cuando se usa.

**Decisión.** Se quita de Inicio y del pie de las demás pantallas, también el de Cinemeta. Se conserva en Configuración → Acerca de, que ya la mostraba, según el proveedor activo.

**Consecuencias.** Sustituye a AD-19 y a la resolución C-2 de AD-39 en la ubicación, y deja sin efecto CA-01.4, CA-15.7 y la frase de CA-16.7 y CA-27.6 que sitúa el crédito en Inicio. Quitarla también de Acerca de incumpliría los términos de TMDB.

**Estado** Activa.

## AD-92: Menú de Configuración sin cajas y secciones con cabecera

**Fecha** 2026-12-22

**Contexto.** El menú era una columna de seis botones con caja, y el contenido empezaba sin decir en qué sección se estaba. El usuario pidió rediseñarlo.

**Decisión.** Lista de icono y nombre sin caja, con relleno solo en la sección actual, y una cabecera con nombre y propósito en cada sección. Catálogo y Addons suben porque son los ajustes que se tocan para ver algo. Es la misma en Escritorio y Televisión.

**Estado** Activa.

## AD-93: Bloques de carga con la forma del contenido

**Fecha** 2026-12-22

**Contexto.** Al abrir se veía el nombre del destacado sobre un fondo vacío hasta que llegaba la foto. `diseno.md` pedía texto breve de carga y no mostrar tarjetas falsas. El usuario pidió bloques de carga y que no se muestren nombres sueltos.

**Decisión.** Bloques neutros sin datos, con la forma del contenido. No son «tarjetas falsas como si fueran datos», porque no imitan títulos ni arte. El latido es de opacidad y sin brillo que recorra la pantalla (AD-38). La portada espera a su foto como mucho 4 segundos.

**Consecuencias.** Sustituye la frase de `diseno.md` sobre el estado de carga. El reproductor conserva su texto con el tiempo transcurrido (CA-18.11), que informa mejor de una espera larga. Si se implementa «Reducir movimiento» (HU-34), el latido deberá detenerse.

**Estado** Activa.

## AD-94: Ayudas según teclado, Xbox o PlayStation

**Fecha** 2026-12-22

**Contexto.** El usuario pidió que las teclas de ayuda cambien por los botones del mando cuando se detecta uno de PS4, PS5 o Xbox.

**Decisión.**
- La familia sale de la vía de lectura: XInput es Xbox; WinMM con fabricante `0x054C` (Sony) en `wMid` es PlayStation; el resto es genérico y muestra el número de cada botón, que es como los identifica Windows y como los rotulan muchos de estos mandos (petición del usuario).
- Los mandos de Sony llevan su propio mapa de botones en WinMM (cuadrado, cruz, círculo y triángulo son los cuatro primeros; Options es el décimo). Con el mapa único de AD-41, cruz habría vuelto y cuadrado habría aceptado.
- Los símbolos son letras y formas simples dibujadas para vttvBox, sin logotipos ni arte de los fabricantes.
- El reproductor no muestra ayudas (petición del usuario, 2026-12-22): sobre el vídeo son ruido, y la pantalla queda limpia. Las teclas y los botones siguen funcionando. Sustituye a la primera versión, que las ponía bajo cada icono. Con el mando, AD-162 añade el nombre de lo elegido.
- Espacio y el botón principal del mando pausan aunque el icono de audio y subtítulos tenga el foco; Enter lo pulsa.
- En el reproductor, el tiempo, la barra y los iconos de los extremos comparten los mismos bordes.

**Consecuencias.** Amplía AD-41, que dejaba pendiente el mapa por dispositivo, y deja en pie la consecuencia de AD-86: Y y Menú no se anuncian en pantalla. Un mando de PlayStation que pase por Steam o DS4Windows se presenta como Xbox y mostrará los símbolos de Xbox. El mapa de Sony se comprobó con un DualShock 4 el 2026-12-24.

**Estado** Activa.

## AD-95: Clics sobre el vídeo

**Fecha** 2026-12-22

**Contexto.** El usuario pidió pausar con un clic en el centro y saltar con doble clic a cada lado, como acostumbra mucha gente en otros reproductores.

**Decisión.** El vídeo se divide en tres tercios. El central pausa con un clic y los lados saltan 10 segundos con doble clic. Un solo clic a un lado no hace nada: si también pausara, habría que esperar para saber si llega el segundo, o el salto pausaría y reanudaría.

**Consecuencias.** El doble clic no cambia a pantalla completa, que sigue en su botón y en F.

**Estado** Activa.

## AD-96: Un solo panel lateral para elegir

**Fecha** 2026-12-22

**Contexto.** «Elegir fuente» es un panel lateral (AD-90), mientras «Temporadas», «Agregar a» y los créditos de las fotos eran diálogos centrados con otro ancho, otra cabecera y otro cierre. El usuario pidió la misma filosofía en todos.

**Decisión.** Un componente común pone velo, panel, cabecera, cuerpo y pie de ayudas, y los cuatro lo usan. Los formularios cortos y las confirmaciones siguen centrados: piden una respuesta, no elegir de una lista. El de audio y subtítulos del reproductor sigue compacto, para no tapar el vídeo.

**Consecuencias.** Un cambio de aspecto se hace en un solo sitio. Con el ratón no hay pie ni hueco para él: la lista crece por abajo. Sustituye la presentación de los diálogos de temporadas, de «Agregar a» y de créditos.

**Estado** Activa.

## AD-97: Posición fija de la navegación y tamaño mínimo

**Fecha** 2026-12-22

**Contexto.** En Escritorio la barra lateral se centraba en la portada en Inicio y en la ventana en lo demás, así que bajaba unos 100 px al cambiar de pantalla. La ventana podía estrecharse hasta cortar la navegación.

**Decisión.** La navegación ocupa la misma posición en todas las pantallas, la que tenía en Inicio. La ventana tiene un tamaño mínimo, elegido midiendo desde dónde cabe todo en Televisión, y por encima de él cada pantalla se adapta.

**Consecuencias.** No se diseña para ventanas más pequeñas que ese mínimo. Es de 960 × 600 píxeles lógicos; no se buscó desde dónde deja de caber por debajo. El título de una portada o ficha se encoge antes que partir una palabra. En Televisión al mínimo, una ficha con título de dos líneas se abre desplazada, porque «Reproducir» no cabe.

**Estado** Activa.

## AD-98: Filtros en marfil y teclado en pantalla solo con mando en Escritorio

**Fecha** 2026-12-22

**Contexto.** Al usuario no le gustaron las marcas de verificación de los filtros, y no entendió ver un teclado en pantalla en Escritorio, donde ya tiene uno físico.

**Decisión.** El filtro elegido usa el mismo relleno marfil que el destino activo de la navegación. En Escritorio, el teclado en pantalla se muestra solo si lo último que se usó fue un mando, que no tiene otra forma de escribir. En Televisión sigue siempre visible.

**Consecuencias.** Sustituye a AD-66 en la visibilidad del teclado. Las listas donde se marca algo (pistas y «Agregar a») conservan su marca.

**Estado** Activa.

## AD-99: Idioma preferente y filtro de las fuentes

**Fecha** 2026-12-22

**Contexto.** El usuario pidió ordenar las fuentes por idioma y semillas, con el idioma preferente siempre primero, y filtros que valgan para todos los títulos y sesiones. Los addons solo declaran el idioma dentro del texto.

**Decisión.**
- **Lectura.** `domain` lee banderas, códigos («ENG», «LAT»), códigos con región («es-MX», «pt-BR») y nombres. Un nombre de idioma solo cuenta detrás del año, la resolución o el episodio, porque también sale en títulos. El idioma de unos subtítulos no cuenta como audio.
- **Palabras del usuario.** «mx», «lat», «es-mx» y «Cinecalidad» indican español latino. «Multiaudio» y «multidub» valen para cualquier idioma, sin mostrarse como uno. «YTS.MX» se excluye: es la firma de un grupo que publica sobre todo en inglés.
- **Orden.** Las que declaran el idioma preferente, las «multi audio» (corregido el 2026-12-22: el usuario vio fuentes en francés por delante de las suyas), la otra variante del español, y el resto; dentro de cada grupo, el orden de AD-76. De menos a más semillas, las de 0 van primero.
- **Dónde se guarda.** En los ajustes del dispositivo. Sustituido por AD-101: ahora es de cada perfil.

**Consecuencias.** Una fuente que no declara idioma queda detrás de las preferentes y desaparece al filtrar. Quien ya usaba la aplicación verá la pregunta una vez. Para que sigan cabiendo seis fuentes a 1280 × 720, el texto completo del pie pasa de unas seis líneas a unas cuatro y media; el resto, con la rueda. Amplía AD-76.

**Por confirmar con el usuario.** «Cinecalidad» es el nombre de un sitio de terceros. Aquí solo es una palabra que se reconoce en el texto de un addon ya instalado: no se muestra, no se enlaza ni se consulta. Conviene revisarlo con la consulta legal de `AGENTS.md`, sección 6.

**Estado** Activa.

## AD-100: La pista de audio se elige antes de leer el medio

**Fecha** 2026-12-22

**Contexto.** El usuario pidió que el vídeo empiece en el doblaje del idioma preferente. Cambiar la pista cuando el medio ya cargó hizo que una fuente sin saltos empezara en el segundo 7,9.

**Decisión.** El puerto `Player` recibe el idioma antes de cargar. El adaptador usa el aviso `on_preloaded` de libmpv, que llega con el medio abierto y las pistas aún sin elegir, y decide por el código y el título de cada una.

**Consecuencias.** Vale para direcciones y torrents. Si libmpv no acepta el aviso, se registra y suena la pista del medio. Una pista sin código ni título no se reconoce. `infra-player` pasa a depender de `domain`.

**Estado** Activa.

## AD-101: Las preferencias de fuentes son de cada perfil

**Fecha** 2026-12-22

**Contexto.** AD-99 las guardaba por dispositivo. El usuario pidió que sean de cada perfil, por ejemplo para tener uno de anime en japonés.

**Decisión.** Idioma preferente, orden y filtro van en una columna de la tabla de perfiles, así que se borran con él. Se pregunta la primera vez que entra cada perfil. La migración 10 copia a los perfiles existentes lo que se hubiera elegido por dispositivo.

**Consecuencias.** Sustituye a AD-99 en dónde se guarda y cuándo se pregunta. Una versión anterior de la aplicación no abre una base ya migrada. El modo de pantalla sigue siendo del dispositivo.

**Estado** Activa.

## AD-104: Ondas y foto del título mientras carga el vídeo

**Fecha** 2026-12-22

**Contexto.** Un torrent puede tardar un minuto en dar el primer dato, y la pantalla solo mostraba un contador sobre negro. El usuario pidió un indicador que no fuera una barra ni bloques de carga, con respuesta de que el vídeo se descarga.

**Decisión.** Tres círculos finos que salen de un punto, sobre la foto del título. Su ritmo depende de si llegan datos, no de la velocidad, para que no sea nervioso. El motor de torrents informa de los bytes recibidos y la interfaz calcula la velocidad. El número de equipos conectados no se muestra: no ayuda a quien va a ver una película. Tampoco un avance, porque no se sabe cuánto falta.

**Consecuencias.** Sustituye el contador de carga y el porcentaje al esperar datos. Los bloques de AD-93 siguen en las demás pantallas. La espera no se acorta: a los 20 segundos se ofrece otra fuente.

**Estado** Activa.

## AD-109: «Continuar viendo» abre la ficha

**Fecha** 2026-12-22

**Contexto.** Las tarjetas iban directas a «Elegir fuente» (AD-56). El usuario señaló que quien retoma algo puede querer ver antes el reparto o los capítulos.

**Decisión.** La tarjeta abre la ficha con «Continuar» enfocado. La ficha de película lee ella misma el avance guardado, como ya hacía la de serie, así que retoma también desde Buscar o el catálogo. El Historial sigue yendo a las fuentes, porque su botón ya nombra la acción: «Ver de nuevo» o «Continuar».

**Consecuencias.** Sustituye a AD-56 en a dónde lleva la tarjeta. Retomar cuesta una pulsación más. Al salir del reproductor se vuelve a las fuentes y a la ficha, no directo a Inicio.

**Estado** Activa.

## AD-118: Un solo lenguaje para lo elegido y las acciones

**Fecha** 2026-12-22

**Contexto.** El azul marcaba lo elegido en Configuración y en las pistas, y era también el fondo de botones normales, mientras la navegación y los filtros usaban marfil. El usuario aceptó unificarlo.

**Decisión.**
- Marfil es lo elegido y la acción que confirma. Los demás botones son grises.
- En una fila de lista, lo elegido lleva el texto y la marca en marfil sobre gris, sin relleno marfil: la línea de foco, que es clara, no se vería encima.
- Botones y filtros son píldoras. Campos, filas y tarjetas conservan sus esquinas.
- El Resumen de Biblioteca lee las listas y colecciones con los casos de uso que ya existían, hasta 20 títulos por fila.

**Consecuencias.** Sustituye el color de selección de `diseno.md`, el relleno del menú de AD-92 y su frase por sección, y extiende AD-98 a toda la aplicación. Las fotos de «Continuar viendo» en Biblioteca siguen CA-25.15: hasta 24, y sin foto se ve el nombre.

**Estado** Activa.

## AD-114: Tipografía, iconos, avatares y grises

**Fecha** 2026-12-22

**Contexto.** La interfaz usaba la letra del sistema, iconos Lucide (AD-86), la inicial como avatar (CA-23.7) y grises azulados. La revisión de diseño propuso cambiarlos y avisó de que chocaban con decisiones anteriores; el usuario respondió «acepto todo hasta lo que choca con mis decisiones», que se entendió como «incluso».

**Decisión.**
- **Tipografía.** Inter 4.1 (OFL) en tres pesos dentro del ejecutable. No la variable, porque DirectWrite no la encontró por su nombre.
- **Iconos.** Hugeicons gratuitos (MIT), que ya vienen con trazo de 1,5. Borrar en el teclado, comprobar el idioma y los botones del mando conservan su dibujo: no hay equivalente.
- **Avatares.** Imagen generada por la aplicación: seis tonos por cuatro esquinas, 24 distintos.
- **Grises.** Sin matiz: `#121212`, `#1C1C1C`, `#262626`, `#333333` y `#404040`; textos `#F2F2F2`, `#BDBDBD` y `#808080`.

**Consecuencias.** Sustituye el juego de iconos de AD-86, no sus reglas, los avatares de AD-53 y los colores y la tipografía de `diseno.md`. El ejecutable crece 1,2 MB. Las licencias van en `crates/ui-gpui/assets/` y deben acompañar a cualquier distribución. Un título puede ocupar algo más, porque Inter es más ancha que Segoe UI.

**Estado** Activa. Los avatares los sustituye AD-148.

## AD-115: Icono de la aplicación

El usuario eligió Menta lisa redondeada el 2026-12-22. Ese mismo día la cambió por mango, el definitivo: `assets/icons/mango/original/redondo/`. La marca se guarda en assets/ en la raíz y se distingue de los controles de AD-114. La versión cuadrada y las ampliaciones son material gráfico y quedan fuera del binario.

Windows carga el recurso 1 del ejecutable al crear la clase de ventana de GPUI. Se declara embed-resource como dependencia directa de compilación, en la misma versión que ya usa GPUI, para compilar el ICO con las herramientas de Windows. En Linux se pasa el PNG a GPUI para X11. El empaquetado para otros escritorios queda separado.

## AD-116: Una sola barra de navegación para los dos modos

**Fecha** 2026-12-22

**Contexto.** Escritorio tenía una barra lateral de iconos (AD-61) y Televisión una superior de nombres (AD-63), con destinos distintos y dos disposiciones que mantener. El usuario prefirió la de Televisión y pidió ver el nombre solo en lo seleccionado.

**Decisión.**
- Barra superior a la derecha con los seis destinos, y el avatar solo para cambiar de perfil.
- Fija también en Inicio y en las fichas. Debajo, un degradado hacia el fondo que aparece al bajar: su función es que el contenido no choque con la barra.
- Las flechas recorren primero la página, como antes. A los lados no se cruza entre el contenido y la barra.
- El cambio de destino no se anima, porque es muy frecuente.

**Consecuencias.** Sustituye a AD-61, la parte de AD-63 sobre la barra y Configuración (C-4), y la posición de AD-97. Los modos se distinguen por el tamaño y por el teclado en pantalla. Los iconos cambian de sitio al navegar, porque el nombre del actual ocupa más; el borde derecho no se mueve. Con teclado o mando, desde muy abajo hay que subir hasta el principio para llegar a la barra.

**Estado** Activa.

## AD-117: La marca solo en Acerca de

**Fecha** 2026-12-22

**Contexto.** El texto «vttvBox» de la cabecera se cambió por el icono y, al verlo, el usuario prefirió ocultarlo: más limpio. Pidió enseñar icono y nombre en los créditos, y mango como icono definitivo.

**Decisión.** Sin marca en la cabecera ni en el selector de perfiles. En Acerca de van el icono, el nombre y la versión, y pulsar el icono cambia su cara entre las variantes de mango. También se acreditan ahí Inter y Hugeicons, cuyas licencias piden conservar su aviso.

**Consecuencias.** Sustituye la parte de AD-97 sobre la posición de la marca. Las cuatro caras añaden al ejecutable sus PNG de 192 px. La carpeta de menta queda sin uso en la aplicación.

**Estado** Activa.

## AD-119: La barra también a un lado

**Fecha** 2026-12-22

**Contexto.** AD-116 dejó una sola barra, arriba. El usuario pidió poder ponerla vertical, a la izquierda o a la derecha, solo con iconos (HU-73).

**Decisión.**
- Es la misma barra girada, no otra: mismos destinos, iconos y avatar. AD-116 sigue siendo la disposición por defecto.
- Es una preferencia del dispositivo (`nav_place` en `settings`, AD-52), como el modo de pantalla, y no de cada perfil.
- Las pantallas preguntan sus márgenes a `theme::left` y `theme::right`, que crecen en el lado de la barra. La foto no se recorta: la barra flota sobre ella, y sin degradado, porque el contenido ya no pasa por debajo.
- Las flechas llegan a la barra por su lado y no subiendo. Desde una fila o una rejilla se va directo al destino actual, sin pasar por lo que quede en diagonal.

**Consecuencias.** En una fila larga con la barra a la derecha hay que llegar a su última tarjeta para salir a la barra. CA-72.1, CA-72.2, CA-72.3, CA-72.5 y CA-72.6 valen para la barra arriba.

**Estado** Activa.

## AD-122: Huella de la última fuente usada

**Fecha** 2026-12-23

**Contexto.** El usuario pidió recordar la fuente elegida (HU-75). Contradice RF-17 y AD-56, que solo guardaban el título y la posición. La dirección no se puede guardar: puede llevar credenciales y suele caducar.

**Decisión.**
- Se guarda una huella junto al avance (columna `source`, migración 15) y se busca en la lista recién pedida. En un torrent es su hash y el archivo; en una directa, el addon, la resolución, el tamaño y el nombre de la versión. Si el nombre de la versión o el del addon lleva una dirección, no se guarda nada.
- Se escribe con el avance, así que una fuente que no arrancó no cuenta, y se borra con él.
- Va la primera, por delante del orden de CA-17.10. No se reproduce sola: puede haber dejado de funcionar, y la lista tiene que estar a mano.
- El siguiente episodio, si no tiene la suya, propone otro archivo del mismo torrent (mismo hash, otro índice). Solo si es inequívoco: sin índice, el motor abriría el video más grande, que puede ser otro episodio.
- No se propone una versión parecida del mismo addon: no se sabe si se eligió por el doblaje, la edición o porque funcionaba. Para las directas queda por estudiar `behaviorHints.bingeGroup`, que hoy se descarta.

**Consecuencias.** Modifica RF-17, CA-25.8 y AD-56, y el orden de CA-17.10 y CA-66.3 para esa fila. El hash de un torrent dice qué se vio y queda en la base local, como ya ocurría con sus idiomas (AD-106). Si un addon cambia el texto de una fuente directa, no se reconoce; si ofrece varias con el mismo texto y tamaño, se marca la primera. Que el addon señale bien el archivo del episodio no se comprueba. Una versión anterior de la aplicación no abre la base migrada.

**Estado** Activa.

## AD-123: Addons y torrents en una sola sección

**Fecha** 2026-12-23

**Contexto.** El usuario pidió unir los addons y los torrents, y no repetir el aviso a quien ya aceptó los riesgos (HU-76). Contradice C-3, que él aprobó el 2026-12-21 (los torrents en Privacidad), CA-53.2 y CA-28.1, y acorta CA-02.7 y CA-28.3, que pedían aceptar en cada instalación.

**Decisión.**
- La sección se llama Fuentes, como «Elegir fuente». Privacidad solo conservaría dos textos sin controles (CA-27.2), que pasan a «Acerca de».
- El formulario y la importación van en un panel lateral, porque se usan poco y los dos exigen la misma aceptación.
- La aceptación se guarda en `settings` (`addons_warning_accepted`) por dispositivo, igual que los addons, que no son de cada perfil. Tener addons cuenta como aceptada, porque instalarlos ya la exigía.
- `ADDON_WARNING` se sigue leyendo en el panel, en pequeño: `AGENTS.md` §6 y RF-12 piden avisar antes de instalar, y no solo la primera vez.
- La fila muestra el servidor y no la dirección. Dos configuraciones del mismo addon en el mismo servidor se ven iguales.
- Al moverse con flechas, lo que está justo delante de una fila ancha, o al revés, ya no cuenta como lejano por tener lejos su centro. Es una regla común a todas las pantallas.

**Consecuencias.** «Instalar» está siempre activo y dice qué falta, en lugar de aparecer deshabilitado. Si cambia el texto del aviso de forma importante, hay que cambiar también la clave guardada para volver a pedirlo.

**Estado** Activa.

## AD-124: Esperar 45 segundos a un addon también con buena conexión

**Fecha** 2026-12-23

**Contexto.** El usuario pidió comprobar que los addons funcionan. Uno que junta varios buscadores tardó entre 18 y 32 s en responder con 160 Mbps, y la aplicación lo descartaba a los 10 (RNF-04, que el usuario fijó el 2026-12-19).

**Decisión.** La espera con conexión estable pasa de 10 a 45 s, la que ya había con conexión lenta. Desde HU-45 cada addon aparece al responder, así que esperar a uno lento no retrasa a los demás.

**Consecuencias.** Cambia RNF-04, RNF-04.1 y CA-03.5; el usuario lo aprobó el 2026-12-24. Si ningún addon responde, el aviso de que no hay fuentes tarda hasta 45 s. Saber si la conexión es lenta ya solo sirve para decirlo en la lista. También se espera más a los subtítulos de respaldo, que llegan con el video ya en marcha.

**Estado** Activa.

## AD-125: Un anillo de foco de 2,5 px para todo

**Fecha** 2026-12-23

**Contexto.** AD-87 lo dejó en 1,5 px porque el usuario lo pidió más fino. Al probarlo con un mando vio que se notaban los píxeles y pidió para toda la aplicación el grosor del selector de perfiles. Medido en su pantalla, al 125 %: GPUI recorta el grosor a píxeles enteros, así que 1,5 quedaba en uno solo.

**Decisión.** 2,5 px en todos los elementos y en los dos modos: 2 píxeles de pantalla al 100 % y 3 al 125 % y al 150 %. El selector de perfiles deja su grosor propio. Bajo el puntero, los avatares llevan el mismo anillo en gris.

**Consecuencias.** Cambia CA-50.8. Sigue saliendo solo con teclado o mando. Era un único valor, `RING` en `input/mod.rs`; AD-162 lo hace más grueso con el mando.

**Estado** Activa.

## AD-128: Seguir con la misma fuente al cambiar de episodio

**Fecha** 2026-12-23

**Contexto.** El usuario pidió botones de episodio anterior y siguiente en el reproductor (HU-78). AD-122 decidió que la fuente recordada no se reproduce sola y dejó por estudiar `behaviorHints.bingeGroup`.

**Decisión.**
- Al pasar de episodio desde el reproductor, la fuente con la que seguir sí se reproduce sola: la persona acaba de pedir verlo. Al abrir un episodio desde la ficha todo sigue como en AD-122.
- Primero se busca otro archivo del mismo torrent, con la regla de CA-75.8. Si no, la fuente del mismo addon con el mismo `bingeGroup`, que es como el protocolo dice que dos fuentes son equivalentes, y con los mismos idiomas declarados, porque el grupo no los garantiza.
- El `bingeGroup` se usa mientras se reproduce y no se guarda.
- Un addon que no lo declara no permite seguir solo con sus fuentes directas: se abre la lista. No se adivina por el texto.
- Los episodios de al lado se piden al proveedor de metadatos al empezar a reproducir, también desde el Historial.

**Consecuencias.** Matiza AD-122. Mientras responde el addon se ve la pantalla de apertura (cambiado el 2026-12-23 a petición del usuario: antes se veía un momento «Elegir fuente»). Que haya otro episodio no asegura que la fuente lo tenga: eso solo se sabe al pulsar.

**Estado** Activa.

## AD-129: «Continuar viendo» reproduce la última fuente

**Fecha** 2026-12-23

**Contexto.** El usuario pidió entrar directo a ver lo que dejó a medias (HU-79). Contradice CA-25.12, que abría la ficha, y AD-122, que no reproducía sola la fuente recordada.

**Decisión.**
- La tarjeta busca la huella guardada tras la pantalla de apertura y la reproduce en cuanto el addon responde. Se vuelven a pedir las fuentes: la dirección no se guarda.
- El usuario habló de películas; se aplica también a los episodios, porque comparten fila y un mismo gesto no debe hacer dos cosas.
- Abrir la ficha y pulsar «Continuar» sigue llevando a la lista, para poder cambiar de fuente. El Historial no cambia.

**Consecuencias.** Matiza AD-122. Desde la tarjeta de una serie ya no se llega a sus episodios: hay que abrirla desde el catálogo o la búsqueda. Lo que tarda en empezar depende del addon.

**Estado** Activa.

## AD-130: El siguiente episodio empieza al terminar el vídeo

**Fecha** 2026-12-23

**Contexto.** El usuario pidió el salto automático (HU-80) y prepararlo antes (HU-81). Aprobó un aviso de 15 segundos, pero señaló que uno grande puede molestar durante el final. La aplicación no sabe dónde empiezan los créditos.

**Decisión.**
- La cuenta coincide con el final real del vídeo: saltar antes podría cortar una escena.
- El aviso empieza siendo una píldora. Se abre como tarjeta al moverse la persona, junto con los controles, y en los últimos 5 segundos. El usuario eligió las dos cosas.
- La fuente se busca al final y no al empezar, porque la dirección de una fuente directa puede caducar.
- De una fuente directa solo se prepara la dirección, no el vídeo. Se revisará cuando se mida cuánto tarda en empezar.
- De un torrent distinto del que se ve tampoco se descarga nada: sería conectarse a la red de algo que la persona no ha pedido, y el aviso de HU-07 no lo dice.
- En el mismo torrent, lo que se pide por adelantado es un único valor para todas sus lecturas. Por eso se lee el principio del siguiente, se cierra esa lectura y queda solo el archivo listo para abrirse: así el episodio en curso recupera su margen.
- El salto sin pulsar nada solo ocurre si ya hay con qué seguir. Así nunca aparecen la lista de fuentes ni un permiso ante alguien que no está mirando.
- No hay ajuste para apagar el salto ni aviso de inactividad.
- Detalles de HU-81 (2026-12-23):
  - El puerto del motor gana `prepare`: abre el archivo, lee sus primeros 16 MiB y su último MiB (donde MKV y MP4 pueden llevar el índice), cierra la lectura y conserva el torrent reservado. La primera lectura real abre el flujo.
  - Si el episodio que se ve se queda sin datos durante esa lectura, se deja y no se retoma: el archivo queda abierto con lo que haya.
  - Se busca y se abre una sola vez por episodio. Un fallo no se reintenta: al pasar se hace como en HU-78. La excepción es una dirección directa que caduca en los últimos 3 minutos: se busca de nuevo, una vez por caducidad (2026-12-24).
  - Abrir «Elegir fuente» desde el reproductor no suelta lo preparado, por si se vuelve a la misma fuente. Se suelta al volver atrás, reproducir otra, cambiar de episodio o apagar el motor.
  - Los addons que no habían respondido cuando apareció la fuente solo se preguntan si se llega a abrir la lista.

- Detalles de HU-80 (2026-12-24):
  - Al terminar, la ficha decide en ese instante: pasa solo si el aviso salió, no se quitó, lo preparado sigue valiendo y, si es un torrent, el motor está encendido. Si no, pantalla final, también cuando no se supo la duración.
  - Un aviso quitado se recuerda mientras se sigue en ese episodio, aunque se cambie de fuente. «Ver de nuevo» lo devuelve.
  - Con el panel de pistas abierto el aviso no se pinta, y si nunca llegó a salir no se pasa solo.
  - El clic de los primeros 500 ms solo pasa de episodio si el aviso era píldora. En los últimos 5 segundos ya era tarjeta y en esa esquina estaba «Ver créditos»: el clic no hace nada. Se aparta del prototipo, que lo contaba siempre.
  - Sin con qué seguir, la píldora no se llena y el botón de la tarjeta es marfil entero, sin segundos.
  - Si no caben los dos botones en una fila (menos de 23 rem) van uno sobre otro. En ventanas muy bajas la foto pierde la proporción 16:9, y por debajo de 4 rem de alto no se pinta.
  - El último fotograma se conserva detrás mientras la foto crece.

**Consecuencias.** Amplía AD-128: ahora el siguiente episodio también se reproduce sin pulsar nada. Durante los 15 segundos, Enter pasa de episodio en vez de pausar y Esc quita el aviso en vez de salir. Los addons reciben una consulta aunque luego no se vea el siguiente. Mientras se lee el principio del siguiente, los dos archivos se reparten el margen. Con un torrent por episodio el salto se ahorra la búsqueda, pero no la conexión. Si la persona se duerme, los episodios siguen pasando. Mientras está abierta la lectura adelantada, el motor pide por delante todo su margen, así que pueden bajar más de 16 MiB; y al cerrarse, lo adelantado puede salir de una caché llena.

**Estado** Activa.

## AD-131: Transiciones más largas donde ayudan a orientarse

**Fecha** 2026-12-23

**Contexto.** `diseno.md` proponía entre 120 y 180 ms para todo y 8 px como mucho. El usuario aprobó los 460 ms de HU-80 y pidió extender el límite para que la aplicación se sienta más animada.

**Decisión.** La duración depende de lo que cambia:
- Estados (puntero, elegido, encendido): de 120 a 180 ms.
- Paneles, diálogos y avisos que entran o cambian de tamaño: de 200 a 300 ms, con 24 px como mucho. Al salir, hasta 200 ms.
- Cambios de pantalla en los que una foto pasa de un sitio a otro: hasta 500 ms.
- Mover el foco con teclado o mando es inmediato: se repite mucho y cualquier espera se nota.
- Una animación nunca retrasa la acción ni bloquea la entrada.

**Consecuencias.** Cambia la sección «Movimiento» de `diseno.md`. Solo fija los márgenes: animar las pantallas que ya existen necesita su propia historia. Con más movimiento gana importancia HU-34 (reducir movimiento), aprobada el 2026-12-24 y sin hacer.

**Estado** Activa.

## AD-150: La acción que elimina no es marfil

**Fecha** 2026-12-24

**Contexto.** CA-70.2 pedía marfil para toda acción que confirma un diálogo. Al observar la aplicación, «Eliminar colección» es gris con el texto en rojo, igual que «Eliminar perfil». La excepción no estaba escrita.

**Decisión.** Se conserva y se registra: en un diálogo que elimina algo, el botón que confirma es gris con el texto en rojo, y el foco empieza en «Cancelar».

**Alternativas.** Pasarlo a marfil, como cualquier otra confirmación: borrar se vería igual que guardar.

**Consecuencias.** Completa AD-118 y cambia el texto de CA-70.2. No cambia el código.

**Estado** Activa.

## AD-162: El mando elige en el reproductor y cambia de sección

**Fecha** 2026-12-24

**Contexto.** Tras probar un DualShock 4, el usuario pidió cambiar de sección con L1 y R1, ver mejor qué está elegido, con una guía minimalista que no moleste, y arreglar el reproductor, donde el mando «se queda trabado con el volumen». Con AD-86 las flechas del mando no elegían nada: abajo y arriba solo cambiaban el volumen. AD-94 quitó toda ayuda del reproductor a petición del usuario.

**Decisión.**
- L1 y R1 envían las mismas órdenes que en el reproductor (episodio anterior y siguiente). Fuera de él, el catálogo las toma como sección anterior y siguiente, y dan la vuelta al llegar al final.
- En el reproductor el mando elige entre la línea de tiempo y los botones. La elección es propia del reproductor, no del foco general, para que el teclado y el foco de los diálogos no cambien.
- El volumen se cambia con arriba y abajo sobre el altavoz. Así izquierda y derecha siempre salen de él.
- Con el mando, el anillo pasa de 2,5 a 4 px y lleva 2 px oscuros por dentro, en toda la aplicación. Con el teclado sigue en 2,5. Contradice lo que el usuario pidió en AD-87 y AD-125, un anillo fino y uno solo; responde a su petición de más señal con el mando, y lo confirmó después.
- La guía del reproductor es solo el nombre de lo elegido, entre los dos tiempos, donde no había nada. Con teclado o ratón no sale.

**Alternativas.** Volumen con L2 y R2: en un mando genérico no se sabe qué botones son. Hacer enfocables los botones para todos: las flechas del teclado dejarían de saltar y de cambiar el volumen.

**Consecuencias.** Sustituye el punto de AD-86 que no dejaba elegir los botones con el mando, y el de AD-94 que dejaba el reproductor sin ninguna ayuda, solo para el mando. Con el mando cambia el grosor de AD-87 y AD-125. Subir el volumen necesita elegir antes el altavoz.

**Estado** Activa; el usuario confirmó el grosor del anillo el 2026-12-24.

## AD-163: Los mandos de Nintendo Switch tienen su propio mapa

**Fecha** 2026-12-24

**Contexto.** El usuario pidió la variante de Nintendo al ver que esos mandos salían como genéricos. Con el mapa genérico, B aceptaría y A volvería.

**Decisión.**
- Nintendo es una familia más: fabricante `0x057E` con el mando Pro (`0x2009`) o el de SNES (`0x2017`), que comparten el orden de botones. El orden sale de la base de datos de mandos de SDL.
- A acepta y B vuelve, según la letra y no según la posición, como en las consolas. Y y X se quedan con audio y subtítulos y con silenciar, según su posición; + es pantalla completa y −, el monitor de recursos.
- Las ayudas muestran A, B, L y R.

**Alternativas.** Aceptar con el botón de abajo, como en Xbox: la letra que se ve no sería la que esa persona espera.

**Consecuencias.** Amplía AD-94. El mando Pro de Switch 2, los Joy-Con sueltos y los mandos de otras marcas tienen otro orden y siguen como genéricos. Un mando que Steam presente como Xbox muestra los símbolos de Xbox. El usuario lo probó con un mando de Nintendo y funcionó; no indicó el modelo.

**Estado** Activa.
