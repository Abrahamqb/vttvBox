> Estado: propuesto
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: optimización del dibujo

## HU-108: Saber en qué se gasta

Cubre: RNF-19.

**Historia.** Como integrante del equipo, quiero medir el consumo siempre de la misma forma, para optimizar lo que importa y comprobar que mejora.

**Criterios de aceptación.**

1. CA-108.1: Una herramienta del repositorio mide CPU, GPU, memoria y fotogramas por segundo de la aplicación con una sola orden, sin tocar los datos reales de la persona.
2. CA-108.2: Hay una tabla con las medidas en reposo, al desplazar Inicio, al cargar una pantalla, al reproducir vídeo en ventana y a pantalla completa, y minimizada.
3. CA-108.3: Cada medida indica el equipo, la frecuencia del monitor y cuánto varía entre tres repeticiones.
4. CA-108.4: Los tres mayores gastos quedan identificados con la función o el elemento que los causa.

**Estado.** propuesta (2026-12-24).

## HU-109: Los adornos no siguen al monitor

Cubre: RNF-19.

**Historia.** Como persona con un monitor rápido, quiero que los adornos no gasten más por ello, para que el equipo se caliente menos.

**Criterios de aceptación.**

1. CA-109.1: Los ojos del avatar, los bloques de carga y las ondas del reproductor piden 60 fotogramas por segundo como mucho, también en un monitor de 180 Hz.
2. CA-109.2: Desplazarse y mover el foco siguen al ritmo del monitor.
3. CA-109.3: Los ojos del avatar gastan menos que antes, medido con la herramienta de HU-108.

**Estado.** propuesta (2026-12-24).

## HU-110: En reposo no se dibuja

Cubre: RNF-19.

**Historia.** Como persona que deja la aplicación abierta, quiero que no trabaje mientras no pasa nada.

**Criterios de aceptación.**

1. CA-110.1: Con el avatar quieto y sin tocar nada, cada pantalla dibuja 0 fotogramas durante 10 segundos una vez cargada.
2. CA-110.2: El 2 % que queda en reposo tiene su causa identificada, y se corrige si está en el código del proyecto.

**Estado.** propuesta (2026-12-24).

## HU-111: Cada fotograma cuesta menos

Cubre: RNF-19.

**Historia.** Como persona con un equipo modesto, quiero que moverme por Inicio sea ligero, para que no vaya a tirones.

**Criterios de aceptación.**

1. CA-111.1: Animar la barra no vuelve a construir los pósteres ni la portada de Inicio.
2. CA-111.2: Un fotograma de Inicio en el que solo cambia la barra cuesta la mitad de CPU que al empezar, o menos, en el mismo equipo. [inferido: el objetivo es del asistente]
3. CA-111.3: Lo que se ve y el orden del foco no cambian.

**Estado.** propuesta (2026-12-24).
