> Estado: propuesto
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: optimización del dibujo

El usuario vio que animar entero el avatar de la barra gastaba el 49 % de un núcleo y pidió investigar y optimizar (2026-12-24). Esa animación no llegó a publicarse (AD-152), pero el mismo coste aparece siempre que la aplicación dibuja sin parar.

## Lo medido hasta ahora

Portátil con i5-10300H y GTX 1650 Ti, monitor principal a 180 Hz, ventana de prueba de 1600×900 en el monitor de 60 Hz y versión optimizada. Porcentajes de un núcleo, redibujando sin parar:

| Pantalla | CPU |
| --- | --- |
| Inicio | 45 a 53 % |
| Películas | 44 % |
| Buscar | 26 % |
| Biblioteca | 26 % |
| Configuración | 26 a 32 % |

- Se dibujan 180 fotogramas por segundo, el ritmo del monitor principal, aunque la ventana esté en el de 60 Hz.
- Un fotograma de Inicio cuesta unos 2,5 ms de CPU entre todos los hilos, y uno de Configuración, unos 1,8 ms. Más de la mitad del coste no depende de los pósteres.
- En el hilo principal, dos tercios se van en construir, colocar y pintar la ventana entera, y una quinta parte en Direct3D y el controlador de vídeo. Ninguna función propia destaca: construir la pantalla es un 14 %.
- En reposo, con el avatar quieto, la aplicación gasta un 2 %. Con los ojos animados, entre 4 y 8 %.

La carga de fondo del equipo hace variar cada medida varios puntos. No se ha medido el desplazamiento ni la carga de una pantalla. El vídeo gasta mucho más que la interfaz (entre 32 y 136 % de un núcleo) y tiene su propia feature, [calidad de vídeo](../calidad-de-video/investigacion.md).

## Funcionales

### RF-34: Elegir cuánto trabaja el equipo

La persona debe poder elegir en la sección Rendimiento cuánto trabaja el equipo, con un nivel general y con cada opción por separado.
Requisito nuevo: al aprobarlo pasa a `docs/02-requisitos.md`.
Fuente: petición del usuario (2026-12-24): «lograr poner todo configurable». El nivel general es propuesta del asistente.

## No funcionales

### RNF-19: Dibujar solo lo necesario

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).
La aplicación no debe dibujar cuando nada cambia, ni animar un adorno a más de 60 fotogramas por segundo. Desplazarse y responder a la entrada siguen al ritmo del monitor. Requisito nuevo: al aprobarlo pasa a `docs/02-requisitos.md`. [inferido: el límite de 60 es del asistente]
Fuente: petición del usuario (2026-12-24).
