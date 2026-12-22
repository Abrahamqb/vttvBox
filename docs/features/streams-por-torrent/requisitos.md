> Estado: aprobado
> Última actualización: 2026-12-21
> Modo: new-feature

# Requisitos: streams por torrent

Tercer corte. Permite reproducir los streams de addons que entregan torrents en lugar de una dirección HTTP, con un motor de torrents integrado en la aplicación y apagado por defecto (AD-34). Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance.

## Funcionales

### RF-11.1: Activar y apagar el motor de torrents

Refines: RF-11
El sistema debe activar el motor de torrents solo tras un aviso que el usuario acepte, y permitir apagarlo desde la aplicación. Apagado, no debe quedar ninguna conexión a redes de torrents ni datos de torrents en disco.

### RF-11.2: Reproducir streams que necesitan el motor

Refines: RF-11
El sistema debe mostrar los streams de torrent que ofrecen los addons y reproducirlos con el motor cuando está activo. Con el motor apagado, debe mostrar esos streams indicando que lo necesitan y ofrecer activarlo. [inferido: mostrarlos marcados en lugar de ocultarlos es propuesta del asistente, sin objeción del usuario]

### RF-11.3: Descartar lo que no es multimedia

Refines: RF-11
El sistema debe descartar los archivos que no son multimedia de los streams que ofrecen los addons. De un torrent solo se guardan en disco archivos de video, aunque contenga otros.
Fuente: declaración del usuario (2026-12-21): descartar `.exe`, `.bin` u otro archivo que no sea multimedia, también cuando acompaña a un `.mkv` en el mismo torrent.

### RF-11.4: Datos dañados de un torrent

Refines: RF-11
El sistema debe descartar los datos de un torrent que no coinciden con su hash, avisar al usuario de que la fuente no es confiable y seguir la reproducción sin ellos si no llegan bien a tiempo.
Fuente: declaración del usuario (2026-12-21).

## No funcionales

### RNF-05.1: Sin puertos de escucha

Refines: RNF-05
Con el motor de torrents activo, la aplicación debe tener 0 puertos TCP en escucha.

Sigue aplicando RNF-02.1: una instalación nueva tiene el motor apagado.

## Ventana de caché (2026-12-21)

### RF-11.5: Reproducir sin descargar el archivo entero

Refines: RF-11
El sistema debe reproducir un video de torrent conservando en disco solo una ventana que avanza con la lectura: casi toda por delante, con un margen por detrás, y el usuario puede elegir su tamaño.
Fuente: declaración del usuario (2026-12-21): ver un torrent de cualquier tamaño sin descargarlo entero, con los mismos datos y sin recomprimir.

### RNF-15.1: Disco acotado

Refines: RNF-15
Con el motor activo, los datos de torrents en disco deben ocupar como máximo el límite elegido más la tolerancia de AD-78.
