> Estado: borrador
> Última actualización: 2026-12-19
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
| HU-01 | CA-01.1: Al abrir la aplicación con conexión a internet, se muestran una lista de películas y una lista de series, y ninguna está vacía. | pass | 2026-12-19 | Observado por el usuario el 2026-12-19 con su clave de TMDB en `.env`, revisión `aceab5e`: la ventana muestra la lista Películas y la lista Series, ambas con elementos (captura `docs/features/primera-prueba-de-reproduccion/evidencia/hu01-con-clave.png`). |
| HU-01 | CA-01.2: Cada elemento de las listas muestra póster, nombre y sinopsis. | pass | 2026-12-19 | Observado por el usuario el 2026-12-19, revisión `aceab5e`: recorrió ambas listas hasta el final y todos los elementos muestran póster, nombre y sinopsis (capturas `docs/features/primera-prueba-de-reproduccion/evidencia/hu01-con-clave.png` y `hu01-final-listas.png`). |
| HU-01 | CA-01.3: Para tres títulos elegidos al azar, el nombre y el año mostrados coinciden con los de su página en TMDB. | pass | 2026-12-19 | Comparación del 2026-12-19 entre la captura del usuario y las páginas de TMDB en español de España (AD-16): Running Man (2010), House (2004) y Doraemon, el gato cósmico (2005) coinciden en nombre y año (tmdb.org/tv/33238, /tv/1408, /tv/65733). Los títulos los eligió el asistente entre los visibles, no por sorteo. |
| HU-01 | CA-01.4: La atribución a TMDB está visible en la interfaz principal. | pass | 2026-12-19 | Observado por el usuario el 2026-12-19 con las listas cargadas: el pie de la ventana principal muestra "Metadatos e imágenes: TMDB (The Movie Database)." y "This product uses the TMDB API but is not endorsed or certified by TMDB." (captura `docs/features/primera-prueba-de-reproduccion/evidencia/hu01-con-clave.png`). El texto no se comparó con los términos vigentes de TMDB (AD-19). |

Observación adicional, sin criterio propio, repetida sobre `2b58861`: sin `TMDB_API_KEY`, la aplicación abrió la ventana con el mensaje "falta la clave de TMDB: define la variable de entorno TMDB_API_KEY y vuelve a abrir la aplicación" y seguía abierta a los 12 segundos, cuando se cerró a mano (misma captura).

HU-01, 2026-12-19: los cuatro criterios tienen `pass`. AD-15 a AD-20 se aprobaron el 2026-12-19. La historia sigue en progreso hasta que el pull request a `main` pase el CI, que incluye la cobertura de 80 % y `cargo audit`, todavía sin medir.

Observación sin criterio propio (2026-12-19): las sinopsis largas se cortan a media frase dentro de la tarjeta (por ejemplo, Spider-Man: Brand New Day y House).
