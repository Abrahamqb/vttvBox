# V1 · Mando en Windows con GPUI

Prueba exploratoria de [HU-13](../../../docs/features/interfaz-adaptativa/historias.md#hu-13-mando) prevista en el [plan de interfaz adaptativa](../../../docs/features/interfaz-adaptativa/plan.md#v1-mando-en-windows-dentro-de-gpui-codex-s-revisa-claude).

## Ejecución en Windows

Desde la raíz del repositorio, en PowerShell.

```powershell
cargo build --locked --manifest-path experiments/spikes/gamepad/Cargo.toml --target-dir target
.\target\debug\spike-gamepad.exe --probe
.\target\debug\spike-gamepad.exe --simulate
.\target\debug\spike-gamepad.exe --winmm
```

`--probe` cuenta mandos visibles para XInput y WinMM. `--simulate` crea una ventana GPUI oculta, inyecta muestras desde el hilo de entrada, verifica las acciones y termina con código distinto de cero si difiere el recorrido. `--winmm` abre la ventana para un mando genérico. WinMM asigna las posiciones 1 y 2 por defecto. Se puede indicar otro mapa, por ejemplo `--winmm 2 3`. Para un mando XInput, ejecutar el binario sin argumentos. La ventana interactiva se cierra al cabo de tres minutos.

## Implementación del spike

El hilo de entrada sondea al controlador activo con una pausa de 8 ms y busca mandos cada 250 ms mientras ninguno está activo. Un canal acotado entrega acciones al hilo de GPUI. La ventana interactiva acepta las acciones de mando mientras tiene foco. Las flechas, Enter y Esc de la propia ventana despachan las mismas acciones. La cruceta tiene prioridad sobre el stick, que se reduce a su eje dominante fuera de una zona muerta circular de 7849 sobre 32768. Solo las direcciones repiten, tras 320 ms y luego cada 120 ms. No se acumulan repeticiones si se retrasa el sondeo.

XInput usa la disposición estándar. WinMM recupera la cruceta mediante POV y normaliza X/Y con los rangos declarados por el dispositivo. WinMM expone números de botón. El mapa experimental debe verificarse con el mando conectado antes de extenderlo a otros modelos.

La métrica `latency_us` mide desde la muestra ya leída en el hilo de entrada hasta que el manejador de GPUI cambia o comprueba el foco. Excluye el tiempo desde la pulsación hasta el sondeo de Windows y el de dibujar y presentar el fotograma.

## Candidato para HU-13

`windows-sys` 0.61.2 permite invocar XInput 1.4 y WinMM con los bindings de Microsoft. Esa versión ya aparece en el lockfile del producto. Microsoft mantiene el repositorio `windows-rs` y publica el crate con licencia dual MIT o Apache-2.0. XInput ofrece una disposición estándar a los mandos que expone su API. WinMM amplía la cobertura, con la contrapartida de validar el mapa de cada familia de mando. La decisión de producción queda pendiente de la evidencia física y de la aprobación de HU-13. [windows-rs](https://github.com/microsoft/windows-rs), [XInputGetState](https://learn.microsoft.com/en-us/windows/win32/api/xinput/nf-xinput-xinputgetstate), [API de joystick WinMM](https://learn.microsoft.com/en-us/windows/win32/api/joystickapi/).

## Evidencia del 2026-12-20

Windows 11 Pro (compilación 26300), Intel Core i5-10300H, NVIDIA GeForce GTX 1650 Ti, Rust 1.100.0 y GPUI 0.3.0. La hora local de la prueba corresponde a Costa Rica (UTC−06:00).

| Comprobación | Resultado | Observación |
| --- | --- | --- |
| Entrega de eventos simulados hasta GPUI | pass | Nueve acciones llegaron a los manejadores de la rejilla y se comprobó el foco en cada una. La simulación incluyó zona muerta, un borde de la rejilla, botones sostenidos, desconexión y reconexión. La desconexión y la reconexión se probaron llamando a `Input::sample`; no son el hot-plug real, porque no pasan por `poll()`, la búsqueda cada 250 ms ni los códigos de error de WinMM. |
| Latencia simulada, muestra → GPUI | referencia | Nueve muestras entre 97 y 177 µs, mediana de 144 µs. No hay un umbral de aceptación acordado, así que no puede ser `pass`. |
| Repetición simulada | pass | Una pulsación sostenida produjo repeticiones a los 325 ms y 124 ms después. Se observó una sola activación al mantener el botón principal. La repetición la respalda la prueba unitaria de `src/input.rs` (320 ms y 120 ms, sin acumulación), no `verify()` de la simulación, que solo comprueba la secuencia de celdas. |
| Detección del mando conectado en WinMM | pass | La consulta devolvió un mando con seis ejes, catorce botones y cruceta POV. El spike lo detectó al abrir la ventana. |
| Detección del mismo mando en XInput 1.4 | blocked | La consulta devolvió cero mandos XInput en el mismo equipo y sesión, pero no es una medida válida de la vía XInput: el mando es DirectInput y el camino XInput no se probó con ningún dispositivo XInput real. |
| Movimiento del foco con el mando físico en las cuatro direcciones | pass | Mando genérico del usuario en modo DirectInput, visto por WinMM y no por XInput. Ejecución `--winmm` con el mapa por defecto 1 y 2, cerrada antes de los 3 minutos a petición del usuario. El registro muestra Up, Down, Left y Right moviendo `cell`. |
| Aceptar con el botón WinMM 1 | pass | Activate fijó `selection`. |
| Volver con el botón WinMM 2 | pass | Back dejó `selection=None`. |
| Latencia física, muestra → GPUI | referencia | Entre 89 y 215 µs en la sesión, con el mismo alcance de medida descrito arriba. Sin un umbral de aceptación acordado no puede ser `pass`. El registro de la sesión física no está guardado en el repositorio. |
| Cruceta frente a stick por separado | blocked | El registro no distingue la fuente. |
| Repetición al mantener con el mando físico | blocked | No se observó de forma separable. |
| Conexión y desconexión en caliente con el mando físico | blocked | No se probó. |

Recomendación para HU-13 [propuesta, no aprobada]: usar WinMM como vía principal mediante `windows-sys` 0.61.2 (ya en el lockfile, de Microsoft, con licencia MIT o Apache-2.0), con el mapa 1 = aceptar y 2 = volver verificado solo para este mando, y XInput para los mandos que lo expongan. No añade ninguna dependencia nueva.

## Para HU-13 (de la revisión)

Estos puntos los revisó Claude Sonnet el 2026-12-20 y deben resolverse en la implementación de producción:

- En `src/input.rs`, los errores de `read` con `?` (líneas 163 y 166) terminan el hilo de sondeo. Un error transitorio debe tratarse como pérdida de conexión y no como fallo fatal.
- En `src/winmm.rs` (línea 59), `MMSYSERR_INVALPARAM` y `JOYERR_NOCANDO` no se tratan como desconexión. Hace falta decidir si cuentan como desconexión y cubrirlos con una prueba.
- En `src/winmm.rs` (línea 112), la cruceta resuelve las diagonales de forma asimétrica por el redondeo de 45 grados: NE se lee como Derecha, SE como Abajo, SW como Izquierda y NW como Arriba. Hace falta una regla explícita y probada.
- El mapa de botones debe ser por dispositivo (por ejemplo, por `wMid` y `wPid`), no un mapa único para todos los mandos WinMM.
- Un mando visible a la vez en XInput y en WinMM debe contarse una sola vez.
- El `unsafe` de producción solo puede vivir donde `AGENTS.md` lo permite (`infra-player` y las integraciones nativas de `ui-gpui`), con su comentario `// SAFETY:`.

Revisión cruzada: Claude Sonnet, 2026-12-20, aprobar con cambios (aplicados).
