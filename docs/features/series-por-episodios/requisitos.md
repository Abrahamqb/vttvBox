> Estado: aprobado
> Última actualización: 2026-12-20
> Modo: new-feature

# Requisitos: series por episodios

Segundo corte. Lleva a un espectador desde la lista de series hasta reproducir un episodio con las mismas opciones que una película. Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance.

## Funcionales

### RF-08.1: Elegir temporada y episodio y reproducirlo

Refines: RF-08
El sistema debe permitir, al seleccionar una serie de la lista, elegir una de sus temporadas y uno de sus episodios, ver los streams que ofrecen los addons instalados para ese episodio y reproducir uno con la misma elección de pista de audio y de subtítulos que una película. Las temporadas y los episodios, con su número y nombre, provienen de TMDB. [inferido: el usuario no indicó de dónde salen temporadas y episodios; se toma TMDB por RF-01]

## No funcionales

Este corte no añade requisitos no funcionales. Aplican RNF-02.1 y RNF-04.1 de `docs/features/primera-prueba-de-reproduccion/requisitos.md` a las consultas de streams de episodios.
