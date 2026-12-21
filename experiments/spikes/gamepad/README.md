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
| Entrega de eventos simulados hasta GPUI | pass | Nueve acciones llegaron a los manejadores de la rejilla y se comprobó el foco en cada una. La simulación incluyó zona muerta, un borde de la rejilla, botones sostenidos, desconexión y reconexión. |
| Latencia simulada, muestra → GPUI | pass | Nueve muestras entre 97 y 177 µs, mediana de 144 µs. Sin un umbral de aceptación acordado, se registra como medida de referencia. |
| Repetición simulada | pass | Una pulsación sostenida produjo repeticiones a los 325 ms y 124 ms después. Se observó una sola activación al mantener el botón principal. |
| Detección del mando conectado en WinMM | pass | La consulta devolvió un mando con seis ejes, catorce botones y cruceta POV. El spike lo detectó al abrir la ventana. |
| Detección del mismo mando en XInput 1.4 | fail | La consulta devolvió cero mandos XInput en el mismo equipo y sesión. |
| Movimiento del foco con el mando físico en las cuatro direcciones | pass | Mando genérico del usuario en modo DirectInput, visto por WinMM y no por XInput. Ejecución `--winmm` con el mapa por defecto 1 y 2, cerrada antes de los 3 minutos a petición del usuario. El registro muestra Up, Down, Left y Right moviendo `cell`. |
| Aceptar con el botón WinMM 1 | pass | Activate fijó `selection`. |
| Volver con el botón WinMM 2 | pass | Back dejó `selection=None`. |
| Latencia física, muestra → GPUI | pass | Entre 89 y 215 µs en la sesión. Solo como referencia, con el mismo alcance de medida descrito arriba. |
| Cruceta frente a stick por separado | blocked | El registro no distingue la fuente. |
| Repetición al mantener con el mando físico | blocked | No se observó de forma separable. |
| Conexión y desconexión en caliente con el mando físico | blocked | No se probó. |

Recomendación para HU-13 [propuesta, no aprobada]: usar WinMM como vía principal mediante `windows-sys` 0.61.2 (ya en el lockfile, de Microsoft, con licencia MIT o Apache-2.0), con el mapa 1 = aceptar y 2 = volver verificado solo para este mando, y XInput para los mandos que lo expongan. No añade ninguna dependencia nueva.
