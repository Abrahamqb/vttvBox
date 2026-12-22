# HU-46 Elegir proveedor de metadatos

Como espectador quiero explorar sin configurar una clave y poder usar mi propia credencial de TMDB.

- CA-46.1 En un dispositivo nuevo, también con TMDB_API_KEY presente, Inicio, catálogo, búsqueda, fichas e imágenes funcionan con Cinemeta. No se instala ningún addon ni se contacta con TMDB, tampoco al medir la conexión.
- CA-46.2 El adaptador solo consume el manifiesto, catalog y meta, descarta identidades inconsistentes y tolera campos opcionales ausentes.
- CA-46.3 La biblioteca, las colecciones y el progreso conservan la identidad del título al reabrir y al cambiar de proveedor, también lo guardado con TMDB antes de la actualización. Las fuentes usan IMDb y, en series, temporada y episodio. Ninguna fila existente se pierde al migrar.
- CA-46.4 En Configuración se puede elegir proveedor, introducir una clave v3 o token v4 enmascarado, validarlo antes de guardarlo, sustituirlo y borrarlo. Una clave rechazada conserva el estado anterior.
- CA-46.5 El proveedor elegido persiste. Cambiarlo renueva la sesión de catálogo sin datos anteriores. TMDB muestra su atribución cuando se usa.
- CA-46.6 Con Cinemeta no se pinta lo que no tiene datos y no se pide ninguna imagen a TMDB.
- CA-46.7 Configuración → Catálogo solo ofrece lo que aplica: «Usar Cinemeta» con TMDB en uso y «Quitar clave guardada» con una clave en el almacén del sistema (la de TMDB_API_KEY no cuenta). El botón y la nota de la clave dicen qué pasa en cada estado.
- CA-46.8 Con Cinemeta los géneros de los filtros y de las fichas se ven en español; las peticiones siguen usando el nombre original y un género desconocido se muestra tal cual.
- CA-46.9 Las entidades HTML básicas de los textos de Cinemeta se ven como su carácter, decodificadas una sola vez.
