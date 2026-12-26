> Estado: aprobado por el usuario el 2026-12-24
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

La carga de fondo del equipo hace variar cada medida varios puntos. El vídeo gasta mucho más que la interfaz (entre 32 y 136 % de un núcleo) y tiene su propia feature, [calidad de vídeo](../calidad-de-video/investigacion.md).

## La medida de partida (HU-110)

Con `scripts/medir.py` el 2026-12-24. Mismo portátil, ventana de 1600×900 en el monitor de 60 Hz, avatar animado y tres tomas de 6 s. Mediana y, entre paréntesis, la menor y la mayor. CPU en porcentaje de un núcleo. «Dibujos» son los de la interfaz, no los fotogramas del vídeo.

| Escena | CPU | GPU, dibujo | GPU, decodificación | Memoria | Dibujos por segundo |
| --- | --- | --- | --- | --- | --- |
| En reposo, en Inicio | 10 % (9 a 10) | 0 % | 0 % | 95 MB (95 a 96) | 21 (21 a 22) |
| Al desplazar Inicio | 16 % (14 a 18) | 0 % | 0 % | 115 MB (115 a 115) | 36 (35 a 36) |
| Minimizada | 7 % (7 a 7) | 0 % | 0 % | 109 MB (108 a 109) | 0 |
| Al cargar una ficha | 12 % (10 a 12) | 0 % | 0 % | 125 MB (125 a 125) | 21 (21 a 21) |
| Vídeo 1080p24 en ventana | 56 % (38 a 61) | 5 % | 5 % | 307 MB (305 a 307) | 30 (29 a 30) |
| Vídeo 1080p24 a pantalla completa | 52 % (39 a 56) | 5 % | 4 % | 185 MB (183 a 185) | 26 (26 a 27) |
| Vídeo 4K24 en ventana | 106 % (99 a 121) | 15 % (14 a 19) | 9 % | 671 MB (664 a 672) | 25 (24 a 29) |
| Vídeo 4K24 a pantalla completa | 110 % (100 a 123) | 14 % (14 a 19) | 9 % | 664 MB (663 a 665) | 30 (26 a 30) |

- El mayor gasto es el vídeo: la CPU copia y convierte cada fotograma ([investigación](../calidad-de-video/investigacion.md)). HU-116 lo quita en Windows. El mismo día, con el vídeo por composición y dos tomas de 6 s:

| Escena | CPU | GPU, dibujo | GPU, decodificación | Memoria | Dibujos por segundo |
| --- | --- | --- | --- | --- | --- |
| Vídeo 1080p60 en ventana | 19 % (17 a 20) | 10 % (6 a 14) | 12 % | 722 MB (712 a 732) | 0 |
| Vídeo 1080p60 a pantalla completa | 18 % (15 a 20) | 2 % | 12 % | 713 MB (711 a 715) | 1 |
| Vídeo 4K24 en ventana | 8 % (8 a 9) | 8 % | 9 % | 477 MB (477 a 478) | 0 |
| Vídeo 4K24 a pantalla completa | 10 % (10 a 11) | 8 % | 9 % | 491 MB (490 a 491) | 1 |

  En la toma de 1080p60 la aplicación ya ocupaba unos 300 MB más en reposo (402 MB frente a 99 en la de 4K). La causa está sin identificar.

- En reposo, lo que dibuja son los ojos del avatar: cada paso redibuja la ventana entera.
- Minimizada no dibuja nada y aun así gasta un 7 %. No lo añade la herramienta: sin ella salió entre 7 y 9 %. La causa está sin identificar (HU-112).
- Reposo y minimizada salen más altos que en las medidas anteriores (4 a 8 % y 2 a 3 %). Aquí se mide a los 10 o 20 segundos de abrir; falta comprobar si baja con el tiempo.
- El vídeo 1080p24 varió entre 26 y 61 % en nueve tomas: para comparar un cambio hace falta más de una medida.
- 1080p a 60 fps no se midió con esta herramienta. La tabla de calidad de vídeo tiene una toma suelta.

## Requisitos

Están en `docs/02-requisitos.md`, donde se definen una sola vez:

- RF-34: elegir cuánto trabaja el equipo.
- RNF-19: dibujar solo lo necesario.
