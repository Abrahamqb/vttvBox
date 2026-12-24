> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: omitir intros

## Funcionales

### RF-32.1: Botón para omitir la intro

Refines: RF-32
Mientras se ve la intro de una película o de un episodio, el reproductor debe ofrecer saltar a su final.
Fuente: declaración del usuario (2026-12-24): un sistema para omitir intros en series y películas.

### RF-32.2: La función se puede apagar

Refines: RF-32
La persona debe poder apagarla en Configuración. Apagada, no se consulta el servicio.
Fuente: propuesta del asistente del 2026-12-24, porque el servicio recibe qué título se ve. [inferido]

## No funcionales

### RNF-18.1: Un fallo del servicio no interrumpe el vídeo

Refines: RNF-18
Característica ISO/IEC 25010: fiabilidad (tolerancia a fallos).
Ante un error o una caída de la API, el vídeo sigue, no se muestra ningún aviso en pantalla y queda una nota en el terminal.
Fuente: declaración del usuario (2026-12-24).
