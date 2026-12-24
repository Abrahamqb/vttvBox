> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: carpetas de cada sistema

Hoy todo va a una sola carpeta. En Windows es la correcta, `%LOCALAPPDATA%\vttvBox`. En Linux y macOS los datos también están en su sitio, pero con ellos van las imágenes y el vídeo temporal, que esos sistemas guardan aparte.

## No funcionales

### RNF-01.1: Cada archivo en la carpeta que le toca

Refines: RNF-01
Característica ISO/IEC 25010: flexibilidad (adaptabilidad).
Lo que se puede volver a descargar debe ir a la carpeta de caché del sistema, y los datos de la persona, a la de datos.
Fuente: declaración del usuario (2026-12-24): buscar solución a dónde guarda la aplicación en Linux y macOS.
