> Estado: aprobado
> Última actualización: 2026-12-24
> Modo: new-project

# Arquitectura

## Visión general

El núcleo es una biblioteca en Rust con la lógica del producto, organizada en capas hexagonales. La interfaz, escrita en GPUI, se ejecuta en el mismo proceso y envía acciones al núcleo, que actualiza su estado y lo devuelve. Todo lo que depende de la plataforma (red, almacenamiento, reproductor, metadatos, motor de streaming) está detrás de puertos con adaptadores reemplazables. `stremio-core` va embebido y resuelve el protocolo de addons. El motor de torrents (`librqbit`) va integrado en el mismo proceso, apagado por defecto, y solo se activa con el consentimiento del usuario; no abre puertos de escucha (AD-34). El reproductor se basa en libmpv.

```
ui-gpui  (interfaz GPUI; raíz de composición)
   │  acciones →   ← estado
   ▼
application  (casos de uso, puertos)  ──► domain (entidades)
   ▲
   │ implementan los puertos
infra-addons │ infra-streaming │ infra-meta │ infra-player │ infra-store
(stremio-core) (módulo opcional) (TMDB)       (libmpv)       (SQLite)
```

## Partes interesadas y preocupaciones

Según ISO/IEC/IEEE 42010. La lista la propuso el asistente a partir de `00-contexto.md` y la aprobó el usuario el 2026-12-18.

| Parte interesada | Preocupaciones | Vista que las responde |
| --- | --- | --- |
| Espectador | reproducir la mayoría de formatos, elegir audio y subtítulos, no perder la aplicación si un addon falla | ejecución |
| Equipo de desarrollo (dos personas) | capas reemplazables, pruebas sin red, portar a otros sistemas | lógica |
| Autores de addons (terceros) | compatibilidad con el protocolo de Stremio sin tocar el núcleo | lógica |
| Titulares de derechos y revisión legal | neutralidad: sin addons incluidos, sin proxy ni caché de streams, módulo de torrents opcional | despliegue |
| TMDB (proveedor de metadatos) | atribución y límites de uso de su API | lógica |

## Vistas

- **Lógica:** el diagrama de la visión general y la sección Límites. Muestra las capas, los puertos y qué adaptador implementa cada uno.
- **Ejecución:** la interfaz y el núcleo corren en un solo proceso con flujo unidireccional (acciones hacia el núcleo, estado hacia la interfaz). libmpv corre dentro de ese proceso. En Windows dibuja con la tarjeta gráfica en una superficie que se compone debajo de la interfaz, sin pasar por la CPU (AD-157, AD-158), o en una ventana propia debajo de la principal si la persona lo elige (HU-120); si no se puede, y en los demás sistemas, dibuja en una textura de GPUI (AD-11). El motor de torrents, si el usuario lo activa, corre en el mismo proceso y entrega los datos a libmpv por llamadas de lectura, sin HTTP ni puertos (AD-34).
- **Despliegue:** primer objetivo, Windows x86_64. Se distribuye el binario de la aplicación y `libmpv-2.dll` enlazada dinámicamente (AD-11). Ningún addon viene en la instalación, y el motor de torrents viene apagado (RNF-02, AD-34).

## Límites

- **`domain`:** entidades puras (título, stream, subtítulo, perfil). No conoce red, disco, reproductor ni interfaz.
- **`application`:** casos de uso y puertos (`MetadataProvider`, `Player`, almacenamiento, acceso a addons y motor de torrents). No conoce ninguna implementación concreta.
- **`infra-addons`:** adaptador de `stremio-core`; implementa `Env` para cada plataforma.
- **`infra-streaming`:** motor de torrents con `librqbit` dentro del proceso (AD-34): lo enciende y apaga, abre el archivo de un torrent y lo entrega como fuente de lectura con salto. Sin servidor HTTP ni puertos de escucha.
- **`infra-meta`:** adaptadores de TMDB y TheIntroDB.
- **`infra-player`:** puerto del reproductor con backend libmpv. Único lugar, junto con las integraciones nativas de la interfaz, donde se permite `unsafe`.
- **`infra-store`:** persistencia local de perfiles, addons, preferencias del dispositivo y listas por perfil.
- **`ui-gpui`:** interfaz y raíz de composición. No contiene lógica de negocio.

## Convenciones

- Dirección de dependencias: `domain` ← `application` ← `infra-*` ← `ui-gpui`.
- La interfaz solo habla con `application`; las dependencias concretas se enlazan en `ui-gpui`.
- Errores con `thiserror` en bibliotecas y sin `unwrap()` fuera de pruebas.
- Las reglas completas de código y de CI están en `AGENTS.md`.

## Decisiones

Índice de decisiones, la más reciente al final. Aplican a toda la aplicación, no solo a este corte. Las reemplazadas se conservan con su historia.

- [AD-01](features/primera-prueba-de-reproduccion/decisiones.md#ad-01-capas-hexagonales-con-flujo-de-datos-unidireccional) Capas hexagonales con flujo de datos unidireccional
- [AD-02](features/primera-prueba-de-reproduccion/decisiones.md#ad-02-usar-stremio-core-como-motor-de-addons) Usar `stremio-core` como motor de addons (reemplazada)
- [AD-03](features/primera-prueba-de-reproduccion/decisiones.md#ad-03-núcleo-compartido-con-interfaz-nativa-por-plataforma) Núcleo compartido con interfaz nativa por plataforma (reemplazada)
- [AD-04](features/primera-prueba-de-reproduccion/decisiones.md#ad-04-frontera-entre-núcleo-e-interfaz-con-c-abi-y-estado-serializado) Frontera entre núcleo e interfaz con C ABI y estado serializado (reemplazada)
- [AD-05](features/primera-prueba-de-reproduccion/decisiones.md#ad-05-reproductor-detrás-de-un-puerto-con-backend-nativo-del-sistema) Reproductor detrás de un puerto con backend nativo del sistema (reemplazada)
- [AD-06](features/primera-prueba-de-reproduccion/decisiones.md#ad-06-política-de-licencias-de-dependencias) Política de licencias de dependencias (reemplazada por AD-35)
- [AD-07](features/primera-prueba-de-reproduccion/decisiones.md#ad-07-tmdb-como-adaptador-de-metadatos-detrás-de-un-puerto) TMDB como adaptador de metadatos detrás de un puerto
- [AD-08](features/primera-prueba-de-reproduccion/decisiones.md#ad-08-compatibilidad-con-un-servidor-de-streaming-externo-instalado-por-el-usuario) Compatibilidad con un servidor de streaming externo instalado por el usuario (reemplazada)
- [AD-09](features/primera-prueba-de-reproduccion/decisiones.md#ad-09-compatibilidad-con-proveedores-de-terceros-mediante-addons-sin-incluir-ninguno) Compatibilidad con proveedores de terceros mediante addons, sin incluir ninguno
- [AD-10](features/primera-prueba-de-reproduccion/decisiones.md#ad-10-interfaz-en-gpui-como-interfaz-principal-y-nativa) Interfaz en GPUI como interfaz principal y nativa
- [AD-11](features/primera-prueba-de-reproduccion/decisiones.md#ad-11-reproductor-basado-en-libmpv-compilado-con-licencia-lgpl) Reproductor basado en libmpv, compilado con licencia LGPL (la condición LGPL la retira AD-35)
- [AD-12](features/primera-prueba-de-reproduccion/decisiones.md#ad-12-stremio-core-embebido-y-stream-server-como-módulo-opcional) `stremio-core` embebido y `stream-server` como módulo opcional (reemplazada por AD-34)
- [AD-13](features/primera-prueba-de-reproduccion/decisiones.md#ad-13-solo-dos-ramas-trabajo-directo-en-develop-y-pull-request-a-main) Solo dos ramas: trabajo directo en `develop` y pull request a `main`
- [AD-14](features/primera-prueba-de-reproduccion/decisiones.md#ad-14-retirar-los-rulesets-de-github-mientras-el-repositorio-sea-privado) Retirar los rulesets de GitHub mientras el repositorio sea privado (reemplazada por AD-132)
- [AD-15](features/primera-prueba-de-reproduccion/decisiones.md#ad-15-dependencias-del-workspace-para-hu-01-con-cliente-http-bloqueante-y-tls-del-sistema) Dependencias del workspace para HU-01, con cliente HTTP bloqueante y TLS del sistema (aprobada)
- [AD-16](features/primera-prueba-de-reproduccion/decisiones.md#ad-16-las-listas-salen-de-las-populares-de-tmdb-primera-página-en-español-de-españa) Las listas salen de las populares de TMDB, primera página, en español de España (aprobada)
- [AD-17](features/primera-prueba-de-reproduccion/decisiones.md#ad-17-se-descartan-los-títulos-sin-póster-nombre-o-sinopsis) Se descartan los títulos sin póster, nombre o sinopsis (aprobada)
- [AD-18](features/primera-prueba-de-reproduccion/decisiones.md#ad-18-la-clave-de-tmdb-se-lee-de-la-variable-de-entorno-tmdb_api_key-y-admite-clave-v3-o-token-v4) La clave de TMDB se lee de `TMDB_API_KEY` y admite clave v3 o token v4 (aprobada)
- [AD-19](features/primera-prueba-de-reproduccion/decisiones.md#ad-19-atribución-de-tmdb-con-texto-en-el-pie-de-la-ventana-principal-sin-logotipo-por-ahora) Atribución de TMDB con texto en el pie de la ventana principal, sin logotipo por ahora (aprobada)
- [AD-20](features/primera-prueba-de-reproduccion/decisiones.md#ad-20-cargo-deny-evalúa-solo-windows-x86_64-y-linux-x86_64) `cargo deny` evalúa solo Windows x86_64 y Linux x86_64 (aprobada)
- [AD-21](features/primera-prueba-de-reproduccion/decisiones.md#ad-21-addons-instalados-en-sqlite-empaquetado-en-el-directorio-de-datos-del-usuario) Addons instalados en SQLite empaquetado, en el directorio de datos del usuario (propuesta)
- [AD-22](features/primera-prueba-de-reproduccion/decisiones.md#ad-22-stremio-core-de-upstream-solo-con-su-transporte-http-de-addons-y-un-env-propio) `stremio-core` de upstream, solo con su transporte HTTP de addons y un `Env` propio (propuesta)
- [AD-23](features/primera-prueba-de-reproduccion/decisiones.md#ad-23-streams-de-una-película-con-el-id-de-imdb-de-tmdb-y-una-petición-propia-sin-resource-de-stremio-core) Streams de una película con el id de IMDb de TMDB y una petición propia, sin `resource()` de `stremio-core`
- [AD-24](features/primera-prueba-de-reproduccion/decisiones.md#ad-24-reproductor-sobre-libmpv-cargado-en-ejecución-con-dibujo-por-software-sincronizado-con-mpv) Reproductor sobre libmpv cargado en ejecución, con dibujo por software sincronizado con mpv
- [AD-25](features/primera-prueba-de-reproduccion/decisiones.md#ad-25-distinguir-una-conexión-lenta-de-una-estable-para-la-espera-a-un-addon) Distinguir una conexión lenta de una estable para la espera a un addon (aprobada e implementada; CA-03.5/CA-03.6 pendientes de observación)
- [AD-26](features/primera-prueba-de-reproduccion/decisiones.md#ad-26-las-capturas-de-evidencia-se-versionan-sin-recortar) Las capturas de evidencia se versionan sin recortar (reemplazada por AD-138)
- [AD-27](features/primera-prueba-de-reproduccion/decisiones.md#ad-27-número-sin-decisión-registrada) Número sin decisión registrada
- [AD-28](features/primera-prueba-de-reproduccion/decisiones.md#ad-28-subtítulos-que-ofrece-cada-stream-reconstruida) Subtítulos que ofrece cada stream (reconstruida, por confirmar)
- [AD-29](features/primera-prueba-de-reproduccion/decisiones.md#ad-29-servidor-de-imágenes-configurable-para-medir-la-conexión-reconstruida) Servidor de imágenes configurable para medir la conexión (reconstruida, por confirmar)
- [AD-30](features/primera-prueba-de-reproduccion/decisiones.md#ad-30-compilación-de-desarrollo-sin-información-de-depuración-completa-y-con-el-enlazador-lld) Compilación de desarrollo sin información de depuración completa y con el enlazador LLD
- [AD-31](features/streams-por-torrent/decisiones.md#ad-31-el-módulo-de-torrents-es-stream-server-en-rust-para-uso-personal) El módulo de torrents es `stream-server` en Rust, para uso personal (reemplazada por AD-34)
- [AD-32](features/series-por-episodios/decisiones.md#ad-32-temporadas-episodios-e-id-de-imdb-de-una-serie-desde-tmdb-y-streams-con-el-id-de-episodio-del-protocolo) Temporadas, episodios e id de IMDb de una serie desde TMDB, y streams con el id de episodio del protocolo (propuesta)
- [AD-33](features/series-por-episodios/decisiones.md#ad-33-la-serie-se-abre-en-una-vista-propia-que-conserva-la-temporada-elegida-y-el-episodio-reutiliza-la-vista-de-streams-y-reproducción) La serie se abre en una vista propia que conserva la temporada elegida, y el episodio reutiliza la vista de streams y reproducción (propuesta)
- [AD-34](features/streams-por-torrent/decisiones.md#ad-34-motor-de-torrents-integrado-en-el-proceso-con-librqbit-y-lectura-directa-desde-libmpv) Motor de torrents integrado en el proceso con `librqbit` y lectura directa desde libmpv
- [AD-35](features/streams-por-torrent/decisiones.md#ad-35-la-licencia-no-limita-la-elección-de-dependencias) La licencia no limita la elección de dependencias
- [AD-36](features/streams-por-torrent/decisiones.md#ad-36-forma-del-motor-de-torrents-en-el-código) Forma del motor de torrents en el código: `StreamSource`, `MediaSource`, protocolo `vttvbox://`
- [AD-37](features/streams-por-torrent/decisiones.md#ad-37-librqbit-utp-fijado-temporalmente-a-un-commit-corregido-de-upstream) `librqbit-utp` fijado temporalmente a un commit corregido de upstream (se retira al publicarse una versión compatible con `ringbuf` 0.5.2 o posterior)
- [AD-38](features/interfaz-adaptativa/decisiones.md#ad-38-dirección-visual-e-interacción-de-la-interfaz-adaptativa) Dirección visual e interacción de la interfaz adaptativa
- [AD-39](features/interfaz-adaptativa/decisiones.md#ad-39-conciliación-de-los-mockups-con-los-requisitos-vigentes) Conciliación de los mockups con los requisitos vigentes (aprobación parcial)
- [AD-40](features/interfaz-adaptativa/decisiones.md#ad-40-revisión-independiente-de-v2-hecha-por-claude-sonnet-en-lugar-de-codex) Revisión independiente de V2 hecha por Claude Sonnet en lugar de Codex
- [AD-41](features/interfaz-adaptativa/decisiones.md#ad-41-vía-del-mando-para-hu-13-winmm-y-xinput-con-windows-sys) Vía del mando para HU-13: WinMM y XInput con `windows-sys`
- [AD-42](features/interfaz-adaptativa/decisiones.md#ad-42-controles-del-reproductor-para-el-hito-m2-banda-translúcida-sin-desenfoque) Controles del reproductor para el hito M2: banda translúcida sin desenfoque
- [AD-43](features/interfaz-adaptativa/decisiones.md#ad-43-vistas-existentes-en-la-raíz-de-ui-gpui-y-revisores-de-hu-11-y-hu-14) Vistas existentes en la raíz de ui-gpui y revisores de HU-11 y HU-14
- [AD-44](features/interfaz-adaptativa/decisiones.md#ad-44-acciones-de-navegación-de-hu-11-cuatro-move-sin-tab-una-ventana-foco-inicial) Acciones de navegación de HU-11: cuatro `Move*`, sin Tab, una ventana, foco inicial
- [AD-45](features/addons-completos/decisiones.md#ad-45-las-capacidades-que-faltan-de-los-addons-van-en-una-feature-nueva-como-propuestas) Las capacidades que faltan de los addons van en una feature nueva, como propuestas
- [AD-46](features/addons-completos/decisiones.md#ad-46-posible-revisión-de-ad-28-por-hu-36) Posible revisión de AD-28 por HU-36 (propuesta)
- [AD-47](features/interfaz-adaptativa/decisiones.md#ad-47-el-plan-se-reorganiza-en-una-pista-de-backend-previa-y-una-de-frontend) El plan se reorganiza en una pista de backend previa y una de frontend
- [AD-48](features/interfaz-adaptativa/decisiones.md#ad-48-soporte-de-pruebas-de-gpui-para-la-navegación) Soporte de pruebas de GPUI para la navegación
- [AD-49](features/interfaz-adaptativa/decisiones.md#ad-49-perfiles-locales-y-migraciones-sqlite) Perfiles locales y migraciones SQLite
- [AD-50](features/interfaz-adaptativa/decisiones.md#ad-50-convenciones-de-ratón-de-hu-12-resaltado-único-fila-con-botones-solo-para-el-ratón) Convenciones de ratón de HU-12
- [AD-51](features/interfaz-adaptativa/decisiones.md#ad-51-saltos-precisos-y-controles-de-audio-en-el-puerto-del-reproductor) Saltos precisos y controles de audio en el puerto del reproductor
- [AD-52](features/interfaz-adaptativa/decisiones.md#ad-52-modo-de-pantalla-como-preferencia-del-dispositivo) Modo de pantalla como preferencia del dispositivo
- [AD-53](features/interfaz-adaptativa/decisiones.md#ad-53-selector-de-perfiles-de-hu-23-raíz-de-la-ventana-avatares-y-flujo) Selector de perfiles de HU-23: raíz de la ventana, avatares y flujo
- [AD-54](features/interfaz-adaptativa/decisiones.md#ad-54-géneros-paginación-y-destacado-de-tmdb) Géneros, paginación y destacado de TMDB
- [AD-55](features/interfaz-adaptativa/decisiones.md#ad-55-favoritos-y-pendientes-por-perfil) Favoritos y pendientes por perfil
- [AD-56](features/interfaz-adaptativa/decisiones.md#ad-56-progreso-e-historial-por-perfil) Progreso e historial por perfil
- [AD-57](features/interfaz-adaptativa/decisiones.md#ad-57-fichas-de-películas-y-series-desde-tmdb) Fichas de películas y series desde TMDB
- [AD-58](features/interfaz-adaptativa/decisiones.md#ad-58-colecciones-por-perfil) Colecciones por perfil
- [AD-59](features/interfaz-adaptativa/decisiones.md#ad-59-búsqueda-de-títulos-en-tmdb) Búsqueda de títulos en TMDB
- [AD-60](features/interfaz-adaptativa/decisiones.md#ad-60-diálogo-de-fuentes-sobre-la-ficha) Diálogo de fuentes sobre la ficha
- [AD-61](features/interfaz-adaptativa/decisiones.md#ad-61-barra-lateral-compacta-de-hu-09-destinos-y-pantallas-existentes) Barra lateral compacta de HU-09
- [AD-62](features/interfaz-adaptativa/decisiones.md#ad-62-configuración-por-secciones-de-hu-27) Configuración por secciones de HU-27
- [AD-63](features/interfaz-adaptativa/decisiones.md#ad-63-modo-televisión-y-selector-de-modo-de-hu-10) Modo televisión y selector de modo de HU-10
- [AD-64](features/interfaz-adaptativa/decisiones.md#ad-64-addons-con-aviso-previo-y-campo-de-texto-de-hu-28) Addons con aviso previo y campo de texto de HU-28
- [AD-65](features/interfaz-adaptativa/decisiones.md#ad-65-catálogo-de-películas-y-series-y-tarjeta-de-póster-de-hu-21) Catálogo de Películas y Series y tarjeta de póster de HU-21
- [AD-66](features/interfaz-adaptativa/decisiones.md#ad-66-pantalla-de-búsqueda-y-teclado-en-pantalla-de-hu-22) Pantalla de búsqueda y teclado en pantalla de HU-22
- [AD-67](features/interfaz-adaptativa/decisiones.md#ad-67-ficha-de-película-de-hu-16) Ficha de película de HU-16
- [AD-68](features/interfaz-adaptativa/decisiones.md#ad-68-inicio-de-hu-15) Inicio de HU-15
- [AD-69](features/interfaz-adaptativa/decisiones.md#ad-69-el-foco-por-teclado-y-mando-desplaza-la-página) El foco por teclado y mando desplaza la página
- [AD-70](features/interfaz-adaptativa/decisiones.md#ad-70-fichas-con-la-foto-a-sangre-completa) Fichas con la foto a sangre completa
- [AD-71](features/interfaz-adaptativa/decisiones.md#ad-71-ficha-de-serie-tarjetas-de-episodio-foco-de-partida-y-continuar) Ficha de serie: tarjetas de episodio, foco de partida y «Continuar»
- [AD-72](features/interfaz-adaptativa/decisiones.md#ad-72-reproducción-que-espera-datos-lectura-por-adelantado-aviso-de-carga-gpu-y-1080p) Reproducción que espera datos: lectura por adelantado, aviso de carga, GPU y 1080p
- [AD-73](features/streams-por-torrent/decisiones.md#ad-73-filtro-por-extensión-y-almacenamiento-propio-para-que-solo-los-videos-lleguen-al-disco) Filtro por extensión y almacenamiento propio para que solo los videos lleguen al disco
- [AD-74](features/addons-completos/decisiones.md#ad-74-opensubtitles-v3-como-servicio-de-subtítulos-de-respaldo) OpenSubtitles v3 como servicio de subtítulos de respaldo
- [AD-76](features/addons-completos/decisiones.md#ad-76-lista-de-fuentes-por-semillas-sin-errores-por-addon-y-solo-a-quien-declara-streams) Lista de fuentes por semillas, sin errores por addon y solo a quien declara streams
- [AD-77](features/streams-por-torrent/decisiones.md#ad-77-los-avisos-que-no-piden-decidir-no-detienen-la-reproducción) Los avisos que no piden decidir no detienen la reproducción
- [AD-75](features/streams-por-torrent/decisiones.md#ad-75-saltar-con-ceros-los-trozos-dañados-que-no-llegan-bien-a-tiempo) Saltar con ceros los trozos dañados que no llegan bien a tiempo
- [AD-78](features/streams-por-torrent/decisiones.md#ad-78-ventana-de-caché-librqbit-parcheado-en-vendor-y-almacenamiento-en-anillo) Ventana de caché de torrents: `librqbit` parcheado en `vendor/` y almacenamiento en anillo

- [AD-79](features/interfaz-adaptativa/decisiones.md#ad-79-vocabulario-y-avisos-de-la-interfaz) Vocabulario y avisos de la interfaz
- [AD-80](features/interfaz-adaptativa/decisiones.md#ad-80-las-fuentes-llegan-addon-a-addon-sin-mover-la-fila) Las fuentes llegan addon a addon sin mover la fila

- [AD-81](features/proveedor-de-metadatos/decisiones.md) Cinemeta por defecto y TMDB opcional con credencial personal (sustituida por AD-168)
- [AD-82](features/proveedor-de-metadatos/decisiones.md#ad-82-relacionados-calculados-con-cinemeta) Relacionados calculados con Cinemeta (retirada por AD-168)
- [AD-83](features/proveedor-de-metadatos/decisiones.md#ad-83-fotos-del-reparto-desde-wikidata-y-wikimedia-commons) Fotos del reparto desde Wikidata y Wikimedia Commons (retirada por AD-168)
- [AD-84](features/proveedor-de-metadatos/decisiones.md#ad-84-imágenes-de-catálogo-guardadas-en-disco) Imágenes de catálogo guardadas en disco
- [AD-85](features/primera-prueba-de-reproduccion/decisiones.md#ad-85-la-compilación-descarga-libmpv-si-falta) La compilación descarga libmpv si falta
- [AD-86](features/interfaz-adaptativa/decisiones.md#ad-86-controles-habituales-solo-con-icono) Controles habituales solo con icono
- [AD-87](features/interfaz-adaptativa/decisiones.md#ad-87-botones-de-icono-sin-caja-y-foco-fino-solo-con-teclado-o-mando) Botones de icono sin caja y foco fino solo con teclado o mando
- [AD-88](features/interfaz-adaptativa/decisiones.md#ad-88-página-neutra-y-degradado-corto-bajo-la-foto) Página neutra y degradado corto bajo la foto
- [AD-89](features/interfaz-adaptativa/decisiones.md#ad-89-inicio-continuo-por-género) Inicio continuo por género
- [AD-90](features/interfaz-adaptativa/decisiones.md#ad-90-elegir-fuente-como-panel-lateral-de-filas-cortas) Elegir fuente como panel lateral de filas cortas
- [AD-91](features/interfaz-adaptativa/decisiones.md#ad-91-la-atribución-de-los-metadatos-solo-va-en-acerca-de) La atribución de los metadatos solo va en Acerca de
- [AD-92](features/interfaz-adaptativa/decisiones.md#ad-92-menú-de-configuración-sin-cajas-y-secciones-con-cabecera) Menú de Configuración sin cajas y secciones con cabecera
- [AD-93](features/interfaz-adaptativa/decisiones.md#ad-93-bloques-de-carga-con-la-forma-del-contenido) Bloques de carga con la forma del contenido
- [AD-94](features/interfaz-adaptativa/decisiones.md#ad-94-ayudas-según-teclado-xbox-o-playstation) Ayudas según teclado, Xbox o PlayStation
- [AD-95](features/interfaz-adaptativa/decisiones.md#ad-95-clics-sobre-el-vídeo) Clics sobre el vídeo
- [AD-96](features/interfaz-adaptativa/decisiones.md#ad-96-un-solo-panel-lateral-para-elegir) Un solo panel lateral para elegir
- [AD-97](features/interfaz-adaptativa/decisiones.md#ad-97-posición-fija-de-la-navegación-y-tamaño-mínimo) Posición fija de la navegación y tamaño mínimo
- [AD-98](features/interfaz-adaptativa/decisiones.md#ad-98-filtros-en-marfil-y-teclado-en-pantalla-solo-con-mando-en-escritorio) Filtros en marfil y teclado en pantalla solo con mando en Escritorio
- [AD-99](features/interfaz-adaptativa/decisiones.md#ad-99-idioma-preferente-y-filtro-de-las-fuentes) Idioma preferente y filtro de las fuentes
- [AD-100](features/interfaz-adaptativa/decisiones.md#ad-100-la-pista-de-audio-se-elige-antes-de-leer-el-medio) La pista de audio se elige antes de leer el medio
- [AD-101](features/interfaz-adaptativa/decisiones.md#ad-101-las-preferencias-de-fuentes-son-de-cada-perfil) Las preferencias de fuentes son de cada perfil
- [AD-102](features/idioma-de-fuentes/decisiones.md#ad-102-un-interruptor-para-todo-lo-del-idioma) Un interruptor para todo lo del idioma
- [AD-103](features/idioma-de-fuentes/decisiones.md#ad-103-doblada-y-subtitulada-en-cada-fuente) Doblada y subtitulada en cada fuente
- [AD-104](features/interfaz-adaptativa/decisiones.md#ad-104-ondas-y-foto-del-título-mientras-carga-el-vídeo) Ondas y foto del título mientras carga el vídeo
- [AD-105](features/idioma-de-fuentes/decisiones.md#ad-105-idioma-de-audio-por-perfil) Idioma de audio por perfil
- [AD-106](features/idioma-de-fuentes/decisiones.md#ad-106-comprobar-el-idioma-leyendo-el-principio-del-vídeo) Comprobar el idioma leyendo el principio del vídeo
- [AD-107](features/idioma-de-fuentes/decisiones.md#ad-107-audio-y-subtítulos-por-separado-en-el-perfil) Audio y subtítulos por separado en el perfil
- [AD-108](features/idioma-de-fuentes/decisiones.md#ad-108-unión-de-las-dos-versiones-del-idioma-de-las-fuentes) Unión de las dos versiones del idioma de las fuentes
- [AD-109](features/interfaz-adaptativa/decisiones.md#ad-109-continuar-viendo-abre-la-ficha) «Continuar viendo» abre la ficha
- [AD-110](features/idioma-de-fuentes/decisiones.md#ad-110-varios-idiomas-a-la-vez-y-listas-largas-fluidas) Varios idiomas a la vez y listas largas fluidas
- [AD-111](features/idioma-de-fuentes/decisiones.md#ad-111-dos-opciones-de-español-sin-castellano) Dos opciones de español, sin «Castellano»
- [AD-112](features/proveedor-de-metadatos/decisiones.md#ad-112-último-inicio-guardado-en-disco) Último Inicio guardado en disco
- [AD-113](features/addons-completos/decisiones.md#ad-113-lista-de-addons-en-un-archivo-json) Lista de addons en un archivo JSON
- [AD-118](features/interfaz-adaptativa/decisiones.md#ad-118-un-solo-lenguaje-para-lo-elegido-y-las-acciones) Un solo lenguaje para lo elegido y las acciones
- [AD-114](features/interfaz-adaptativa/decisiones.md#ad-114-tipografía-iconos-avatares-y-grises) Tipografía, iconos, avatares y grises
- [AD-115](features/interfaz-adaptativa/decisiones.md#ad-115-icono-de-la-aplicación) Icono de la aplicación
- [AD-116](features/interfaz-adaptativa/decisiones.md#ad-116-una-sola-barra-de-navegación-para-los-dos-modos) Una sola barra de navegación para los dos modos
- [AD-117](features/interfaz-adaptativa/decisiones.md#ad-117-la-marca-solo-en-acerca-de) La marca solo en Acerca de
- [AD-119](features/interfaz-adaptativa/decisiones.md#ad-119-la-barra-también-a-un-lado) La barra también a un lado
- [AD-120](features/streams-por-torrent/decisiones.md#ad-120-mantener-activo-el-motor-de-torrents-si-la-persona-lo-pide) Mantener activo el motor de torrents si la persona lo pide
- [AD-121](features/proveedor-de-metadatos/decisiones.md#ad-121-imágenes-guardadas-por-título-y-decodificadores-optimizados-en-desarrollo) Imágenes guardadas por título y decodificadores optimizados en desarrollo
- [AD-122](features/interfaz-adaptativa/decisiones.md#ad-122-huella-de-la-última-fuente-usada) Huella de la última fuente usada
- [AD-123](features/interfaz-adaptativa/decisiones.md#ad-123-addons-y-torrents-en-una-sola-sección) Addons y torrents en una sola sección
- [AD-124](features/interfaz-adaptativa/decisiones.md#ad-124-esperar-45-segundos-a-un-addon-también-con-buena-conexión) Esperar 45 segundos a un addon también con buena conexión
- [AD-125](features/interfaz-adaptativa/decisiones.md#ad-125-un-anillo-de-foco-de-25-px-para-todo) Un anillo de foco de 2,5 px para todo
- [AD-126](features/addons-completos/decisiones.md#ad-126-subtítulos-de-los-addons-instalados) Subtítulos de los addons instalados
- [AD-127](features/addons-completos/decisiones.md#ad-127-catálogos-de-los-addons-en-películas-y-series) Catálogos de los addons en Películas y Series
- [AD-128](features/interfaz-adaptativa/decisiones.md#ad-128-seguir-con-la-misma-fuente-al-cambiar-de-episodio) Seguir con la misma fuente al cambiar de episodio
- [AD-129](features/interfaz-adaptativa/decisiones.md#ad-129-continuar-viendo-reproduce-la-última-fuente) «Continuar viendo» reproduce la última fuente
- [AD-130](features/interfaz-adaptativa/decisiones.md#ad-130-el-siguiente-episodio-empieza-al-terminar-el-vídeo) El siguiente episodio empieza al terminar el vídeo
- [AD-131](features/interfaz-adaptativa/decisiones.md#ad-131-transiciones-más-largas-donde-ayudan-a-orientarse) Transiciones más largas donde ayudan a orientarse
- [AD-132](features/gobierno-del-repositorio/decisiones.md#ad-132-protecciones-de-github-activas-con-el-repositorio-público) Protecciones de GitHub activas con el repositorio público
- [AD-133](features/gobierno-del-repositorio/decisiones.md#ad-133-flujo-continuo-basado-en-kanban-sin-límite-de-historias-en-curso) Flujo continuo basado en Kanban, sin límite de historias en curso
- [AD-134](features/gobierno-del-repositorio/decisiones.md#ad-134-estándares-de-ingeniería-en-una-tabla-con-uso-concreto) Estándares de ingeniería en una tabla con uso concreto
- [AD-135](features/gobierno-del-repositorio/decisiones.md#ad-135-títulos-de-pull-request-como-frase-sin-prefijo) Títulos de pull request como frase, sin prefijo
- [AD-136](features/gobierno-del-repositorio/decisiones.md#ad-136-ci-en-cada-push-a-develop-y-herramientas-fijadas) CI en cada push a `develop` y herramientas fijadas
- [AD-137](features/gobierno-del-repositorio/decisiones.md#ad-137-skill-groundwork-obligatoria-y-repositorio-al-día-antes-de-trabajar) Skill `groundwork` obligatoria y repositorio al día antes de trabajar
- [AD-138](features/gobierno-del-repositorio/decisiones.md#ad-138-retirar-las-capturas-con-títulos-comerciales) Retirar las capturas con títulos comerciales
- [AD-139](features/orden-en-la-documentacion/decisiones.md#ad-139-la-ci-descarga-el-comprobador-de-groundwork-en-un-commit-fijo) La CI descarga el comprobador de groundwork en un commit fijo
- [AD-140](features/documentacion-del-codigo/decisiones.md#ad-140-documentación-obligatoria-en-lo-que-se-usa-fuera-de-su-módulo) Documentación obligatoria en lo que se usa fuera de su módulo
- [AD-141](features/carpetas-de-cada-sistema/decisiones.md#ad-141-separar-los-datos-de-la-caché-en-linux-y-macos) Separar los datos de la caché en Linux y macOS
- [AD-142](features/modo-portable/decisiones.md#ad-142-una-carpeta-junto-al-ejecutable-activa-el-modo-portable) Una carpeta junto al ejecutable activa el modo portable
- [AD-143](features/ubicacion-de-los-archivos/decisiones.md#ad-143-lo-descargado-va-siempre-en-una-subcarpeta-propia-y-marcada) Lo descargado va siempre en una subcarpeta propia y marcada
- [AD-144](features/modo-portable/decisiones.md#ad-144-un-cambio-de-carpeta-se-termina-solo-en-el-equipo-donde-se-pidió) Un cambio de carpeta se termina solo en el equipo donde se pidió
- [AD-145](features/omitir-intros/decisiones.md#ad-145-theintrodb-da-los-tiempos-de-las-intros) TheIntroDB da los tiempos de las intros
- [AD-146](features/ubicacion-de-los-archivos/decisiones.md#ad-146-el-espacio-para-imágenes-se-elige-en-almacenamiento) El espacio para imágenes se elige en Almacenamiento
- [AD-147](features/perfiles-de-la-casa/decisiones.md#ad-147-diez-perfiles-como-máximo-comprobados-al-crear) Diez perfiles como máximo, comprobados al crear
- [AD-148](features/perfiles-de-la-casa/decisiones.md#ad-148-avatares-de-blobatar-dibujados-por-la-aplicación) Avatares de blobatar dibujados por la aplicación
- [AD-149](features/proveedor-de-metadatos/decisiones.md#ad-149-tarjetas-de-proveedor-y-qué-otros-proveedores-sirven) Tarjetas de proveedor y qué otros proveedores sirven
- [AD-150](features/interfaz-adaptativa/decisiones.md#ad-150-la-acción-que-elimina-no-es-marfil) La acción que elimina no es marfil
- [AD-151](features/gobierno-del-repositorio/decisiones.md#ad-151-licencia-polyform-noncommercial-100) Licencia PolyForm Noncommercial 1.0.0
- [AD-152](features/perfiles-de-la-casa/decisiones.md#ad-152-el-avatar-de-la-barra-solo-mueve-los-ojos-y-se-apaga-en-rendimiento) El avatar de la barra solo mueve los ojos, y se apaga en Rendimiento
- [AD-153](features/listas-propias/decisiones.md#ad-153-listas-m3u-aportadas-por-la-persona) Listas M3U aportadas por la persona (propuesta, sin decidir)
- [AD-154](features/calidad-de-video/decisiones.md#ad-154-el-tope-de-1080p-queda-como-respaldo) El tope de 1080p queda como respaldo cuando no hay vídeo por GPU
- [AD-155](features/optimizacion-del-dibujo/decisiones.md#ad-155-la-medida-sale-de-un-script-y-de-un-contador-en-la-aplicación) La medida sale de un script y de un contador en la aplicación
- [AD-156](features/gobierno-del-repositorio/decisiones.md#ad-156-las-maquetas-no-se-suben-al-repositorio) Las maquetas no se suben al repositorio
- [AD-157](features/calidad-de-video/decisiones.md#ad-157-el-vídeo-por-gpu-usa-composición-y-la-vía-se-elige-en-configuración) El vídeo por GPU usa composición, y la vía se elige en Configuración
- [AD-158](features/calidad-de-video/decisiones.md#ad-158-copia-modificada-del-dibujante-de-gpui-para-windows) Copia modificada del dibujante de GPUI para Windows
- [AD-159](features/calidad-de-video/decisiones.md#ad-159-raw-window-handle-como-dependencia-directa-en-windows) `raw-window-handle` como dependencia directa en Windows
- [AD-160](features/calidad-de-video/decisiones.md#ad-160-los-textos-de-configuración-son-técnicos-y-no-mencionan-el-código) Los textos de Configuración son técnicos y no mencionan el código
- [AD-161](features/optimizacion-del-dibujo/decisiones.md#ad-161-el-uso-del-equipo-se-lee-con-las-api-de-windows-desde-la-interfaz) El uso del equipo se lee con las API de Windows, desde la interfaz
- [AD-162](features/interfaz-adaptativa/decisiones.md#ad-162-el-mando-elige-en-el-reproductor-y-cambia-de-sección) El mando elige en el reproductor y cambia de sección
- [AD-163](features/interfaz-adaptativa/decisiones.md#ad-163-los-mandos-de-nintendo-switch-tienen-su-propio-mapa) Los mandos de Nintendo Switch tienen su propio mapa
- [AD-164](features/prueba-de-fuentes/decisiones.md#ad-164-probar-una-fuente-es-recibir-su-principio) Probar una fuente es recibir su principio
- [AD-165](features/primera-prueba-de-reproduccion/decisiones.md#ad-165-una-libmpv-sin-lua-se-acepta) Una libmpv sin Lua se acepta
- [AD-166](features/primera-prueba-de-reproduccion/decisiones.md#ad-166-el-medio-se-declara-abierto-con-sus-pistas-ya-leídas) El medio se declara abierto con sus pistas ya leídas
- [AD-167](features/primera-prueba-de-reproduccion/decisiones.md#ad-167-gpui-se-compila-con-wayland-y-x11) GPUI se compila con Wayland y X11
- [AD-168](features/proveedor-de-metadatos/decisiones.md#ad-168-tmdb-como-único-proveedor-con-la-clave-integrada) TMDB como único proveedor, con la clave integrada
- [AD-169](features/gobierno-del-repositorio/decisiones.md#ad-169-la-clave-de-tmdb-se-guarda-como-secreto-de-github-actions) La clave de TMDB se guarda como secreto de GitHub Actions
- [AD-170](features/prueba-de-fuentes/decisiones.md#ad-170-las-que-no-cargan-se-pueden-quedar-tras-las-probadas) Las que no cargan se pueden quedar tras las probadas
