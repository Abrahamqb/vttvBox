> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24). Programarla sigue reservado al usuario
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: listas propias

## AD-153: Listas M3U aportadas por la persona
Date: 2026-12-24
Context: el usuario quiere un apartado de TV sin que la aplicación traiga canales, para no comprometer la neutralidad del proyecto (AD-35).
Options:
- A) La persona pega la dirección de su lista, tras un aviso. La aplicación no trae ni sugiere ninguna.
- B) Incluir o sugerir listas públicas. Contradice AD-35 y `AGENTS.md`, sección 6.
- C) No hacer la función. Es la única que evita por completo el riesgo de una reclamación por ella.
Decision: ninguna todavía. El asistente propone A.
Consequences (si se elige A):
- El alcance pasa a incluir canales en directo, además de películas y series.
- La lectura de la lista va detrás de un puerto de `application`, sin dependencias nuevas previstas.
- El reproductor necesita distinguir un directo, que no guarda progreso.
- El teclado en pantalla necesita minúsculas y los signos de una dirección.
Status: proposed
