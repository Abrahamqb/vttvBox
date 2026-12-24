> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: omitir intros

## AD-145: TheIntroDB da los tiempos de las intros
Date: 2026-12-24
Context: hace falta saber dónde empieza y acaba cada intro, en series y en películas. TheIntroDB lo da por HTTP, sin clave, con el identificador de IMDb.
Options:
- A) Consultar TheIntroDB desde el equipo de la persona, detrás de un puerto de `application`, con un botón.
- B) Leer los capítulos del archivo. Muchos no los traen o no dicen cuál es la intro.
- C) Detectarla comparando el audio de varios episodios. No sirve para películas y obliga a descargar otros episodios.
Decision: A. El usuario eligió el servicio; el asistente propuso el botón y que venga encendido, por revisar.
Consequences:
- Se pregunta una vez por reproducción, cuando se conoce la duración, que sirve para elegir la versión del vídeo. Salen el identificador de IMDb, la temporada, el episodio y la duración. No salen el perfil, la fuente ni el addon.
- El adaptador va en `infra-meta` y no añade dependencias.
- Los tiempos no se guardan en disco: sus términos solo permiten una caché temporal.
- Los términos (2026-09-20) limitan el uso a aplicaciones no comerciales que llamen desde el equipo de la persona. Un uso comercial exige una licencia escrita.
- Un título sin datos (404) no es un fallo y no deja nota. Cualquier otro error deja una nota en el terminal y nada en pantalla.
- Se descartan las intros de menos de 5 segundos o más de 5 minutos, los límites que publica el servicio.
Status: active
