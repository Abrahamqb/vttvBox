> Estado: aprobado por el usuario el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: optimización del dibujo

Orden conjunto con [calidad de vídeo](../calidad-de-video/plan.md), porque el vídeo es hoy el mayor gasto:

1. HU-110: herramienta y medidas. Sirve a las dos features.
2. HU-115 a HU-118 (calidad de vídeo): el vídeo por GPU.
3. HU-111: límite de fotogramas en los adornos. Poco cambio y ahorro directo en monitores rápidos.
4. HU-112: reposo.
5. HU-114: la sección Rendimiento completa, primero con lo de la interfaz. El grupo «Vídeo» crece con cada corte de calidad de vídeo.
6. HU-113: separar la barra del contenido y reutilizar lo ya dibujado. Es la que más código toca, y en GPUI redibujar una parte también redibuja lo que la contiene, así que empieza con una prueba desechable. Necesita una decisión registrada antes de tocar el código.

HU-119, el monitor de recursos en el reproductor, va después de HU-116, porque esa historia cambia de dónde sale el vídeo. Aprobada por el usuario el 2026-12-24 e implementada ese día en Windows. Para cerrarla faltan un mando (CA-119.2), un equipo con Linux o macOS (CA-119.6) y un episodio con intro conocida (CA-119.7).

Fuera de esta feature: quitar animaciones. Esta feature no necesita modificar GPUI; la de vídeo quizá sí, y allí queda como pregunta.

## Autorización

Aprobados por el usuario los requisitos, las historias y el plan (2026-12-24). Reservado al usuario: el mockup de HU-114 y la decisión de HU-113 antes de programarlas.
