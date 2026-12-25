> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: calidad de vídeo

Solo el primer corte, «vídeo por GPU». Los demás están en el [plan](plan.md) y se detallan cuando este termine, porque dependen de su resultado.

## HU-115: Saber por dónde llega el vídeo a la ventana

Cubre: RNF-20, RNF-22.

**Historia.** Como integrante del equipo, quiero probar las vías posibles con un prototipo desechable, para elegir una con datos antes de tocar el reproductor.

**Criterios de aceptación.**

1. CA-115.1: En Windows se ve un vídeo dibujado por GPU dentro de una ventana de GPUI, con un control semitransparente de GPUI encima.
2. CA-115.2: Al mover la ventana, cambiarla de tamaño, ponerla a pantalla completa, minimizarla y pasarla al otro monitor, el vídeo y los controles siguen alineados.
3. CA-115.3: Hay una tabla con el CPU, la GPU y la memoria de cada vía con los tres vídeos de la investigación.
4. CA-115.4: La tabla dice de cada vía si admite HDR, si obliga a modificar GPUI y qué equivalente tendría en Linux y macOS.
5. CA-115.5: La vía elegida queda registrada como decisión y aprobada por el usuario antes de empezar HU-116.

**Estado.** en curso (2026-12-24). El prototipo compara las tres vías; el usuario eligió composición y ventana, configurables (AD-157, CA-115.5). Falta arrastrar la ventana con el ratón (CA-115.2).

## HU-116: Ver vídeo sin que el equipo se esfuerce

Cubre: RNF-20.

**Historia.** Como espectador, quiero que el vídeo lo mueva la tarjeta gráfica, para que el equipo no se caliente ni pierda fluidez.

**Criterios de aceptación.**

1. CA-116.1: En Windows, los vídeos de 1080p a 60 fps y 4K a 24 fps cumplen los límites de RNF-20, medidos con la herramienta de HU-110.
2. CA-116.2: En un minuto de 1080p a 60 fps se pierden 5 fotogramas como mucho. [inferido: el límite es del asistente]
3. CA-116.3: Controles, subtítulos, pausa, salto, cambio de audio, siguiente episodio y «Omitir intro» funcionan igual que antes.
4. CA-116.4: Tras reproducir y cerrar 10 vídeos seguidos, la memoria vuelve a menos de 50 MB de la que había tras el primero. [inferido: el límite es del asistente]
5. CA-116.5: Con una gráfica integrada como la Intel UHD de este equipo, los tres vídeos de la investigación pierden 5 fotogramas por minuto como mucho, con los controles a la vista.

**Estado.** implementada (2026-12-24) por composición (AD-157), sin cerrar: falta ver «Omitir intro» (CA-116.3). CA-116.5 se añadió el mismo día por la pregunta del usuario sobre las gráficas integradas.

## HU-117: Ver el 4K en 4K

Cubre: RF-33.

**Historia.** Como persona con una pantalla grande, quiero ver toda la resolución del vídeo, para notar la fuente que elegí.

**Criterios de aceptación.**

1. CA-117.1: Con el vídeo por GPU y la resolución máxima en «Automática», el vídeo se dibuja al tamaño real de la zona que ocupa en la pantalla.
2. CA-117.2: Un patrón de líneas de un píxel en un vídeo 4K se distingue en una pantalla 4K a pantalla completa.
3. CA-117.3: Un vídeo HDR en una pantalla SDR se ve con colores y brillo naturales, comparado con el mismo fotograma en el reproductor mpv.
4. CA-117.4: Cuando el equipo no puede dibujar por GPU, el vídeo se ve a 1080p como máximo, sin avisos y sin perder ninguna función del reproductor (AD-154).
5. CA-117.5: La persona puede fijar la resolución máxima en 1080p desde «Vídeo», en Configuración, y se conserva al reiniciar.

**Estado.** aprobada (2026-12-24), sin implementar. CA-117.2 necesita una pantalla 4K; las de este equipo son de 1080p.

## HU-118: El vídeo se ve aunque la GPU falle

Cubre: RNF-21, RNF-22.

**Historia.** Como espectador con un equipo cualquiera, quiero que el vídeo se vea siempre, aunque mi tarjeta no admita lo nuevo.

**Criterios de aceptación.**

1. CA-118.1: Si la vía por GPU no se puede iniciar, el vídeo se ve por la vía actual sin que la persona haga nada, y el motivo queda en el registro.
2. CA-118.2: Si la GPU se reinicia o se cambia de tarjeta con un vídeo en marcha, la imagen vuelve en 3 segundos como mucho y en la misma posición. [inferido: el límite es del asistente]
3. CA-118.3: En Linux y macOS el vídeo se sigue viendo por la vía actual hasta que tengan la suya.
4. CA-118.4: Un códec que la tarjeta no decodifica se ve decodificado por la CPU.

**Estado.** implementada (2026-12-24), sin cerrar: CA-118.2 necesita reiniciar el controlador de la tarjeta y CA-118.3, un equipo con cada sistema. Al comprobar el respaldo se corrigió un error anterior: en una ventana más ancha que el vídeo, la vía compatible cortaba su borde inferior.

## HU-120: Elegir cómo se muestra el vídeo

Cubre: RF-34, RNF-21.

**Historia.** Como persona a la que una vía le da problemas, quiero cambiar a otra, para seguir viendo vídeo sin esperar a una corrección.

**Criterios de aceptación.**

1. CA-120.1: Configuración tiene la sección «Vídeo» con «Salida de vídeo»: «Automático», «DirectComposition», «Ventana aparte» y «Render por CPU». Una instalación nueva está en «Automático», que usa DirectComposition y, si el equipo no puede, el render por CPU.
2. CA-120.2: Cada opción dice qué hace y qué limita, en lenguaje técnico y sin mencionar el código (AD-160). «Ventana aparte» avisa de que la captura por ventana no incluye el vídeo.
3. CA-120.3: Al elegir otra se abre un diálogo que dibuja la salida en uso y la nueva, con «Reiniciar ahora» y «Más tarde». Con la primera, la aplicación se cierra y se abre sola con la opción nueva; con la segunda, se aplica la próxima vez que se abra y la opción lleva «Al reiniciar». Volver a la opción en uso quita la marca.
4. CA-120.4: Si la opción elegida no puede mostrar el vídeo, se ve por el render por CPU sin que la persona haga nada.
5. CA-120.5: Con «Ventana aparte», el vídeo sigue a la aplicación al moverla, cambiarla de tamaño, minimizarla, ponerla a pantalla completa y pasarla a otro monitor, y no aparece como otra ventana en la barra de tareas ni en Alt+Tab.
6. CA-120.6: En un sistema solo aparecen las opciones que funcionan en él.
7. CA-120.7: Se llega a todo con ratón, teclado y mando, también en Televisión y a 960×600.

**Estado.** implementada (2026-12-24), sin cerrar: faltan partes de CA-120.5, CA-120.6 y CA-120.7 que necesitan arrastrar con el ratón, otro sistema o un mando. El usuario aprobó la propuesta en la conversación y pidió textos técnicos (AD-160).
