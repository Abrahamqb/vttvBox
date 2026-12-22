# AD-81 Cinemeta y TMDB opcional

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

Aprobada por el usuario el 2026-12-21. Sustituye, en «Lo que Cinemeta no da» de AD-81, que no haya recomendaciones.

- Con Cinemeta activo, la aplicación las calcula detrás del puerto `RelatedProvider`. TMDB no lo usa: su adaptador no lo implementa y la ficha no cambia.
- Por cada protagonista que declara Cinemeta (hasta 3) se busca su nombre en el catálogo del mismo tipo. La búsqueda no trae reparto ni sinopsis, así que se descartan sin pedir nada el propio título, los repetidos, los que no tienen portada y los que llevan el nombre de la persona en el título, y solo se lee la ficha de los 4 primeros que quedan de cada uno. Esa ficha ya hacía falta para la sinopsis y la identidad, y de ella sale el filtro por reparto.
- Lo que falte hasta 12 sale de la primera página del género principal, usando solo las tarjetas que ya traen identidad y sinopsis: una petición.
- Como mucho son 16 peticiones por título. El resultado se guarda en memoria durante la sesión; un fallo total no se guarda.
- A Cinemeta se le envían nombres de actores que él mismo declaró y el género; no sale nada de la persona.
- El encabezado con Cinemeta es «También te puede gustar».
