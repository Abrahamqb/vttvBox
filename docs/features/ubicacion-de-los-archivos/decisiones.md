> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: ubicación de los archivos

## AD-143: Lo descargado va siempre en una subcarpeta propia y marcada
Date: 2026-12-24
Context: el motor de torrents borra su carpeta entera y la caché de imágenes borra lo que no reconoce. En una carpeta elegida por la persona, eso borraría archivos suyos.
Options:
- A) Usar siempre `vttvBox-descargas` dentro de la carpeta elegida, con un archivo que la identifica. Sin ese archivo no se usa.
- B) Aceptar solo carpetas vacías. Más tarde se podrían guardar otros archivos en ella.
- C) Cambiar el motor y la caché para que borren archivo por archivo. Es más código y un fallo volvería a borrar archivos ajenos.
Decision: A (elegida por el asistente con el trabajo delegado por el usuario).
Consequences: la elección se guarda en la base de datos y se aplica al volver a abrir. El último Inicio, que ocupa unos KB, se queda en la carpeta por defecto. Las imágenes de la carpeta anterior se borran al cambiar y se vuelven a descargar.
Status: active
