> Estado: aprobado
> Última actualización: 2026-12-25
> Modo: new-feature

# HU-46 Elegir proveedor de metadatos

Retirada el 2026-12-25: la sustituye HU-123 (AD-168).

Como espectador quiero explorar sin configurar una clave y poder usar mi propia credencial de TMDB.

- CA-46.1 En un dispositivo nuevo, también con TMDB_API_KEY presente, Inicio, catálogo, búsqueda, fichas e imágenes funcionan con Cinemeta. No se instala ningún addon ni se contacta con TMDB, tampoco al medir la conexión.
- CA-46.2 El adaptador solo consume el manifiesto, catalog y meta, descarta identidades inconsistentes y tolera campos opcionales ausentes.
- CA-46.3 La biblioteca, las colecciones y el progreso conservan la identidad del título al reabrir y al cambiar de proveedor, también lo guardado con TMDB antes de la actualización. Las fuentes usan IMDb y, en series, temporada y episodio. Ninguna fila existente se pierde al migrar.
- CA-46.4 En Configuración se puede elegir proveedor, introducir una clave v3 o token v4 enmascarado, validarlo antes de guardarlo, sustituirlo y borrarlo. Una clave rechazada conserva el estado anterior.
- CA-46.5 El proveedor elegido persiste. Cambiarlo renueva la sesión de catálogo sin datos anteriores. TMDB muestra su atribución cuando se usa.
- CA-46.6 Con Cinemeta no se pinta lo que no tiene datos y no se pide ninguna imagen a TMDB.
- CA-46.7 Configuración → Catálogo solo ofrece lo que aplica: una tarjeta por proveedor (HU-106) y «Quitar clave guardada» con una clave en el almacén del sistema (la de TMDB_API_KEY no cuenta). El botón y la nota de la clave dicen qué pasa en cada estado.
- CA-46.8 Con Cinemeta los géneros de los filtros y de las fichas se ven en español; las peticiones siguen usando el nombre original y un género desconocido se muestra tal cual.
- CA-46.9 Las entidades HTML básicas de los textos de Cinemeta se ven como su carácter, decodificadas una sola vez.
- CA-46.10 «Quitar clave guardada» pregunta antes de borrar y dice qué cambia. El foco empieza en «Cancelar»; «Cancelar» y Atrás conservan la clave, y solo «Quitar clave» la borra.

# HU-47 También te puede gustar

Retirada el 2026-12-25: la sustituye HU-123 (AD-168).

Como espectador con Cinemeta quiero ver otros títulos relacionados en la ficha, sin configurar una clave.

- CA-47.1 Con Cinemeta, la ficha de una película o de una serie muestra «También te puede gustar» con hasta 12 títulos del mismo tipo: primero los que salen al buscar a sus protagonistas y los tienen en su reparto, y después los del género principal.
- CA-47.2 La lista no contiene el propio título, ni repetidos, ni títulos sin portada o sinopsis, ni resultados que llevan el nombre del protagonista en el título (documentales sobre la persona).
- CA-47.3 La ficha se pinta igual de pronto que antes; la fila llega después sin mover el foco ni desplazar lo que ya estaba. Si la persona cambia de ficha, la respuesta tardía no aparece en la otra.
- CA-47.4 Si la búsqueda falla, tarda o no da nada, no hay aviso ni sección vacía.
- CA-47.5 Con TMDB la ficha conserva «Más como esta» con las recomendaciones de TMDB.

# HU-48 Fotos del reparto

Retirada el 2026-12-25: la sustituye HU-123 (AD-168).

Como espectador con Cinemeta quiero ver quién actúa, con su foto y sabiendo de dónde sale.

- CA-48.1 Con Cinemeta, los protagonistas que declara van primero y en su orden. Tienen foto si su nombre, sin distinguir mayúsculas ni acentos, es el de una sola persona del reparto de ese título en Wikidata.
- CA-48.2 El reparto se completa hasta 6 con personas de ese reparto que tienen foto. Quien no la tiene conserva la inicial.
- CA-48.3 Autor, licencia y enlace a la licencia de cada foto mostrada se abren desde «Créditos de las fotos» con ratón, teclado y mando, como texto sin HTML. Una foto sin licencia utilizable no se muestra.
- CA-48.4 La ficha se pinta igual de pronto que antes; el reparto llega después, antes que los relacionados, sin mover el foco ni desplazar lo que ya estaba. Si la persona cambia de ficha, la respuesta tardía no aparece en la otra.
- CA-48.5 Si Wikidata o Commons fallan, tardan o no dan nada, no hay aviso y la ficha queda como sin ellos.
- CA-48.6 Con TMDB no se consulta Wikidata ni Commons.

# HU-49 Portadas guardadas en el dispositivo

Como espectador quiero que las portadas que ya vi se guarden, para que no se descarguen otra vez cada vez que abro el programa.

- CA-49.1 Una imagen de catálogo (portada, fondo, miniatura de episodio o retrato de TMDB) queda guardada en el dispositivo en cuanto se descarga para mostrarse. Al cerrar y volver a abrir el programa se lee de ahí y no se vuelve a descargar.
- CA-49.2 Las imágenes guardadas ocupan como máximo el espacio elegido, 512 MB si no se ha elegido ninguno. Al llegar al tope, las nuevas reemplazan a las que llevan más tiempo sin verse.
- CA-49.3 Una imagen descargada hace más de 180 días se borra al volver a usar el programa y se descarga de nuevo si hace falta.
- CA-49.4 Una respuesta que no es una imagen no se guarda. Si no se puede leer o escribir en el disco, las imágenes se descargan como antes, sin aviso.
- CA-49.5 En Configuración → Almacenamiento (HU-103) se elige el espacio entre 128 MB, 256 MB, 512 MB y 1 GB, con ratón, teclado y mando. La elección persiste al reabrir, y bajarla libera el espacio en el momento.
- CA-49.6 Una portada ya guardada se muestra en cuanto se conoce su título, sin esperar a la medida de la conexión ni a que terminen otras descargas.
- CA-49.7 Desde la segunda apertura, Inicio muestra en cuanto se entra las populares, el destacado y sus fotos de la última vez, sin esperar a la red. Al llegar las listas nuevas reemplazan a las guardadas y el destacado que se ve se conserva si sigue entre ellas. Sin conexión se queda lo guardado; una clave rechazada se avisa igual. Lo guardado hace más de 180 días no se usa.
- CA-49.8 Cada imagen se guarda con un nombre que lleva su peso. Antes de pedirla a la web se busca; si está y pesa lo que dice, se usa. (Cambiado el 2026-12-25 por AD-168: el nombre con ID de IMDb era solo de MetaHub.)
- CA-49.9 En la ficha de un título y en los episodios, las imágenes guardadas se muestran antes de descargar las que faltan.

# HU-106 Entender qué proveedor se elige

Retirada el 2026-12-25: la sustituye HU-123 (AD-168).

Como espectador quiero ver los proveedores como opciones comparables, para elegir sin leer un párrafo.

- CA-106.1 Configuración → Catálogo muestra una tarjeta por proveedor con su logotipo o su nombre, el idioma de los textos y si pide clave. La que está en uso se distingue por algo más que el color.
- CA-106.2 Elegir Cinemeta la pone en uso con una sola acción. Elegir TMDB con una clave guardada también; sin clave, abre el campo para pegarla, que antes no se ve.
- CA-106.3 Una clave rechazada se explica junto al campo y el proveedor en uso no cambia.
- CA-106.4 Con clave guardada se puede cambiar y quitar, y quitarla sigue preguntando antes.
- CA-106.5 Todo se alcanza con teclado y mando, y el lector de pantalla recibe el nombre de cada proveedor y si está en uso.

Estado: implementada, sin verificar (2026-12-24): faltan elegir TMDB, una clave rechazada, un mando y un lector de pantalla. Decisión AD-149.

# HU-123 Catálogo de TMDB sin configurar nada

Como espectador quiero abrir la aplicación y ver el catálogo en español sin conseguir una clave.

- CA-123.1 La versión publicada, en un equipo sin clave ni `.env`, muestra Inicio, Películas, Series, búsqueda y fichas con datos de TMDB.
- CA-123.2 La aplicación no contacta con Cinemeta, MetaHub, Wikidata ni Wikimedia, y no los ofrece en ninguna pantalla.
- CA-123.3 Lo guardado antes con Cinemeta (favoritos, colecciones y progreso) sigue en su sitio, con portada, y abre su ficha.
- CA-123.4 Los títulos de los catálogos de addons muestran la portada de TMDB. Uno que TMDB no tenga sale sin portada.
- CA-123.5 Configuración → Catálogo dice qué clave se usa y permite poner una propia, que se valida antes de guardarla, cambiarla y quitarla. Una clave rechazada se explica junto al campo y no cambia nada.
- CA-123.6 Quitar la clave propia pregunta antes y vuelve a la de la aplicación. Sin ninguna clave, la aplicación sigue abierta y dice dónde ponerla.
- CA-123.7 «Acerca de» muestra el logotipo de TMDB y el aviso que piden sus términos.
- CA-123.8 La clave no está en ningún archivo versionado ni aparece en el registro de la aplicación.

Estado: implementada, sin verificar (2026-12-25): falta observar los criterios `blocked` de `docs/04-calidad.md`. Decisión AD-168.
