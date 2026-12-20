> Estado: aprobado
> Última actualización: 2026-12-20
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
- El motor está apagado al abrir la aplicación, siempre: se activa con un aviso que el usuario acepta, en cada sesión.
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
Consequences: se pueden usar dependencias con cualquier licencia, incluidas GPL y AGPL. Si el proyecto se publica, la licencia del propio proyecto tendrá que ser compatible con las de sus dependencias; nadie lo comprueba automáticamente. `cargo deny` sigue revisando avisos de seguridad, crates prohibidos y orígenes.
Status: active
