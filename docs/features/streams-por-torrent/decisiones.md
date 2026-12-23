> Estado: aprobado
> Última actualización: 2026-12-21
> Modo: new-feature

# Decisiones: streams por torrent

Origen de cada insumo: lo que dijo el usuario se cita como tal. Lo que el asistente propuso y el usuario aún no ha aprobado se marca como propuesta.

## AD-31: El módulo de torrents es `stream-server` en Rust, para uso personal

Date: 2026-12-20
Context: al proponer este corte, el asistente señaló que la licencia GPL-3.0 de `stream-server` había que contrastarla con AD-06 y que `01-alcance.md` recomienda una revisión legal antes de publicar con el módulo de torrents.
Alternatives considered:
- A) `stream-server` en Rust, ejecutado como proceso aparte según AD-12.
- B) El servidor de streaming de Stremio en Node.js. Requiere un runtime aparte y revisar su licencia.
Decision: A (decisión del usuario, 2026-12-20): "stream-server en rust es lo más eficiente y nativo en este momento". El usuario declaró que por ahora el código es solo para uso personal y pidió no tratar los riesgos legales en este corte.
Consequences: al ejecutarse como proceso aparte y no enlazarse, AD-06 no lo trata como dependencia del binario. Si el proyecto deja de ser de uso personal, se revisan esta decisión, AD-06 y la regla de `AGENTS.md` §6 de consultar a un abogado antes del primer lanzamiento público.
Status: superseded by AD-34

## AD-34: Motor de torrents integrado en el proceso con `librqbit` y lectura directa desde libmpv

Date: 2026-12-20
Context: el usuario pidió "que todo esté montado en el mismo sistema para evitar puertos que ya estén en uso y para compilaciones para móviles a futuro". AD-12 y AD-31 lo dejaban como un proceso aparte (`stream-server`), descargado con consentimiento y con un servidor HTTP local. Eso contradice AD-12, `AGENTS.md` §6 y RNF-02; por la regla de la casa del 2026-12-20 se preguntó al usuario y se siguió trabajando.
Alternatives considered:
- A) `librqbit` 9.1 (Apache-2.0), biblioteca BitTorrent en Rust, dentro del proceso. Sin `listen` no abre ningún puerto de escucha para pares entrantes; el DHT usa un puerto UDP elegido al azar. Cada archivo de un torrent se abre como un flujo con lectura y salto. libmpv lo lee con sus llamadas de lectura propias (`mpv_stream_cb_add_ro`, protocolo `vttvbox://`), así que no hace falta ningún servidor HTTP local. Es Rust puro y se puede compilar para móviles.
- B) Enlazar `stream-server` en el proceso. Es un servidor HTTP: sigue necesitando un puerto local, que es lo que el usuario quiere evitar.
- C) Mantener AD-12: proceso aparte que la aplicación descarga. Necesita un puerto y binarios por sistema, que solo existen para Windows y Linux x86_64.
Decision: A (pedido del usuario el 2026-12-20; la biblioteca la propuso el asistente).
- El motor está apagado al abrir la aplicación, siempre: se activa con un aviso que el usuario acepta, en cada sesión. (Cambiado por AD-120: la persona puede pedir que se mantenga activo.)
- Los datos descargados van a una carpeta temporal dentro del directorio de datos de la aplicación y se borran al apagar el motor y al arrancar.
- Mientras está activo, el motor también entrega a otros pares las piezas que ya tiene (comportamiento normal de BitTorrent); el aviso lo dice.
- Sin persistencia de sesión ni de DHT: nada de torrents queda entre sesiones.
Consequences: el binario incluye siempre el motor, aunque apagado; cambia RNF-02, RNF-05, CA-02.9 y `AGENTS.md` §6. Se añaden `librqbit` y `tokio` (runtime) a `infra-streaming`, con más tiempo de compilación y más tamaño. `infra-player` gana código `unsafe` para las llamadas de lectura de libmpv. El DHT sigue usando un puerto UDP efímero; no es de escucha TCP ni fijo, así que no choca con puertos en uso.
Status: active

## AD-35: La licencia no limita la elección de dependencias

Date: 2026-12-20
Context: el usuario pidió "no te centres en licencia. Elimina de todas las reglas todo lo que dé limitaciones de licencias". AD-06 limitaba las dependencias a MIT y licencias permisivas, AD-11 exigía una compilación LGPL de libmpv, `deny.toml` aplicaba esa lista y `AGENTS.md` §4 y §5 pedían comprobarla.
Alternatives considered:
- A) Quitar todos los límites de licencia: sin sección `[licenses]` en `deny.toml`, el CI y `AGENTS.md` ejecutan `cargo deny check advisories bans sources`, y AD-06 queda reemplazada.
- B) Mantener la comprobación de licencias solo como informe, sin hacer fallar el CI. Conserva un límite que el usuario pidió quitar.
Decision: A (decisión del usuario, 2026-12-20).
Consequences: el usuario aprobó el mismo día quitar también la condición "que sirvan contenido sin licencia" de `AGENTS.md` §6: la aplicación no incluye listas ni enlaces a repositorios de addons, de ningún tipo. Se pueden usar dependencias con cualquier licencia, incluidas GPL y AGPL. Si el proyecto se publica, la licencia del propio proyecto tendrá que ser compatible con las de sus dependencias; nadie lo comprueba automáticamente. `cargo deny` sigue revisando avisos de seguridad, crates prohibidos y orígenes.
Status: active

## AD-36: Forma del motor de torrents en el código

Date: 2026-12-20
Context: AD-34 fija `librqbit` dentro del proceso y la lectura desde libmpv. Quedan detalles de implementación que alguien podría querer cambiar.
Alternatives considered:
- A) `Stream` pasa de `url` a `source: StreamSource` (`Url` o `Torrent` con hash, índice de archivo y trackers). `application` define `MediaSource` (lectura y salto bloqueantes, tamaño y una función para cancelar desde otro hilo) y `Player::load_source`. `infra-player` registra el protocolo `vttvbox://` y entrega cada medio una sola vez, por número de carga. Al cerrar el stream, el motor quita su torrent y borra sus datos. Sin `fileIdx`, se elige el archivo más grande. El motor tiene su propio runtime de `tokio` con 2 hilos.
- B) Lectura asíncrona en el puerto (`AsyncRead`). Haría depender `application` de `tokio` o `futures-io`, que `AGENTS.md` §2 prohíbe para `tokio`, y libmpv llama de forma bloqueante igualmente.
- C) Conservar el torrent descargado tras cerrar el stream, para volver a verlo sin descargarlo. Sigue compartiendo y ocupando disco con algo que ya no se ve.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-20).
Consequences: cambiar de stream o detener la reproducción descarta lo descargado de ese torrent; volver a verlo lo descarga de nuevo. La lectura bloquea un hilo de mpv mientras faltan piezas; detener la reproducción la cancela. El addon de prueba ofrece un torrent solo si se le da `TORRENT_HASH`.
Status: active

### Aclaración de AD-36 sobre el cierre (2026-12-20)

`librqbit` puede devolver el mismo torrent a dos aperturas del mismo hash. Cada apertura reserva el torrent desde antes del alta y conserva esa reserva mientras el archivo siga abierto. Un error, el vencimiento del plazo o el cierre del archivo liberan la reserva. El motor quita el torrent y sus datos al liberar la última reserva, antes de admitir otra para el mismo hash. Así, una apertura descartada que termina tarde no interrumpe la reproducción vigente.

Al apagar el motor se avisa a todas las aperturas, lecturas y saltos pendientes, aunque mpv aún no haya pedido cancelar. El apagado y el borrado de la sesión siguen en segundo plano.

**Actualización (2026-12-21).** Antes de añadir el torrent se listan sus archivos; solo se abre un video y los programas se avisan (AD-72, en interfaz adaptativa).

## AD-37: `librqbit-utp` fijado temporalmente a un commit corregido de upstream

Date: 2026-12-20
Context: `librqbit` 9.1 depende de `librqbit-utp` 0.7.0 (crates.io), que a su vez exige `ringbuf` 0.4.x. Ese `ringbuf` tiene el aviso RUSTSEC-2026-0293 (doble liberación en `Consumer::skip` y `Consumer::clear` si el `Drop` de un elemento entra en pánico) y `cargo audit` lo trata como fallo. El PR 3 de `ikatson/librqbit-utp` sube la dependencia a `ringbuf` 0.5.2 y ya está fusionado, pero aún no hay versión publicada con esa corrección.
Alternatives considered:
- A) `[patch.crates-io]` en el `Cargo.toml` raíz hacia el commit de fusión `06e1c53c8df6edb2830d6aab64a6d4bed8479908` de `ikatson/librqbit-utp`, y ese único origen en `allow-git` de `deny.toml`. El commit solo cambia `ringbuf` de 0.4.7 a 0.5.2 en el `Cargo.toml` de la biblioteca (más su `Cargo.lock`, que no se usa aquí); sigue siendo la versión 0.7.0. En `Cargo.lock` solo cambian el origen de `librqbit-utp` y `ringbuf` 0.4.8 a 0.5.3.
- B) Añadir RUSTSEC-2026-0293 a `ignore` en `deny.toml`. Oculta un aviso real en lugar de resolverlo.
- C) Esperar a la publicación en crates.io. Deja el CI en rojo hasta entonces.
Decision: A (decisión del usuario, 2026-12-20).
Consequences: la compilación depende de un origen git de terceros, por lo que `allow-git` incluye `https://github.com/ikatson/librqbit-utp` y nada más de ese propietario. Verificado el 2026-12-20: `cargo tree -i ringbuf` muestra `ringbuf` 0.5.3 solo bajo `librqbit-utp`; `cargo audit` termina con código 0 y sin RUSTSEC-2026-0293; `cargo deny check advisories bans sources` pasa; `cargo check -p infra-streaming` compila.
Retirada: cuando `ikatson/librqbit-utp` publique en crates.io una versión compatible con `librqbit` 9.1 que dependa de `ringbuf` 0.5.2 o posterior (se espera 0.7.1), se elimina el bloque `[patch.crates-io]` de `Cargo.toml`, se quita la línea de `allow-git` en `deny.toml`, se ejecuta `cargo update -p librqbit-utp` y se marca esta decisión como `superseded`. Si `librqbit` publica una versión que ya lo incluya, se retira igual.
Status: active

## AD-73: Filtro por extensión y almacenamiento propio para que solo los videos lleguen al disco

Date: 2026-12-21
Context: el usuario pidió descartar los archivos `.exe`, `.bin` u otros que no sean multimedia, también cuando van en el mismo torrent que un `.mkv`. Hasta ahora se aceptaba cualquier `fileIdx` del addon y, sin él, el archivo más grande de cualquier tipo. Además, `librqbit` 9.1 crea en disco todos los archivos del torrent aunque se elija uno solo, y escribe en ellos los bytes de las piezas que comparten con el elegido.
Alternatives considered:
- A) Elegir solo entre archivos con extensión de video y envolver el almacenamiento de `librqbit` (`VideoOnlyStorage`): los videos van al disco y los bytes ajenos de las piezas compartidas se guardan en memoria, porque hacen falta para comprobar su hash.
- B) Solo elegir bien el archivo (`only_files`). El `.exe` seguiría apareciendo en disco, vacío o con fragmentos.
- C) Reconocer el formato por su contenido. Exige descargar antes de decidir y no evita que se cree el archivo.
Decision: A (pedido del usuario; la forma la propuso el asistente).
- Torrents: lista cerrada de extensiones de video (`domain::is_video_file`); lo desconocido se descarta. Si el addon señala otra cosa, se usa el video más grande; si no hay ninguno, se muestra un error. Antes de descargar se pide siempre la lista de archivos, y los metadatos recibidos se reutilizan al añadir el torrent.
- Direcciones HTTP: lista de extensiones que seguro no son multimedia (`domain::is_known_non_media`), sobre la ruta y `behaviorHints.filename`. Lo desconocido se acepta, porque muchas direcciones válidas no llevan extensión. Estos streams los lee libmpv y la aplicación no los guarda en disco.
- Los bytes descartados tienen un tope de 128 MiB en memoria por torrent; si se supera, el torrent falla.
- `anyhow` pasa a ser dependencia directa de `infra-streaming`: es el tipo de error que exige el trait de `librqbit`. Ya estaba en `Cargo.lock`. Es una excepción a "`anyhow` solo en binarios" (`AGENTS.md` §3), limitada a `storage.rs`; el puerto sigue devolviendo `TorrentError`.
Consequences: cambia de AD-36 la elección "sin `fileIdx`, el archivo más grande". El filtro mira el nombre, no el contenido: un programa renombrado a `.mkv` pasa, pero solo lo lee libmpv como video y nunca se ejecuta. Los subtítulos dentro de un torrent se descartan; la aplicación tampoco los usaba. En un paquete de varios episodios con un `fileIdx` equivocado, el video más grande puede no ser el episodio elegido.
Historial: se retiró (`0d4f2a3`) y se restauró el mismo 2026-12-21, al aclarar el usuario que el filtro se mantiene: "que solo acepte archivos de video", y en raro caso subtítulos. Los subtítulos de los addons y del respaldo (AD-74) no pasan por este filtro.
Integración con AD-72 (2026-12-21): las dos se hicieron a la vez y se contradecían. AD-72 daba un error si el addon pedía un archivo que no es video; aquí se abre el video más grande, y es lo que queda, porque el usuario pidió descartar el programa y reproducir el video. De AD-72 se conserva el aviso de programas; la pausa la retiró AD-77. Los commits `aedc55e` a `209842d` citan AD-73, AD-74 y AD-75 con sus números previos: AD-69, AD-70 y AD-71.
Status: active

## AD-75: Saltar con ceros los trozos dañados que no llegan bien a tiempo

Date: 2026-12-21
Context: `librqbit` rechaza las piezas cuyo hash no coincide y las vuelve a pedir, pero mientras tanto la lectura espera sin límite y nada lo indica fuera del registro. El usuario pidió omitir esa parte sin aceptarla y avisar en pantalla.
Alternatives considered:
- A) Esperar 5 s a que otro equipo la mande bien y, si no llega, entregar ceros hasta el final de la pieza.
- B) Saltarla en cuanto falla. Cortaría escenas que suelen llegar bien enseguida.
- C) Entregar los datos rechazados. El usuario lo descartó.
Decision: A (pedido del usuario; la espera y la forma las propuso el asistente).
- `librqbit` 9.1 no informa de las piezas rechazadas. Se deduce en el almacenamiento propio (AD-73): una pieza leída para comprobarla que se vuelve a escribir, o que sigue faltando tras la espera, se rechazó.
- No se saltan los primeros ni los últimos 16 MiB del archivo: suelen llevar el índice, y sin él el video no abre. Ahí se sigue esperando.
- El aviso sale con la primera pieza rechazada, aunque luego llegue bien. `MediaSource::damage_probe` lo expone sin que la interfaz conozca el motor.
Consequences: una pieza saltada se ve como un corte o imagen rota; con piezas de 2 MiB son unos segundos. No ayuda si la fuente es lenta y no manda datos dañados. El hash prueba que los datos son los del torrent, no que el torrent sea legítimo. Si el mismo torrent ya estaba abierto, la segunda apertura no detecta piezas dañadas.
Cambio del 2026-12-21 (fallo hallado en una revisión): deducir el rechazo porque la pieza se comprobó y sigue faltando saltaba una pieza correcta cuya verificación en disco tardaba más de 5 s, y el reproductor recibía ceros como si fueran el archivo. Ahora el `librqbit` parcheado (AD-78) avisa al almacenamiento cuando un hash no coincide, solo esas piezas se pueden saltar y justo antes de sustituirlas se vuelve a preguntar si la buena ha llegado. La deducción y su prueba desaparecen; la espera de 5 s, los extremos y el aviso se mantienen.
Status: active

## AD-77: Los avisos que no piden decidir no detienen la reproducción

AD-79 retira el aviso sobre programas. Se conserva la notificación cuando se omiten partes de la fuente.

Date: 2026-12-21
Context: con programas en el torrent, la reproducción esperaba en pausa a que el usuario pulsara «Reanudar» (AD-72). El usuario pidió que la película arranque sola: "estoy harto de tener que pulsar Reanudar".
Alternatives considered:
- A) Arrancar solo y avisar con una notificación breve.
- B) Mantener la confirmación. El usuario la descartó.
Decision: A (decisión del usuario del 2026-12-21). Se retira la pausa forzada y `PlaybackInfo.warning`.
- Un torrent con programas muestra «Este torrent trae programas; solo se reproduce el video» arriba a la derecha, una vez por reproducción y durante 6 s. No mueve el foco ni captura clics o teclas, y se ve con los controles ocultos.
- Los trozos dañados (HU-42) usan la misma notificación. Su detección no cambia; su duración baja de 12 a 6 s.
- La protección no cambia: solo se descarga y se abre el video elegido (AD-72, AD-73).
- `VTTVBOX_TEST_SILENT` hace que las pruebas con libmpv real usen `ao=null`.
Consequences: el usuario ya no confirma antes de ver un torrent con programas. Los programas nunca llegan al equipo. El motor sigue dando el nombre del primer programa en `MediaSource::warning`, pero la interfaz no lo muestra. El consentimiento del motor (AD-34) no cambia.
Status: active

## AD-78: Ventana de caché: `librqbit` parcheado en `vendor/` y almacenamiento en anillo

Date: 2026-12-21
Context: un torrent se descargaba entero en `%LOCALAPPDATA%\vttvBox\torrents` (un remux son 60 GB). El usuario aprobó verlo conservando en disco solo una ventana de 4 GB. `librqbit` 9.1.0 adelanta 32 MiB por delante de la lectura y después completa el archivo en orden, y no sabe olvidar una pieza que ya tiene (`ChunkTracker`, y `with_chunk_tracker` es privado).
Alternatives considered:
- A) Copia parcheada de `librqbit` en `vendor/` más un almacenamiento en anillo (`StorageFactory`, API pública): un solo archivo dividido en huecos del tamaño de una pieza; una pieza expulsada deja su hueco a otra. El parche solo permite elegir cuánto se adelanta, olvidar una pieza y no servirla a otros.
- B) Almacenamiento en anillo sin parche. `librqbit` seguiría creyendo que tiene las piezas reutilizadas y entregaría datos de otra. No sirve.
- C) Archivos dispersos y perforar huecos (`FSCTL_SET_ZERO_DATA`). Exige `unsafe` en `infra-streaming` (contra `AGENTS.md` §3), pierde hasta 64 KiB en cada borde sin alinear y solo sirve en Windows.
- D) Cambiar de motor. Rehace AD-34 y AD-36 y mete bibliotecas nativas.
- E) Recrear el torrent cuando se llena el disco. Corta los pares, vuelve a descargar lo que había y un salto atrás lo pierde todo.
Decision: A (propuesta del asistente sobre el objetivo aprobado por el usuario el 2026-12-21).
- El anillo va dentro del almacenamiento de AD-73 (`VideoOnlyStorage`): lo que iba a un archivo de video va al anillo, y los bytes ajenos siguen en memoria. No hay un segundo camino a disco.
- El torrent se añade sin ningún archivo seleccionado: `librqbit` solo pide las piezas de la ventana que va de la posición de cada lectura hacia delante. Un video menor que la ventana sigue bajando entero.
- Reparto del límite: 1/8 por detrás de la lectura; el principio y el final del archivo (cabecera e índice, 16 MiB cada uno como máximo) no se expulsan; 1/16 queda para piezas en vuelo y el resto va por delante, repartido entre las lecturas abiertas.
- Con el anillo lleno sale la pieza usada hace más tiempo que no esté en la ventana de ninguna lectura. Si no hay ninguna, el archivo crece: ese es el único exceso posible.
- Tolerancia sobre el límite: 8 piezas.
- Espacio libre: se deja 1 GiB sin usar. La ventana es el menor entre el ajuste y el espacio libre menos esa reserva; el mínimo es el mayor entre 256 MiB y 32 piezas (o el video entero, si es menor), y sin ese mínimo el torrent no se abre y se dice. Si el disco se llena durante la reproducción, el anillo deja de crecer.
- El archivo del anillo se abre en Windows con borrado al cerrar, así que un cierre brusco no deja datos. En otros sistemas lo borra el siguiente arranque, como hasta ahora.
- El tamaño se elige en Configuración → Privacidad, junto al motor (2, 4, 8 o 16 GB, contados en potencias de 1024). Se guarda por dispositivo con `ManageSettings` (AD-52), lo aplica el caso de uso `Torrents` y vale desde la siguiente apertura.
- Conexiones: con la ventana llena no hay nada que pedir y el par calla. `librqbit` cortaba a los 10 s y reintentaba tras 10 s, 60 s y 6 min; en una prueba local, un salto tras 12 s de pausa tardó 12 s. El motor pide por la API pública 150 s de espera y una señal de vida cada 5 s. Un par que deja de responder a mitad de una pieza tarda ahora hasta 150 s en cortarse; sus piezas las roban los demás.
- Carrera corregida de `librqbit`: mientras se comprobaba el hash de una pieza se podía volver a reservar, y la reserva huérfana se descargaba una y otra vez.
- Dependencia nueva: `fs4` (mantenida, solo para consultar el espacio libre; `std` no lo ofrece).
Medido (2026-12-21, motor en `--release`, sin la aplicación):
- 10 GiB sintéticos (más 1,2 MB de otro archivo delante), piezas de 4 MiB, límite de 4 GiB: máximo real en disco 4096,0 MiB; arranque 610 ms; salto dentro de la ventana 1,8 ms, adelante fuera de ella 187 ms, atrás a algo borrado 152 ms, al final 128 ms y de vuelta 9 ms. Hubo una pausa de 1,5 s en la lectura secuencial.
- Sintel (123 MiB, red real), límite de 48 MiB, 4 ejecuciones: máximo real 48,0 MiB; arranque 2,3 a 4,5 s; adelante 0,2 a 1,9 s; atrás hasta 1,4 s; al final 0,2 a 1,1 s; a algo borrado 0,6 a 2,0 s. Con esa ventana tan pequeña hubo pausas de 1 a 11 s al leer.
Parche: `vendor/librqbit` es la copia de `librqbit` 9.1.0 de crates.io sin `webui/` (licencia Apache-2.0, cada archivo modificado lo dice) con `vendor/librqbit.patch` aplicado; `[patch.crates-io]` la usa. `vendor/README.md` explica cómo regenerarla y comprobar que no difiere en nada más. No se publica ningún fork.
Contradicción registrada (regla del usuario del 2026-12-20): CA-40.1 dice que en el directorio de datos solo se crean archivos de video. Con la ventana solo se crea el archivo del anillo (`.ring`), que solo contiene bytes de video, y la aserción de la prueba de AD-73 pasa a comprobarlo así. El programa del torrent sigue sin llegar al disco. Se preguntó cómo redactar el criterio.
Consequences: actualizar `librqbit` exige volver a aplicar el parche. `cargo audit` y `cargo deny` pueden no avisar sobre un crate por ruta: al actualizar se revisa RustSec a mano. El límite cuenta por torrent; la aplicación reproduce uno a la vez.
Retirada: cuando `librqbit` publique una versión que permita elegir cuánto adelantar y olvidar piezas, se borran `vendor/` y su entrada de `[patch.crates-io]` y se marca esta decisión como `superseded`.
Status: active

## AD-120: Mantener activo el motor de torrents si la persona lo pide

Date: 2026-12-22
Context: AD-34 pedía aceptar el aviso en cada sesión. El usuario lo encontró frustrante y pidió una casilla en el aviso para mantenerlo siempre activo. Contradice la parte «en cada sesión» de AD-34 y CA-07.5. No contradice `AGENTS.md` §6 ni RNF-02: sigue apagado por defecto y solo se enciende con el consentimiento explícito.
Alternatives considered:
- A) Una casilla sin marcar en el aviso, guardada solo al aceptar.
- B) Recordar siempre la primera aceptación. Encendería el motor en sesiones futuras sin que la persona lo haya pedido.
Decision: A (pedido del usuario el 2026-12-22).
- Se guarda por dispositivo (`torrents_always_on` en `settings`, AD-52), como el espacio para streaming, y vale para todos los perfiles.
- El motor se enciende al entrar en un perfil, no en el selector. Cambiar de perfil lo sigue apagando, y el perfil nuevo lo vuelve a encender.
- «Desactivar» retira el permiso guardado. Así no hace falta otro ajuste, y apagarlo a mano no dura solo hasta el siguiente arranque.
- Si no se puede leer lo guardado, se vuelve a preguntar.
Consequences: con la casilla marcada, la aplicación se conecta a redes de torrents en cada sesión aunque no se vea ningún torrent; la casilla y Privacidad dicen que se activa solo. Mientras el motor arranca, el avatar no cambia de perfil, como ya pasaba al activarlo a mano.
Status: active
