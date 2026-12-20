> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Requisitos: streams por torrent

Tercer corte. Permite reproducir los streams de addons que entregan torrents en lugar de una dirección HTTP, con el servidor de streaming como módulo opcional (AD-12, AD-31). Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance.

## Funcionales

### RF-11.1: Activar, apagar y quitar el servidor de streaming

Refines: RF-11
El sistema debe ofrecer descargar el servidor de streaming solo tras un aviso que el usuario acepte, en la versión fijada en el repositorio, y permitir apagarlo y quitarlo desde la aplicación. Apagado, no debe quedar ningún proceso; quitado, ningún archivo del módulo.

### RF-11.2: Reproducir streams que necesitan el servidor

Refines: RF-11
El sistema debe mostrar los streams de torrent que ofrecen los addons y reproducirlos a través del servidor de streaming cuando está activo. Con el servidor apagado o ausente, debe mostrar esos streams indicando que lo necesitan y ofrecer activarlo. [inferido: mostrarlos marcados en lugar de ocultarlos es propuesta del asistente, sin objeción del usuario]

## No funcionales

### RNF-05.1: El servidor de streaming solo atiende al propio equipo

Refines: RNF-05
El servidor de streaming debe aceptar conexiones solo en `127.0.0.1`: 0 puertos suyos en escucha en otras interfaces.
Fuente: `AGENTS.md` §6 (el servidor corre en el dispositivo del usuario y el proyecto no hace proxy de streams de terceros).

Sigue aplicando RNF-02.1: una instalación nueva no tiene el módulo ni proceso de servidor de streaming.
