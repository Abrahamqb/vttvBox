# AD-81 Cinemeta y TMDB opcional

El usuario aprobó el 2026-12-21 la excepción a AD-35, AGENTS.md y RNF-02. Cinemeta es el proveedor inicial. Solo se interpreta el manifiesto https://v3-cinemeta.strem.io/manifest.json de com.linvo.cinemeta para catalog y meta. Se ignoran addon_catalog, repositorios, addons, streams, enlaces y subtítulos. No figura en instalados. AD-74 se mantiene independiente.

Se revisan AD-07, AD-16, AD-18, AD-19, AD-32, AD-54, AD-57 y AD-59. Las referencias anteriores a TMDB en historias de catálogo, fichas, búsqueda y episodios aplican al elegirlo. Cinemeta ofrece sus propios idiomas, géneros y paginación. El dispositivo recuerda el proveedor en SQLite. La clave personal se valida antes de reemplazarla y se guarda en el almacén de credenciales del sistema mediante GPUI. TMDB_API_KEY sigue siendo alternativa sin selección implícita. Borrar la clave administrada vuelve a Cinemeta y deja intacto el entorno.

Para conservar AD-55 y AD-56, la identidad sigue siendo tipo e ID de TMDB. Se guarda aparte la relación explícita entre moviedb_id e IMDb para fuentes, subtítulos y episodios. No se convierten números de IMDb a claves locales. Se omiten tarjetas sin correspondencia segura. Una entrada antigua sin correspondencia conserva sus datos y necesita volver a encontrar el título en Cinemeta o usar TMDB. Se descartan imágenes de otros proveedores. Al cambiar se sustituye la vista completa del catálogo y sus servicios.

El proveedor recibe la IP, las consultas y los identificadores solicitados. Las imágenes de Cinemeta se limitan a los servidores HTTPS de MetaHub. Antes de distribuir queda pendiente revisar condiciones y atribuciones.
