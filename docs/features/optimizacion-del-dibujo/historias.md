> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: optimización del dibujo

## HU-110: Saber en qué se gasta

Cubre: RNF-19.

**Historia.** Como integrante del equipo, quiero medir el consumo siempre de la misma forma, para optimizar lo que importa y comprobar que mejora.

**Criterios de aceptación.**

1. CA-110.1: Una herramienta del repositorio mide CPU, GPU, memoria y fotogramas por segundo de la aplicación con una sola orden, sin tocar los datos reales de la persona.
2. CA-110.2: Hay una tabla con las medidas en reposo, al desplazar Inicio, al cargar una pantalla, al reproducir vídeo en ventana y a pantalla completa, y minimizada.
3. CA-110.3: Cada medida indica el equipo, la frecuencia del monitor y cuánto varía entre tres repeticiones.
4. CA-110.4: Los tres mayores gastos quedan identificados con la función o el elemento que los causa.

**Estado.** en curso (2026-12-24). La herramienta y la tabla están hechas. Falta CA-110.4: identificar qué gasta con la ventana minimizada.

## HU-111: Los adornos no siguen al monitor

Cubre: RNF-19.

**Historia.** Como persona con un monitor rápido, quiero que los adornos no gasten más por ello, para que el equipo se caliente menos.

**Criterios de aceptación.**

1. CA-111.1: Los ojos del avatar, los bloques de carga y las ondas del reproductor piden 60 fotogramas por segundo como mucho, también en un monitor de 180 Hz.
2. CA-111.2: Desplazarse y mover el foco siguen al ritmo del monitor.
3. CA-111.3: Los ojos del avatar gastan menos que antes, medido con la herramienta de HU-110.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-112: En reposo no se dibuja

Cubre: RNF-19.

**Historia.** Como persona que deja la aplicación abierta, quiero que no trabaje mientras no pasa nada.

**Criterios de aceptación.**

1. CA-112.1: Con el avatar quieto y sin tocar nada, cada pantalla dibuja 0 fotogramas durante 10 segundos una vez cargada.
2. CA-112.2: El 2 % que queda en reposo tiene su causa identificada, y se corrige si está en el código del proyecto.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-113: Cada fotograma cuesta menos

Cubre: RNF-19.

**Historia.** Como persona con un equipo modesto, quiero que moverme por Inicio sea ligero, para que no vaya a tirones.

**Criterios de aceptación.**

1. CA-113.1: Animar la barra no vuelve a construir los pósteres ni la portada de Inicio.
2. CA-113.2: Un fotograma de Inicio en el que solo cambia la barra cuesta la mitad de CPU que al empezar, o menos, en el mismo equipo. [inferido: el objetivo es del asistente]
3. CA-113.3: Lo que se ve y el orden del foco no cambian.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-114: Elegir cuánto trabaja el equipo

Cubre: RF-34, RNF-12.

**Historia.** Como persona que conoce su equipo, quiero decidir qué gasta y qué no, para tener más calidad o menos calor.

**Criterios de aceptación.**

1. CA-114.1: Rendimiento empieza con un nivel: «Automático», «Ahorro», «Calidad» o «Personalizado». Una instalación nueva está en «Automático».
2. CA-114.2: El nivel decide las opciones de «Interfaz», debajo de él, y las de la sección «Vídeo» de Configuración (AD-157). Cambiar una pasa el nivel a «Personalizado», y volver a un nivel las restaura.
3. CA-114.3: «Interfaz» incluye el avatar de la barra, «Reducir movimiento» (HU-34, que el diseño de Configuración no ubicaba en esta sección porque no existía) y el límite de fotogramas de los adornos (30, 60 o el del monitor).
4. CA-114.4: «Vídeo» incluye cada opción que entregue la feature de calidad de vídeo. Ninguna opción se muestra antes de que funcione.
5. CA-114.5: Una opción que el sistema operativo no tiene no aparece. Una que el sistema tiene pero el equipo no admite aparece apagada y dice qué necesita, por ejemplo «Necesita una tarjeta NVIDIA RTX».
6. CA-114.6: Cada opción dice en una frase qué cambia y qué cuesta, sin nombres internos de mpv.
7. CA-114.7: Los cambios se aplican al momento, también con un vídeo en marcha, y se conservan al reiniciar. La excepción es «Salida de vídeo», que se aplica al reiniciar (AD-157).
8. CA-114.8: Con teclado y mando se llega a todas las opciones, también en Televisión y a 960×600.
9. CA-114.9: En «Automático», un equipo que solo tiene gráfica integrada usa el vídeo por GPU y deja apagadas las mejoras que más gráfica gastan. La persona puede encenderlas.

**Estado.** aprobada (2026-12-24), sin implementar. CA-114.9 se añadió el mismo día por la pregunta del usuario sobre las gráficas integradas. El mockup se presenta antes de programarla.

## HU-119: Monitor de recursos en el reproductor

Cubre: RF-34.

**Historia.** Como persona que nota tirones o calor, quiero ver sobre el vídeo qué gasta la aplicación, para saber si el equipo puede con él. Pedida por el usuario el 2026-12-24, que también pidió el botón, que venga apagado, el nombre exacto del componente y las tecnologías.

**Criterios de aceptación.**

1. CA-119.1: Rendimiento tiene el interruptor «Mostrar el monitor de recursos en el reproductor», apagado por defecto. Se conserva al reiniciar. Apagado, el reproductor no cambia y no se mide nada.
2. CA-119.2: Encendido, junto a «Audio y subtítulos» hay un botón, «Monitor de recursos», que abre y cierra un panel arriba a la izquierda. El botón muestra si está abierto. Se alcanza con ratón, teclado y mando.
3. CA-119.3: El panel dice cuántos fotogramas del vídeo se perdieron en el último minuto y cuándo, la resolución y los fotogramas por segundo, y cuánto usa la aplicación de procesador, gráfica y memoria.
4. CA-119.4: «Decodificación» da el nombre exacto del componente que decodifica, por ejemplo «NVIDIA GeForce GTX 1650 Ti» o «Intel Core i5-10300H». «Tecnologías» dice el códec, el método y las mejoras que de verdad están actuando. Un nombre largo se ve entero, en dos líneas si hace falta.
5. CA-119.5: Se actualiza una vez por segundo, sin animaciones, y sube el CPU de la reproducción menos de 1 punto, medido con la herramienta de HU-110. [inferido: el límite es del asistente]
6. CA-119.6: Un dato que el sistema no da no aparece.
7. CA-119.7: No tapa los controles, los avisos ni «Omitir intro» a 960×600 ni en Televisión.

**Diseño aprobado.** Panel de 360 px bajo la cabecera, a la izquierda, con el cristal y el radio de los avisos (`glass_panel`, 12 px). Arriba, en semibold, «Sin fotogramas perdidos» o «18 fotogramas perdidos», y debajo «en el último minuto». Solo si hubo pérdidas, una tira con un punto por segundo y una barra ámbar donde se perdieron. Después dos grupos de filas, nombre a la izquierda y valor a la derecha en cifras tabulares: Vídeo, Decodificación y Tecnologías; Procesador, Gráfica y Memoria. El botón usa el icono de Rendimiento, a la izquierda del de subtítulos; abierto, lleva `surface_2` con el icono marfil. En Rendimiento, la nota dice «Botón junto a los subtítulos. Panel con fotogramas perdidos, componente que decodifica y uso de CPU, GPU y memoria.», en el tono técnico de AD-160. En Televisión con la ventana mínima, el panel se estrecha para no tocar la tarjeta del siguiente episodio.

**Estado.** en progreso (2026-12-24): implementada en Windows según [AD-161](decisiones.md#ad-161-el-uso-del-equipo-se-lee-con-las-api-de-windows-desde-la-interfaz). CA-119.1, CA-119.3, CA-119.4 y CA-119.5 en `pass`; CA-119.2, CA-119.6 y CA-119.7 en `blocked` (ver `docs/04-calidad.md`). El usuario aprobó también su diseño, que no se guarda en el repositorio (AD-156).
