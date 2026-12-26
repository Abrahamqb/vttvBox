> Estado: aprobado
> Última actualización: 2026-12-25
> Modo: new-feature

# AD-81 Cinemeta y TMDB opcional

**Estado** Sustituida por AD-168 (2026-12-25), salvo la identidad de los títulos sin número de TMDB.

El usuario aprobó el 2026-12-21 la excepción a AD-35, AGENTS.md y RNF-02. Cinemeta es el proveedor inicial. Solo se interpreta el manifiesto https://v3-cinemeta.strem.io/manifest.json de com.linvo.cinemeta para catalog y meta. Se ignoran addon_catalog, repositorios, addons, streams, enlaces y subtítulos. No figura en instalados. AD-74 se mantiene independiente.

Se revisan AD-07, AD-16, AD-18, AD-19, AD-32, AD-54, AD-57 y AD-59. Las referencias anteriores a TMDB en historias de catálogo, fichas, búsqueda y episodios aplican al elegirlo. Cinemeta ofrece sus propios idiomas, géneros y paginación. El dispositivo recuerda el proveedor en SQLite. La clave personal se valida antes de reemplazarla y se guarda en el almacén de credenciales del sistema mediante GPUI. TMDB_API_KEY sigue siendo alternativa sin selección implícita. Borrar la clave administrada vuelve a Cinemeta y deja intacto el entorno.

### Identidad de los títulos

`Title.id` sigue siendo un número y vale lo mismo en los dos proveedores, para conservar AD-55 y AD-56:

- Si Cinemeta declara `moviedb_id`, ese es el identificador, el mismo que usa TMDB.
- La búsqueda de Cinemeta no lo declara (comprobado el 2026-12-21: 0 de 20 resultados), así que se consulta la ficha de cada resultado nuevo, todas a la vez, y se recuerda.
- Si ni la ficha lo declara, la identidad sale del número de IMDb en un rango que TMDB no usa (a partir de 2^62). Los dos espacios no se pueden confundir. El título funciona igual con Cinemeta sin consultar TMDB. Con TMDB elegido, ese título se busca en TMDB por su IMDb (`find`).
- Límite: con TMDB elegido, un título con identidad derivada de IMDb sale en las listas de TMDB con su número de TMDB, así que allí no muestra la marca de favorito y se puede guardar dos veces. Con los datos reales observados Cinemeta siempre declaró `moviedb_id` en la ficha.
- La primera identidad que recibe un título se conserva. La relación con IMDb vive en la tabla `metadata_ids` (migración 9), que no toca las filas existentes.
- Lo guardado con TMDB antes de existir el índice (la situación de quien usa hoy `TMDB_API_KEY`) se reconoce al abrirlo: se busca su nombre en Cinemeta, que entiende títulos en español, y solo vale la ficha que declara ese mismo identificador. Su portada de TMDB se sustituye en pantalla por la de MetaHub, sin reescribir la base.

### Quien ya usaba TMDB

Tras actualizar, el catálogo abre con Cinemeta, también con `TMDB_API_KEY` en `.env`. En Configuración → Catálogo, «Activar TMDB» con el campo vacío usa esa clave sin volver a escribirla. La clave del entorno no se copia al almacén del sistema. «Quitar clave guardada» vuelve a Cinemeta y deja intacto el entorno.

### Red

El servicio redirige entre `v3-cinemeta.strem.io`, `cinemeta-catalogs.strem.io` y `cinemeta-live.strem.io`, y las imágenes entre `images.metahub.space` y `live.metahub.space`. Solo se sigue un salto HTTPS que se quede en su lista, con los límites de 2 MiB y 10 s de siempre. El proveedor recibe la IP, las consultas y los identificadores pedidos.

### Lo que Cinemeta no da

- Textos y géneros en inglés.
- Miniaturas de episodios: `episodes.metahub.space` redirige a las imágenes de TMDB, así que no se piden. La tarjeta muestra el número.
- Retratos y personajes del reparto, y recomendaciones. Lo que no tiene datos no se pinta.
- shortcut: una ficha de más de 2 MiB (una telenovela diaria de décadas) no carga; si aparece el caso, subir el límite solo para fichas.
- shortcut: la medición de la conexión usa la foto grande y algunas pesan menos de lo que hace falta para medir; entonces se asume estable, como cuando no hay medida.

### Dependencias

No hay dependencias nuevas. La clave usa el almacén de credenciales que ya trae GPUI (en Windows, la entrada `zed:url=vttvBox/metadata/tmdb`; el prefijo lo pone GPUI), sin `unsafe` propio. `wiremock` y `tokio`, ya usadas en el repositorio, pasan a ser dependencias de prueba de `ui-gpui`.

Antes de distribuir queda pendiente revisar las condiciones y atribuciones de Cinemeta y MetaHub.

### Géneros en español (2026-12-21)

El usuario aprobó traducir los géneros de Cinemeta. Sustituye lo dicho arriba sobre géneros en inglés: las sinopsis y los títulos siguen en inglés, y los géneros se ven en español con los nombres que da TMDB en `es-ES` cuando hay equivalente. La traducción es solo de presentación: a Cinemeta se le pide cada género por su nombre original y los identificadores no cambian.

# AD-82 Relacionados calculados con Cinemeta

**Estado** Retirada por AD-168 (2026-12-25).

Aprobada por el usuario el 2026-12-21. Sustituye, en «Lo que Cinemeta no da» de AD-81, que no haya recomendaciones.

- Con Cinemeta activo, la aplicación las calcula detrás del puerto `RelatedProvider`. TMDB no lo usa: su adaptador no lo implementa y la ficha no cambia.
- Por cada protagonista que declara Cinemeta (hasta 3) se busca su nombre en el catálogo del mismo tipo. La búsqueda no trae reparto ni sinopsis, así que se descartan sin pedir nada el propio título, los repetidos, los que no tienen portada y los que llevan el nombre de la persona en el título, y solo se lee la ficha de los 4 primeros que quedan de cada uno. Esa ficha ya hacía falta para la sinopsis y la identidad, y de ella sale el filtro por reparto.
- Lo que falte hasta 12 sale de la primera página del género principal, usando solo las tarjetas que ya traen identidad y sinopsis: una petición.
- Como mucho son 16 peticiones por título. El resultado se guarda en memoria durante la sesión; un fallo total no se guarda.
- A Cinemeta se le envían nombres de actores que él mismo declaró y el género; no sale nada de la persona.
- El encabezado con Cinemeta es «También te puede gustar».

# AD-83 Fotos del reparto desde Wikidata y Wikimedia Commons

**Estado** Retirada por AD-168 (2026-12-25).

Aprobada por el usuario el 2026-12-21. Sustituye, en «Lo que Cinemeta no da» de AD-81, que no haya retratos. CA-46.6 sigue siendo cierto: no se pide ninguna imagen a TMDB.

### Cuándo y qué se envía

Solo con Cinemeta, detrás del puerto `PortraitProvider` (adaptador en `infra-meta`). A Wikidata se le envía el identificador de IMDb del título, validado como `tt` y cifras; a Commons, nombres de archivo; a los servidores de miniaturas, la dirección que dio Commons. No sale nada de la persona. Los tres ven su dirección IP. Se manda el User-Agent genérico `desktop-media-player/1.0`, solo en estas peticiones. La política de Wikimedia pide además un contacto: no se ha puesto ninguno y sin él puede aplicar su cuota más baja (10 peticiones por minuto). Queda por decidir qué contacto dar antes de distribuir.

### Servicios

- Consultas: `https://query-next.wikidata.org/sparql`, el servicio nuevo al que Wikidata pide migrar. El anterior empieza a degradarse en febrero de 2027 y se apaga en junio. La documentación no dice qué nombre quedará después, así que la dirección está en un solo sitio.
- Fotos: `https://commons.wikimedia.org/w/api.php`, miniaturas en `thumb.wikimedia.org` o `upload.wikimedia.org`. Listas cerradas de servidores y de redirecciones, con 2 MiB de límite y 4 s de plazo.
- Con un 429, o un 503 con `Retry-After`, no se insiste ni se vuelve a preguntar hasta que pase el plazo.

### A quién se le pone foto

La coincidencia es de nombre completo tras quitar mayúsculas y acentos, dentro del reparto (`P161`) del título que tiene ese `P345`, y solo si la persona es única. Sin coincidencia no hay foto: nunca se aproxima. El relleno hasta 6 se ordena por el número de wikis que hablan de la persona, porque el orden de `P161` no sirve. No se muestran las personas sin nombre en inglés, español o común, ni se indica personaje.

### Licencias y créditos

Una foto es utilizable si Commons declara su licencia con enlace HTTPS a Creative Commons, GNU, Art Libre o la propia Commons; las de dominio público sin enlace remiten a su página de archivo. Si exige atribución y no hay autor, no se muestra. El autor sale del campo de atribución del archivo o, si no hay, del de autor, sin etiquetas HTML. «Créditos de las fotos» lista nombre, autor y licencia, con «Ver licencia» y «Ver original», y avisa de que las fotos se ven recortadas.

### Peticiones y memoria

Por título: una consulta a Wikidata, una a Commons y hasta 6 miniaturas, de una en una. El resultado, con sus fotos, se guarda en memoria durante la sesión; un fallo no se guarda.

### Orden en pantalla

El reparto se aplica de una vez y siempre antes que los relacionados, que van debajo: así nada de lo ya pintado se desplaza. Si Wikimedia tarda, los relacionados esperan como mucho sus reintentos.

# AD-84 Imágenes de catálogo guardadas en disco

Pedida por el usuario el 2026-12-21 (HU-49). El mismo día el usuario pidió poder elegir el tope en Configuración, 512 MB por defecto y reemplazar primero lo que lleva más tiempo sin verse. Las otras opciones (128 MB, 256 MB y 1 GB) son del asistente.

- El puerto `ImageCache` está en `application` y `BrowseCatalog::poster` lo consulta antes que al proveedor. Todas las pantallas piden ahí sus imágenes, así que ninguna cambia. El adaptador `DiskImages` está en `infra-store`.
- Las imágenes son archivos en la carpeta `images`, junto a la base de datos, y no filas de SQLite; el espacio elegido sí se guarda en `settings` (AD-52): borrar una fila no reduce el archivo de la base, y así la carpeta se puede eliminar sin perder perfiles ni biblioteca.
- La fecha de modificación es la de descarga y la de acceso, que se escribe a mano, la del último uso. No hace falta un índice en disco (desde AD-121 hay uno en memoria). Al pasar del tope se borra hasta el 90 %, para no limpiar con cada imagen nueva. Dos ventanas del programa abiertas a la vez no se ven entre sí y pueden pasarse del tope hasta la siguiente limpieza.
- Caducan a los 180 días porque los términos de la API de TMDB prohíben guardar lo obtenido de ella más de 6 meses (consultados el 2026-12-21). La limpieza corre con la primera imagen de cada sesión. Se aplica igual a las de MetaHub.
- Esos términos piden también borrar lo guardado al dejar de usar la API. Quitar la clave no borra todavía las imágenes: queda pendiente antes de distribuir.
- La caché es del dispositivo, no de cada perfil, y no depende del proveedor: la portada de un título guardado con TMDB que se vio con Cinemeta puede seguir siendo la de MetaHub al volver a TMDB, hasta que caduque.
- Desde el 2026-12-22 las rejillas, Inicio y Buscar miran primero el disco, fuera del cupo de descargas y sin esperar a la medida de AD-25, que solo afecta a la red (CA-49.6). El usuario vio que lo guardado tardaba como lo nuevo. Las dos listas de Inicio se piden a la vez.
- No se guardan en disco las fotos de Wikimedia (AD-83), que siguen en memoria. Las listas y fichas de Inicio sí se guardan desde el 2026-12-22 (AD-112); las demás no.
- No contradice la regla de neutralidad de `AGENTS.md` §6: son imágenes de metadatos en el dispositivo del usuario, no streams ni servidores propios.

# AD-112 Último Inicio guardado en disco

Pedida por el usuario el 2026-12-22: con las imágenes ya guardadas, la segunda apertura seguía unos 5 segundos en bloques esperando las listas. Cambia lo que decía AD-84, que dejaba las listas y fichas fuera del disco.

- El puerto `HomeCache` está en `application` y el adaptador `DiskHome` en `infra-store`. Es un archivo JSON por proveedor (`home-cinemeta.json`, `home-tmdb.json`) junto a la base de datos: se reemplaza entero y se puede borrar sin perder perfiles ni biblioteca. `infra-store` usa ahora `serde`, que ya estaba en el espacio de trabajo.
- Contiene las dos listas de populares y, de las fichas de los destacados y de «Continuar viendo», el título, la foto de fondo, los géneros y la duración. Las filas por género se siguen pidiendo a la red.
- Al abrir se muestra lo guardado y siempre se piden las listas y fichas nuevas. Solo se escribe cuando todo es de esa sesión: la fecha del archivo vale para todo lo que contiene, y a los 180 días se borra, como las imágenes, por los términos de TMDB.
- Si la red falla se conserva lo guardado, sin mensaje; Inicio no lo vuelve a intentar hasta abrir el catálogo otra vez. CA-15.8 queda para cuando no hay nada guardado. Una clave rechazada sí muestra el error: ocultarlo dejaría a la persona sin saber por qué falla el resto.
- El archivo es del dispositivo, no de cada perfil: si dos perfiles se alternan, las fotos de «Continuar viendo» del otro se piden otra vez. El archivo incluye esos títulos, igual que la base de datos.
- Quitar la clave de TMDB no borra este archivo todavía, igual que las imágenes: queda pendiente antes de distribuir.

# AD-121 Imágenes guardadas por título y decodificadores optimizados en desarrollo

Pedida por el usuario el 2026-12-23: las portadas guardadas tardaban como si vinieran de la web, y pidió guardarlas con el ID de IMDb y buscarlas por nombre, tamaño y peso.

- Medido en su equipo: las 108 imágenes de su Inicio ya estaban en el disco, y leer las 411 guardadas tardó como mucho 0,5 s. Lo lento era decodificarlas en la compilación de desarrollo: 94 ms por portada y 928 ms por foto de fondo, contra 5 y 48 ms en `--release`. Además se leían de una en una.
- `[profile.dev]` optimiza `image`, `image-webp`, `zune-core`, `zune-jpeg` y `gpui`, que compila dentro de sí parte de los decodificadores. Por la ruta real de `gpui`, con solo los decodificadores optimizados, una portada tardaba 172 ms en JPEG y 30 ms en WebP; al optimizar también `gpui`, 2,3 y 7,5 ms. Es una excepción a AD-30: compilar todo eso una vez tardó 13 min en el equipo del usuario; después no se repite, porque son dependencias.
- El archivo se llama `{ID de IMDb}_{tipo}-{tamaño}_{peso}.img`. `live.metahub.space` da otra imagen del mismo título y lleva `live-` delante del tipo. Las de TMDB siguen con el hash de su dirección, que no dice el ID de IMDb; pedirlo costaría una consulta por título.
- El peso se compara con el del archivo, no con el del servidor: preguntárselo sería usar la red, que es lo que se evita. Si no coincide, la imagen está dañada y se descarga otra vez.
- Al primer uso de la sesión se recorre la carpeta y queda un índice en memoria, así que saber que una imagen falta no toca el disco. Los archivos anteriores se renombran, sin descargarlos.
- Las guardadas que se ven se leen a la vez y se pintan juntas. En la ficha y en los episodios van delante de las que se descargan.
- Las listas de Películas, Series y los géneros se siguen pidiendo a la red: hasta que llegan no se sabe qué portadas buscar. Solo Inicio guarda las suyas (AD-112).

# AD-149 Tarjetas de proveedor y qué otros proveedores sirven

**Estado** Sustituida por AD-168 (2026-12-25): con un solo proveedor no hay tarjetas.

Pedida por el usuario el 2026-12-24: no entendía el selector y pidió buscar más proveedores gratuitos.

- Cada proveedor es una tarjeta que se elige. La clave de TMDB solo aparece al necesitarla. Sustituye la presentación de CA-46.4 y CA-46.7; validar, guardar, sustituir y borrar la clave no cambia.
- Un proveedor completo tiene que dar películas y series y reconocer el identificador de IMDb, porque de él dependen las fuentes y la biblioteca (AD-81).

Candidatos comprobados el 2026-12-24:

| Candidato | Clave | Contenido | IMDb | Condiciones | Resultado |
|---|---|---|---|---|---|
| Wikidata | no | películas y series | sí: 100 de 100 populares; nombre en español en 75 y artículo en la Wikipedia en español en 87 | CC0 en los datos, CC BY-SA en los textos de Wikipedia | No es un catálogo, pero puede poner en español lo que da Cinemeta. Ya se consulta para las fotos (AD-83) |
| TVmaze | no | solo series, en inglés | sí: 15 de 15 | CC BY-SA con enlace a TVmaze | Sin películas ni lista de populares, y no añade nada a Cinemeta |
| AniList | no | anime | no lo da | gratis hasta 150 dólares de ingresos al mes | Sin IMDb no hay fuentes. Depende de HU-38 |
| Kitsu | no | anime | no lo da | no se encontraron condiciones oficiales | Descartado por eso |
| Jikan | no | anime | no lo da | lee MyAnimeList sin afiliación | No respondió en dos intentos. Descartado |

- Ningún candidato puede ser hoy un tercer proveedor completo. Lo recomendado es completar Cinemeta con Wikidata y Wikipedia, para tener textos en español sin clave. Necesita la aprobación del usuario y su propia historia, porque amplía a quién se consulta.

# AD-168 TMDB como único proveedor, con la clave integrada

Pedida por el usuario el 2026-12-25: quitar Cinemeta por completo, usar TMDB por defecto e integrar su clave en la versión publicada. Sustituye a AD-81, AD-82, AD-83 y AD-149.

### Por qué

- Los términos de Stremio (consultados el 2026-12-25) permiten acceder a los metadatos solo para usar sus servicios y prohíben extraerlos por medios automáticos. No nombran Cinemeta, y no se encontró ningún permiso para aplicaciones de terceros.
- TMDB es gratis para uso no comercial con atribución. Un uso comercial exige un acuerdo escrito con TMDB.

### La clave

- Orden: la que guarda la persona en el almacén del sistema, `TMDB_API_KEY` en el entorno o en `.env`, y la integrada.
- `infra-meta/build.rs` integra `TMDB_API_KEY`, del entorno o del `.env` de la raíz, solo al compilar con `--release`. En desarrollo se lee al abrir la aplicación. El valor no se versiona.
- No se ofusca: la clave se puede sacar del ejecutable o del tráfico propio, y ofuscarla no lo impide.
- Riesgo aceptado por el usuario: si alguien abusa de la clave, TMDB puede desactivarla y deja de funcionar en todas las copias instaladas. La salida es publicar una versión con otra clave; mientras tanto vale una clave propia. Según el foro de TMDB, el límite de peticiones es por IP; su documentación no lo aclara.
- Una versión compilada sin clave funciona igual y pide una en Configuración → Catálogo.

### Qué se retira

- El cliente de Cinemeta, las imágenes de MetaHub, los relacionados calculados (HU-47), las fotos de Wikimedia (HU-48) y la elección de proveedor. La ficha de TMDB ya trae recomendaciones y retratos.
- El puerto `MetadataStore`. La tabla `metadata_ids` y el ajuste `metadata_source` quedan en la base sin usarse: borrarlos no aporta nada y no se podría deshacer.
- El último Inicio de Cinemeta guardado en el equipo se borra al abrir.

### Lo que ya estaba guardado

- Todas las instalaciones pasan a TMDB, también las que habían elegido Cinemeta. Favoritos, colecciones y progreso no se tocan.
- Un título sin número de TMDB conserva su identidad de AD-81 y se busca en TMDB por su IMDb.
- Una portada guardada con la dirección de MetaHub se pide a TMDB por el IMDb que lleva esa dirección, sin reescribir la base. Las de los catálogos de addons se piden igual, con la dirección interna `imdb:tt…` (cambia lo que decía AD-126 sobre MetaHub). Cuesta una consulta por portada nueva; después sale del disco.

### Atribución

«Acerca de» muestra el logotipo de TMDB y el aviso con la redacción de sus términos. Cambia lo que decía AD-39 sobre no incluir el logotipo: los términos exigen usarlo y su página de atribución publica los archivos.
