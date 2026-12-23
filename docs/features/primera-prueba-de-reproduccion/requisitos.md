> Estado: aprobado
> Última actualización: 2026-12-18
> Modo: new-project

# Requisitos: primera prueba de reproducción

Corte que lleva a un espectador desde el catálogo hasta reproducir una película con pista de audio y subtítulos. Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance.

## Funcionales

### RF-01.1: Datos de TMDB para películas y series

Refines: RF-01
El sistema debe obtener de TMDB el nombre, el año, la sinopsis y el póster de los títulos que muestra en las listas.

### RF-02.1: Listas de películas y de series

Refines: RF-02
El sistema debe mostrar al abrirse una lista de películas y una lista de series, cada elemento con póster, nombre y sinopsis. Los títulos de las listas provienen de TMDB. [inferido: el usuario no indicó qué criterio llena las listas]

### RF-10.1: Atribución de TMDB visible

Refines: RF-10
El sistema debe mostrar la atribución a TMDB en la interfaz principal. [inferido]

### RF-03.1: Agregar, ver y quitar addons

Refines: RF-03
El sistema debe permitir agregar un addon indicando la dirección de su manifiesto, ver la lista de addons instalados y quitar uno. Los addons instalados deben conservarse al reiniciar. [inferido: la conservación al reiniciar]

### RF-12.1: Aviso antes de agregar un addon

Refines: RF-12
El sistema debe mostrar un aviso de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo responsabilidad del usuario, y agregar el addon solo si el usuario lo acepta.

### RF-04.1: Elegir un stream de una película

Refines: RF-04
El sistema debe mostrar, al seleccionar una película, los streams que ofrecen los addons instalados y permitir elegir uno.

### RF-05.1: Reproducir una película en los formatos de referencia

Refines: RF-05
El sistema debe reproducir el stream elegido de una película cuando está en HLS, en MKV o en MP4.

### RF-06.1: Cambiar la pista de audio

Refines: RF-06
El sistema debe listar las pistas de audio del stream en reproducción y permitir cambiar de una a otra sin volver a empezar la película.

### RF-07.1: Elegir y quitar subtítulos

Refines: RF-07
El sistema debe listar los subtítulos disponibles del stream en reproducción, permitir mostrar uno, cambiarlo y ocultarlos.

## No funcionales

### RNF-02.1: Instalación nueva sin addons

Refines: RNF-02
Una instalación nueva debe tener 0 addons instalados, el código y la configuración por defecto no deben contener direcciones de addons (salvo la del servicio de subtítulos de respaldo, AD-74), y el motor de torrents debe estar apagado: sin conexiones a redes de torrents ni datos de torrents en disco (texto cambiado el 2026-12-20, AD-34).

### RNF-04.1: Espera a un addon

Refines: RNF-04
Al consultar a un addon, el sistema debe esperar como máximo 45 segundos (AD-124) con una conexión estable de más de 15 Mbps, y entre 30 y 60 segundos con 15 Mbps o menos o con caídas. Agotado el tiempo, debe mostrar un error y seguir funcionando.
