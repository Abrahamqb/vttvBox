> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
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

## AD-146: El espacio para imágenes se elige en Almacenamiento
Date: 2026-12-24
Context: HU-49 puso el control en Catálogo cuando no existía la sección Almacenamiento. El usuario pidió moverlo.
Decision: el control vive solo en Almacenamiento, en el grupo de archivos temporales. El caso de uso, las opciones y la clave guardada no cambian.
Consequences: sustituye la ubicación de CA-49.5. Lo elegido antes se conserva.
Status: active
