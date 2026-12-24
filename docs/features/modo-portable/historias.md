> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: modo portable

## HU-97: Llevar vttvBox en una carpeta

Cubre: RF-30.

**Historia.** Como persona que lleva vttvBox en un USB, quiero que guarde todo a su lado, para no dejar archivos en cada equipo.

**Criterios de aceptación.**

1. CA-97.1: Con una carpeta `vttvBox-datos` junto al ejecutable, la aplicación guarda ahí la base de datos, las imágenes, el vídeo temporal y el último Inicio, y no crea `vttvBox` en la carpeta de datos del sistema.
2. CA-97.2: Una carpeta `vttvBox-datos` vacía empieza sin perfiles: no se copian los datos que haya en el equipo.
3. CA-97.3: Sin esa carpeta, la aplicación usa la carpeta del sistema, como hasta ahora.

**Estado.** implementada, sin verificar (2026-12-24): falta observar el vídeo temporal. Decisión AD-142.

## HU-98: Activar el modo portable desde Configuración

Cubre: RF-30 y RNF-11.2.

**Historia.** Como persona que ya usa vttvBox, quiero activar o quitar el modo portable sin perder nada, para no tener que copiar archivos a mano.

**Criterios de aceptación.**

1. CA-98.1: En Configuración → Almacenamiento hay un interruptor «Modo portable», apagado por defecto. Al cambiarlo, la pantalla dice que se aplica al volver a abrir vttvBox.
2. CA-98.2: Al volver a abrir, los perfiles, la biblioteca, el progreso y los addons son los mismos, también lo que se hizo después de cambiar el interruptor.
3. CA-98.3: Si en el destino ya había datos de vttvBox, se conservan aparte con otro nombre.
4. CA-98.4: Si no se pueden copiar los datos, la aplicación abre con los de siempre, y Almacenamiento dice que no se copiaron y que se reintentará.
5. CA-98.5: Si no se puede escribir junto a la aplicación, el interruptor no cambia y la pantalla dice qué hacer.
6. CA-98.6: Volver a pulsar el interruptor antes de cerrar deja todo como estaba.
7. CA-98.7: En modo portable, si quedan datos en la carpeta del sistema, la pantalla dice dónde están y que en modo portable no se usan.
8. CA-98.8: Si el cambio se pidió en un equipo y vttvBox se abre antes en otro, aquí no se copia nada y se sigue en el modo de antes. Almacenamiento dice que está pendiente en el otro equipo, y al abrirla allí se completa.
9. CA-98.9: Al abrir tras cambiar de modo, el vídeo temporal que quedara en la carpeta anterior se borra.

**Estado.** implementada, sin verificar (2026-12-24): falta observar el progreso, los addons, el vídeo de un torrent real y el paso entre dos equipos. Decisiones AD-142 y AD-144.
