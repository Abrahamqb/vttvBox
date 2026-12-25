> Estado: aprobado por el usuario el 2026-12-24 (la herramienta); los detalles son propuesta del asistente
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: optimización del dibujo

## AD-155: La medida sale de un script y de un contador en la aplicación
Date: 2026-12-24
Context: HU-110 pide medir CPU, GPU, memoria y fotogramas con una sola orden, sin tocar los datos reales. Windows da los tres primeros desde fuera; cuántas veces se dibuja la interfaz solo lo sabe la aplicación.
Options:
- A) Un programa ajeno que cuente fotogramas (PresentMon). Nada que añadir a la aplicación, pero hay que descargarlo y pide permisos.
- B) Un script de Python sin dependencias, `scripts/medir.py`, y un contador en `AppRoot` que solo anota si existe la variable `VTTVBOX_TEST_FRAMES`, como ya hace `VTTVBOX_TEST_SILENT` con el sonido.
Decision: B.
Consequences:
- El contador va también en la versión publicada, sin efecto si la variable no está.
- Cuenta dibujos de la interfaz, no fotogramas del vídeo.
- Cada toma parte de una copia de los datos de prueba y se comprueba qué vídeo abrió: si no, lo visto en una toma cambiaba el vídeo de la siguiente.
- Solo mide en Windows.
Status: active
