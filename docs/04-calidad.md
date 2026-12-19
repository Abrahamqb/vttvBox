> Estado: borrador
> Última actualización: 2026-12-18
> Modo: new-project

# Calidad

## Atributos de calidad

Cada atributo sale de un requisito no funcional de `docs/02-requisitos.md`, con su característica de ISO/IEC 25010:2023.

- **Flexibilidad (adaptabilidad), RNF-01:** el núcleo compila y pasa sus pruebas en Windows, Linux y macOS. Lo mide el CI.
- **Adecuación funcional (corrección), RNF-02:** una instalación nueva no trae addons ni servidor de streaming.
- **Mantenibilidad, RNF-03:** cobertura de líneas de `domain` y `application` de al menos 80 % y CI sin advertencias de formato ni de análisis estático.
- **Fiabilidad (tolerancia a fallos), RNF-04:** tiempos de espera a un addon y error sin cierre de la aplicación.

## Registro de verificación

Resultados con un único valor por criterio (`pass`, `fail` o `blocked`), como exige `AGENTS.md`. Las pruebas automáticas con servidores falsos no cuentan como observación.

| Story | Criterion | Result | Date | Evidence |
| ----- | --------- | ------ | ---- | -------- |
| HU-01 | CA-01.1: Al abrir la aplicación con conexión a internet, se muestran una lista de películas y una lista de series, y ninguna está vacía. | blocked | 2026-12-18 | Falta la clave de la API de TMDB (`TMDB_API_KEY` no está definida en el equipo). Sin ella no se pudo abrir la aplicación con datos reales. Revisión observada: el árbol de trabajo sobre `9f9032c` con el código de HU-01. Siguiente paso: definir la variable, abrir `vttvbox` y comprobar que ambas listas tienen elementos. |
| HU-01 | CA-01.2: Cada elemento de las listas muestra póster, nombre y sinopsis. | blocked | 2026-12-18 | Falta la clave de la API de TMDB. Siguiente paso: con la clave, recorrer ambas listas y comprobar los tres datos en cada elemento. |
| HU-01 | CA-01.3: Para tres títulos elegidos al azar, el nombre y el año mostrados coinciden con los de su página en TMDB. | blocked | 2026-12-18 | Falta la clave de la API de TMDB. Siguiente paso: con la clave, elegir tres títulos al azar y compararlos con su página en TMDB vista en español de España (AD-16). |
| HU-01 | CA-01.4: La atribución a TMDB está visible en la interfaz principal. | blocked | 2026-12-18 | Observado en parte: sin clave, la ventana principal muestra en el pie "Metadatos e imágenes: TMDB (The Movie Database)." y "This product uses the TMDB API but is not endorsed or certified by TMDB." (captura `docs/features/primera-prueba-de-reproduccion/evidencia/hu01-sin-clave.png`). No se observó con las listas cargadas por falta de la clave. El texto no se comparó con los términos vigentes de TMDB (AD-19). |

Observación adicional, sin criterio propio: sin `TMDB_API_KEY`, la aplicación abrió la ventana con el mensaje "falta la clave de TMDB: define la variable de entorno TMDB_API_KEY y vuelve a abrir la aplicación" y seguía abierta a los 12 segundos, cuando se cerró a mano (misma captura).
