> Estado: propuesto
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: calidad de vídeo

El usuario pidió una feature de calidad de vídeo unida a la optimización: decodificación por hardware, RTX Video Super Resolution y RTX Video HDR con sus alternativas en AMD, cambio automático de frecuencia, fluidez de movimiento y lo que faltara en la lista. También pidió tener en cuenta cada plataforma y sus opciones (2026-12-24). La base es la [investigación](investigacion.md).

Al aprobarlos, estos requisitos pasan a `docs/02-requisitos.md`.

## Funcionales

### RF-33: Ver el vídeo con la mejor calidad del equipo

La aplicación debe mostrar el vídeo con la mejor calidad que permitan el sistema, la tarjeta y la pantalla, y dejar que la persona cambie cada mejora.
Fuente: petición del usuario (2026-12-24).

## No funcionales

### RNF-20: Vídeo sin copias por la CPU

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).
En Windows, con decodificación por hardware disponible, el fotograma no debe pasar por la memoria principal. En el equipo de desarrollo, un vídeo de 1080p a 60 fps debe costar como mucho un 40 % de un núcleo (hoy, 136 %) y uno 4K a 24 fps, como mucho un 30 % (hoy, 123 %). [inferido: los límites son del asistente]
Fuente: petición del usuario de optimizar el reproductor (2026-12-24).

### RNF-21: Una mejora nunca deja sin vídeo

Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).
Si una mejora no se puede usar o falla, el vídeo debe seguir viéndose sin ella, con los colores correctos y sin que la persona haga nada.
Fuente: propuesta del asistente, a partir de los fallos observados en la investigación.

### RNF-22: Cada plataforma ofrece lo suyo

Característica ISO/IEC 25010: flexibilidad (adaptabilidad).
La parte común (puerto del reproductor, ajustes e interfaz) no debe nombrar marcas ni sistemas concretos: cada plataforma declara qué mejoras admite y la interfaz muestra esas. Donde no haya nada propio del sistema se usan las de mpv, que sirven para cualquier tarjeta.
Fuente: petición del usuario (2026-12-24); la forma de cumplirla es propuesta del asistente.
