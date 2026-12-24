> Estado: propuesto
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: optimización del dibujo

1. HU-108: herramienta y medidas. Decide si el resto sigue en este orden.
2. HU-109: límite de fotogramas en los adornos. Poco cambio y ahorro directo en monitores rápidos.
3. HU-110: reposo.
4. HU-111: separar la barra del contenido y reutilizar lo ya dibujado. Es la que más código toca, y en GPUI redibujar una parte también redibuja lo que la contiene, así que empieza con una prueba desechable. Necesita una decisión registrada antes de tocar el código.

Si HU-108 muestra que el mayor gasto está en el vídeo, se propone una historia aparte antes de HU-111.

Fuera de esta feature: cambiar o modificar GPUI, y quitar animaciones.

## Autorización

Nada autorizado todavía. Falta que el usuario apruebe requisitos, historias y plan.
