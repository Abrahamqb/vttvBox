> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: ubicación de los archivos

## HU-99: Ver dónde se guarda todo

Cubre: RF-31.

**Historia.** Como persona que usa vttvBox, quiero ver dónde guarda sus archivos, para copiarlos o borrarlos si quiero.

**Criterios de aceptación.**

1. CA-99.1: Configuración → Almacenamiento muestra la carpeta de los datos y la de las imágenes y el vídeo temporal, y coinciden con las que se usan de verdad.
2. CA-99.2: Cada carpeta tiene un botón que la abre en el explorador de archivos.
3. CA-99.3: La sección se recorre con teclado y con mando.

**Estado.** implementada, sin verificar (2026-12-24): faltan el mando y recorrer la sección entera con el teclado.

## HU-100: Elegir dónde va lo descargado

Cubre: RF-31 y RNF-11.3.

**Historia.** Como persona con poco espacio en el disco principal, quiero guardar las imágenes y el vídeo temporal en otro disco, para no llenarlo.

**Criterios de aceptación.**

1. CA-100.1: Tras elegir una carpeta y volver a abrir vttvBox, las imágenes y el vídeo temporal se guardan en ella, dentro de `vttvBox-descargas`.
2. CA-100.2: «Usar la predeterminada» vuelve a la ruta por defecto al volver a abrir.
3. CA-100.3: Los archivos que ya hubiera en la carpeta elegida siguen intactos tras encender y apagar el motor de torrents y tras llenarse el espacio para imágenes.
4. CA-100.4: Si la carpeta elegida ya tiene una `vttvBox-descargas` que no creó vttvBox, o no se puede escribir en ella, no se acepta y la pantalla lo dice.
5. CA-100.5: Si al arrancar falta la carpeta elegida, por ejemplo por un disco desconectado, se usa la predeterminada y la elección se conserva.
6. CA-100.6: Al cambiar de carpeta, las imágenes guardadas en la anterior se borran.
7. CA-100.7: Al abrir tras cambiar de carpeta, el vídeo temporal que quedara en la anterior se borra, y nada más de ella.

**Estado.** implementada, sin verificar (2026-12-24): faltan una carpeta de solo lectura y la limpieza del vídeo en Linux o macOS. Decisiones AD-143 y AD-144.

## HU-103: Todo el espacio en un solo sitio

Cubre: RF-31.

**Historia.** Como persona que cuida su disco, quiero elegir el espacio para imágenes en Almacenamiento, junto a la carpeta donde se guardan, para no buscarlo en Catálogo.

**Criterios de aceptación.**

1. CA-103.1: Configuración → Almacenamiento ofrece el espacio para imágenes (128 MB, 256 MB, 512 MB y 1 GB) con el actual marcado, y Catálogo ya no lo muestra.
2. CA-103.2: Elegir otro espacio se conserva al reabrir, y bajarlo libera el espacio en el momento.
3. CA-103.3: Si no se puede guardar la elección, se dice junto a las opciones y sigue marcada la anterior.

**Estado.** implementada, sin verificar (2026-12-24): faltan un fallo al guardar y ver que bajar el espacio lo libera. Decisión AD-146.
