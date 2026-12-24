> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: calidad de vídeo

## AD-154: El tope de 1080p queda como respaldo
Date: 2026-12-24
Context: AD-72 subió el tope de dibujo de 960×540 (AD-42) a 1920×1080 y quedó pendiente de confirmar. El vídeo por GPU permite dibujar más, pero no todos los equipos podrán usarlo.
Options:
- A) Quitar el tope en todos los equipos. Donde no haya vídeo por GPU, un 4K pasaría entero por la CPU, que con el tope ya gasta más de un núcleo.
- B) Quitarlo solo con el vídeo por GPU y conservarlo en la vía actual, con un ajuste para fijarlo a mano.
Decision: B. El usuario lo pidió así: hay equipos sin ciertas funciones que deben poder seguir viendo. El ajuste manual es propuesta del asistente.
Consequences:
- Confirma los 1920×1080 de AD-72 para la vía actual y sustituye el tamaño que fijaba AD-42.
- La vía actual no se retira cuando exista la nueva: es la que usan los equipos sin la nueva, y Linux y macOS hasta que tengan la suya (HU-118).
- Rendimiento gana la opción «Resolución máxima del vídeo», «Automática» o «1080p» (HU-114, HU-117).
Status: active
