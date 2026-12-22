> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Historias de usuario: series por episodios

Las pruebas de reproducción usan el addon de prueba propio (`experiments/test-addon/`), ampliado para servir streams de episodios con medios sintéticos. Ningún criterio exige contenido protegido.

## HU-06: Elegir y reproducir un episodio de una serie

Cubre: RF-08.1

**Historia.** Como espectador, quiero elegir una temporada y un episodio de una serie y reproducirlo para ver series igual que veo películas.

**Criterios de aceptación.**

1. CA-06.1: Al seleccionar una serie de la lista, se muestran sus temporadas. Al elegir una temporada, se muestran sus episodios, cada uno con número y nombre.
2. CA-06.2: Para tres episodios elegidos al azar, el número y el nombre mostrados coinciden con los de su página en TMDB.
3. CA-06.3: Al elegir un episodio con un addon instalado que ofrece streams para él, se muestran esos streams. Si ningún addon ofrece streams para ese episodio, se muestra un mensaje que lo indica.
4. CA-06.4: Al elegir un stream de prueba de un episodio, se reproducen imagen y sonido sin intervención adicional.
5. CA-06.5: Durante la reproducción de un episodio con dos pistas de audio y subtítulos, se puede cambiar de pista sin volver al inicio y mostrar, cambiar y ocultar los subtítulos, como en CA-04.2, CA-05.2 y CA-05.4.
6. CA-06.6: Al volver desde un episodio, se muestra la lista de episodios de la misma temporada.

**Estado.** en progreso (2026-12-20): implementada según AD-32 y AD-33 (propuestas). CA-06.1, CA-06.2, CA-06.3 y CA-06.6 en `pass`; CA-06.4 y CA-06.5 en `blocked` hasta que el usuario confirme el sonido de oído (ver `docs/04-calidad.md`). Falta que el usuario apruebe AD-32 y AD-33.
