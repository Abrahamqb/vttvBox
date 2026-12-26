> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: series por episodios

Origen de cada insumo: lo que dijo el usuario se cita como tal. Lo que el asistente propuso y el usuario aún no ha aprobado se marca como propuesta. El usuario autorizó el 2026-12-20 a continuar y programar; las aprobó el 2026-12-24.

## AD-32: Temporadas, episodios e id de IMDb de una serie desde TMDB, y streams con el id de episodio del protocolo

Date: 2026-12-20
Context: HU-06 necesita las temporadas y los episodios de una serie (CA-06.1, CA-06.2) y pedir a los addons los streams de un episodio (CA-06.3). Los addons identifican un episodio como `<id de IMDb>:<temporada>:<episodio>` en `stream/series/<id>.json`. Las películas ya siguen AD-23: id de IMDb sacado de TMDB y una petición propia.
Alternatives considered:
- A) Ampliar el puerto `MetadataProvider` con `seasons` y `episodes` (TMDB `tv/{id}` y `tv/{id}/season/{n}`) y hacer que `imdb_id` reciba el tipo de título (`movie/{id}/external_ids` o `tv/{id}/external_ids`). `StreamProvider::streams` recibe un `StreamTarget` (película o episodio) en lugar de un id suelto, y el adaptador arma la ruta `stream/movie/...` o `stream/series/<id>:<t>:<e>.json`.
- B) Pedir temporadas y episodios al recurso `meta` de los addons instalados. No exige TMDB, pero con una instalación nueva no hay ningún addon y la lista de episodios quedaría vacía; además contradice RF-08.1, que toma los episodios de TMDB.
- C) Un puerto aparte solo para episodios. Separa responsabilidades, pero el único proveedor sería el mismo cliente de TMDB y la raíz de composición tendría que pasarlo dos veces.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-24).
- Las temporadas sin episodios (anunciadas y aún sin emitir) no se muestran. La temporada 0 de TMDB (especiales) se muestra al final, con el nombre que da TMDB.
- Un episodio sin nombre en TMDB se muestra como "Episodio <n>".
Consequences: cambia la firma de dos puertos (`MetadataProvider::imdb_id` y `StreamProvider::streams`) y con ella los dobles de prueba. Se piden a TMDB dos peticiones más por serie abierta y una por temporada elegida. Los addons que solo declaran películas también reciben la petición de un episodio y responden con error o sin streams; se informa igual que con una película.
Status: active

## AD-33: La serie se abre en una vista propia que conserva la temporada elegida, y el episodio reutiliza la vista de streams y reproducción

Date: 2026-12-20
Context: CA-06.4 y CA-06.5 piden reproducir un episodio con las mismas opciones que una película, y CA-06.6 que al volver se vea la lista de episodios de la misma temporada.
Alternatives considered:
- A) `SeriesView` muestra temporadas y episodios y, al elegir un episodio, abre dentro de sí la vista de streams y reproducción de HU-03 (`MovieView`), que pasa a aceptar una película o un episodio. Al volver se cierra esa vista y la `SeriesView`, que nunca se destruyó, sigue en la misma temporada.
- B) Copiar `MovieView` en una vista de episodio. Duplica el reproductor, las pistas y los subtítulos.
Decision: A (propuesta del asistente, aprobada por el usuario el 2026-12-24).
Consequences: `MovieView` deja de ser solo de películas; los textos que decían "esta película" pasan a depender de lo que se reproduce. Los criterios de HU-03, HU-04 y HU-05 cubren ese código y quedan `blocked` hasta observarlos de nuevo.
Status: active
