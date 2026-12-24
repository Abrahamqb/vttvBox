> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: modo portable

## Orden

1. HU-97.
2. HU-98.

## Riesgos

- Dentro de un paquete `.app` de macOS o de un AppImage no se puede guardar junto al ejecutable. Hoy no se publica ninguno de los dos: hay que resolverlo al crearlos.
- Un cambio de modo pedido con una compilación anterior a AD-144 y sin terminar aparece como pedido en otro equipo. Basta con volver a pulsar el interruptor.
- `cargo clean` borra la carpeta portable de una compilación de desarrollo.

## Pendiente de verificar

- CA-98.8: un USB y dos equipos.
- CA-98.9: cortar la aplicación durante un torrent en Linux o macOS, tras cambiar el modo.

## Ajustes durante la verificación (2026-12-24)

- CA-98.7 pedía decir que los datos del equipo se pueden borrar. Si también se usa ahí la versión normal, ese texto haría borrar datos en uso. Ahora solo dice dónde están y que en modo portable no se usan.
- Los fallos se muestran junto al control que los causa. Al final de la sección quedaban fuera de la vista.
- Cada cambio de modo conserva los datos anteriores del destino, así que los `vttvbox-anterior-N.db` se acumulan. Limpiarlos queda para otra historia.

## Correcciones tras la revisión (2026-12-24)

El usuario pidió corregir tres fallos hallados al releer el código: el vídeo temporal que quedaba en la carpeta anterior, el cambio pendiente que se aplicaba en otro equipo y la copia fallida sin aviso (CA-98.4, CA-98.8, CA-98.9 y CA-100.7, AD-144). El primero no ocurre en Windows: se dedujo leyendo el código y la prueba con un torrent real lo desmintió. La limpieza se mantiene por Linux y macOS.

## Autorización

Autorizado al agente (2026-12-24): documentar, implementar, hacer commit y push a `develop`. Reservado al usuario: revisar este corte, borrar los datos antiguos y el pull request a `main`.
