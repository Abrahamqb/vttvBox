# HU-46 Elegir proveedor de metadatos

Como espectador quiero explorar sin configurar una clave y poder usar mi propia credencial de TMDB.

- CA-46.1 En un dispositivo nuevo, también con TMDB_API_KEY presente, Inicio, catálogo, búsqueda, fichas e imágenes funcionan con Cinemeta. No se instala ningún addon ni se contacta con TMDB, tampoco al medir la conexión.
- CA-46.2 El adaptador solo consume el manifiesto, catalog y meta, descarta identidades inconsistentes y tolera campos opcionales ausentes.
- CA-46.3 La biblioteca y el progreso conservan la identidad por tipo e ID de TMDB al reabrir y cambiar de proveedor. Los streams usan IMDb y, para series, temporada y episodio.
- CA-46.4 En Configuración se puede elegir proveedor, introducir una clave v3 o token v4 enmascarado, validarlo antes de guardarlo, sustituirlo y borrarlo. Una clave rechazada conserva el estado anterior.
- CA-46.5 El proveedor elegido persiste. Cambiarlo renueva la sesión de catálogo sin datos anteriores. TMDB muestra su atribución cuando se usa.
