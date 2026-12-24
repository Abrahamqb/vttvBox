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

## AD-144: Un cambio de carpeta se termina solo en el equipo donde se pidió
Date: 2026-12-24
Context: el cambio de modo se aplica al volver a abrir, y entre medias el USB puede pasar a otro equipo. Además, si la aplicación se corta de golpe en Linux o macOS, el vídeo temporal puede quedarse en la carpeta que se dejaba. En Windows el sistema borra el archivo al cerrarse, aunque la aplicación muera (comprobado el 2026-12-24).
Options:
- A) Escribir el mismo texto, distinto en cada petición, en `traer-datos` de la carpeta portable y de la carpeta de datos del equipo. Si no coinciden, el cambio espera.
- B) Comparar rutas. Dos equipos con el mismo nombre de usuario tienen las mismas.
- C) Cancelar el cambio al abrir en otro equipo. Se perdería lo que pidió la persona.
Decision: A (elegida por el asistente; el usuario pidió corregir los fallos el 2026-12-24).
Consequences:
- En el otro equipo sigue el modo de antes y Almacenamiento lo explica. Pedir allí un cambio sustituye al pendiente.
- La base de datos recuerda la última carpeta de vídeo temporal. Al abrir, si es otra, se borra, y solo si consta que es de la aplicación.
- Si el disco de la carpeta anterior no está conectado al cambiar de carpeta, su vídeo temporal se queda allí.
- Una carpeta `vttvBox-datos` creada a mano no hereda ese dato, así que no se toca el vídeo de la instalación normal.
Status: active
