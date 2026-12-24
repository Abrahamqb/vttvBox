> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: carpetas de cada sistema

## AD-141: Separar los datos de la caché en Linux y macOS
Date: 2026-12-24
Context: las imágenes y el vídeo temporal pueden ocupar varios GB y estaban junto a la base de datos.
Options:
- A) Datos y caché en las carpetas propias de cada sistema, sin cambiar Windows.
- B) Dejarlo todo junto. Las copias de seguridad de Linux y macOS incluirían la caché.
- C) Separarlos también en Windows. Allí las dos cosas van en `%LOCALAPPDATA%`, y moverlas no aporta nada.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences: un solo módulo, `locations.rs` de `infra-store`, decide todas las rutas. Al primer arranque se mueve lo que hubiera en la carpeta anterior. Si no se puede mover, se vuelve a descargar.
Status: active
