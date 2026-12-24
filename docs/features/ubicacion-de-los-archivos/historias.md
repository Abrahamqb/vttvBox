> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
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

**Estado.** implementada, sin verificar (2026-12-24): faltan el vídeo temporal, un botón y el mando.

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

**Estado.** implementada, sin verificar (2026-12-24): faltan el vídeo temporal, una carpeta de solo lectura y los archivos ajenos con el motor de torrents. Decisiones AD-143 y AD-144.
