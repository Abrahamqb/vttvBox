> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: modo portable

## AD-142: Una carpeta junto al ejecutable activa el modo portable
Date: 2026-12-24
Context: hay que saber dónde está la base de datos antes de abrirla, así que esta preferencia no puede guardarse en ella ni en AppData.
Options:
- A) La carpeta `vttvBox-datos` junto al ejecutable. Si existe, manda.
- B) Un argumento o una variable de entorno. No se puede activar desde Configuración.
- C) Un ejecutable distinto para la versión portable. Habría que publicar y probar dos.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences:
- El interruptor deja una marca y la copia se hace en el siguiente arranque, antes de abrir los datos, para incluir lo último que se guardó.
- La copia es una base de datos completa que se escribe aparte y se renombra. Si algo falla, se usan los datos de antes.
- Nada se borra: lo que hubiera en el destino pasa a `vttvbox-anterior-N.db` y el original se queda en su sitio. Borrarlo lo decide la persona.
- La clave de TMDB no viaja (RNF-16).
Status: active
