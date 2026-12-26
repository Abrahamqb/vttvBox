> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: addons completos

Origen: la prueba con addons externos del usuario del 2026-12-21 (`docs/04-calidad.md`). El usuario aprobó HU-35 a HU-39; HU-38 y HU-39 siguen sin hacer. HU-41 la pidió el usuario el 2026-12-21. Las pruebas usan el addon de prueba propio (`experiments/test-addon/`) y `wiremock`; ningún criterio exige contenido protegido ni nombra addons de terceros (RNF-02). Los requisitos están en `requisitos.md`.

## HU-35: Ver los catálogos de los addons instalados

Cubre: RF-24.1. Aprobada por el usuario el 2026-12-23.

**Historia.** Como espectador, quiero ver los catálogos que declaran mis addons, además del propio, para explorar lo que cada addon ofrece.

**Criterios de aceptación.**

1. CA-35.1: Con un addon que declara catálogos de películas o series, en esa pantalla hay un botón «Catálogos» junto al título. Abre una lista agrupada por addon, con el nombre que declara el manifiesto. El elegido ocupa la rejilla y su nombre queda en el botón.
2. CA-35.2: Un título de un catálogo de addon abre su ficha, con las mismas acciones que los demás.
3. CA-35.3: Sin addons que declaren catálogos de ese tipo no hay botón. Los que exigen algo antes, como una búsqueda, no salen.
4. CA-35.4: Al quitar el addon, sus catálogos desaparecen y, si se estaba viendo uno, vuelve el catálogo propio.
5. CA-35.5: Un catálogo que no responde muestra el error y «Reintentar» en su rejilla, y el resto de la pantalla sigue funcionando.
6. CA-35.6: «Todo» o cualquier género vuelve al catálogo propio. Los catálogos que lo permiten cargan más al desplazarse.

**Estado.** verificada en Windows (2026-12-24). Decisión [AD-127](decisiones.md#ad-127-catálogos-de-los-addons-en-películas-y-series).

## HU-36: Pedir subtítulos a los addons

Cubre: RF-25.1, RF-07. Aprobada por el usuario el 2026-12-23.

**Historia.** Como espectador, quiero que la aplicación pida subtítulos a mis addons de subtítulos y los ofrezca al reproducir, para elegir uno aunque el stream no traiga ninguno.

**Criterios de aceptación.**

1. CA-36.1: Al reproducir se piden subtítulos del título, y del episodio si es una serie, a los addons instalados que los declaran para ese tipo.
2. CA-36.2: Los recibidos aparecen en el selector de pistas con el nombre del addon, junto a los del propio stream, y se pueden activar, cambiar y quitar (criterios de HU-05). De cada addon salen hasta 3 por idioma, en español y en inglés, con los más parecidos a la fuente primero.
3. CA-36.3: Un addon de subtítulos que falla o tarda más de 15 segundos no retrasa el video ni deja un error en pantalla.
4. CA-36.4: Sin addons de subtítulos instalados, el selector se comporta como antes.
5. CA-36.5: OpenSubtitles (HU-41) solo se consulta si ni el stream ni los addons dieron con qué cumplir.

**Estado.** implementada (2026-12-23); pendiente de los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-126](decisiones.md#ad-126-subtítulos-de-los-addons-instalados).

## HU-37: Pedir a cada addon solo lo que declara

Cubre: RF-26.1, RNF-14.1. Aprobada por el usuario el 2026-12-21.

**Historia.** Como espectador, quiero que cada addon reciba solo las peticiones que su manifiesto declara, para no ver errores de addons que nunca ofrecieron ese recurso.

**Criterios de aceptación.**

1. CA-37.1: Con un addon que no declara el recurso de streams, la aplicación no le envía peticiones de streams (se observa en el addon de prueba).
2. CA-37.2: Con un addon de catálogo o de subtítulos instalado, la lista de streams de una ficha no muestra ningún recuadro de error de ese addon.
3. CA-37.3: Un addon solo recibe peticiones de los tipos (película, serie) que declara.
4. CA-37.4: Un addon que declara streams y falla no aparece en la lista ni deja un recuadro de error; el fallo queda en el registro sin direcciones (cambiado el 2026-12-21, AD-76).

**Estado.** implementada (2026-12-21) para el recurso de streams (AD-76) y observada en Windows (2026-12-24); pendiente de revisión cruzada.

## HU-38: Identificadores que no son de IMDb

Cubre: RF-27.1. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero que los addons que identifican los títulos de otra forma (por ejemplo los de anime) puedan darme fuentes, para no perder sus streams.

**Criterios de aceptación.**

1. CA-38.1: Con un addon que declara un prefijo de identificador distinto de IMDb, la aplicación le pide streams con un identificador de ese prefijo cuando conoce uno para el título.
2. CA-38.2: Con el mismo addon, un título sin identificador de ese prefijo no genera una petición inválida ni un error visible.
3. CA-38.3: Los addons que solo usan IMDb siguen recibiendo el identificador de IMDb (AD-23, AD-32).
4. CA-38.4: Un identificador alterno que no encaja con el formato declarado se descarta antes de entrar al dominio, con validación tipada.

**Estado.** aprobada (2026-12-24), sin implementar. Pendiente la decisión de dónde sale el identificador alterno (pregunta abierta de `requisitos.md`).

## HU-39: Avisar de los streams descartados

Cubre: RF-28.1, RNF-13.1. Aprobada el 2026-12-24.

**Historia.** Como espectador, quiero saber cuando se descartan streams de un addon, para no creer que el addon no los ofreció.

**Criterios de aceptación.**

1. CA-39.1: Con un addon de prueba que devuelve streams sin `url` http(s) ni `infoHash`, la aplicación registra cuántos se descartaron y de qué addon (por nombre, nunca con la URL).
2. CA-39.2: El registro o aviso no contiene URLs de streams con credenciales ni datos personales.
3. CA-39.3: Los streams válidos de la misma respuesta se muestran con normalidad.
4. CA-39.4: Con una respuesta sin descartes, no se emite aviso ni registro de descarte.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-41: Subtítulos de respaldo cuando la fuente no trae ninguno

Cubre: RF-25.2, RF-07. Pedida por el usuario el 2026-12-21.

**Historia.** Como espectador, quiero que la aplicación busque subtítulos en OpenSubtitles cuando ni el addon ni el video traen ninguno, para no quedarme sin ellos.

**Criterios de aceptación.**

1. CA-41.1: Al reproducir una fuente sin subtítulos del addon ni del propio video, aparecen en el selector de pistas subtítulos en español o inglés, si el servicio los tiene, con el origen "OpenSubtitles".
2. CA-41.2: Si el addon o el video ya traen subtítulos, no se consulta el servicio.
3. CA-41.3: Un fallo del servicio no retrasa ni detiene el video y no muestra ningún error.
4. CA-41.4: Ningún subtítulo se activa solo: lo elige el usuario, como hoy. Con un idioma de subtítulos elegido en el perfil rige HU-60 (2026-12-24).
5. CA-41.5: Configuración → Acerca de (HU-76) muestra «Se piden a tus addons que los ofrecen. Si aun así falta el idioma de tu perfil, vttvBox los busca en OpenSubtitles. Quien los sirve recibe tu dirección IP y el título o episodio.» (AD-74, AD-79).

**Estado.** en progreso (2026-12-21): implementada según AD-74, con pruebas automáticas. Falta la observación en la aplicación (ver `docs/04-calidad.md`).

## HU-67: Exportar e importar los addons

Cubre: RF-03.3, RF-12.1. Pedida por el usuario el 2026-12-22.

**Historia.** Como espectador, quiero guardar mis addons en un archivo JSON y cargarlos desde él, para no volver a escribir sus direcciones en otro equipo o tras reinstalar.

**Criterios de aceptación.**

1. CA-67.1: En Configuración → Fuentes, «Exportar» pide dónde guardar y escribe un JSON con el nombre y la dirección de cada addon instalado, en su orden. Sin addons no se muestra.
2. CA-67.2: «Importar» pide un archivo e instala los addons que falten. Antes hay que haber aceptado los riesgos (CA-76.4); sin eso no se abre el selector y se explica por qué.
3. CA-67.3: Los ya instalados no cambian. Un addon que no responde o no es válido se nombra en pantalla y no impide instalar los demás.
4. CA-67.4: Un archivo que no es una lista de addons, está vacío, supera 1 MB o tiene más de 100 addons muestra un error y no cambia nada.
5. CA-67.5: Antes de exportar se avisa de que el archivo puede incluir claves y no debe compartirse.
6. CA-67.6: Cancelar el selector no cambia nada.

**Estado.** Implementada (2026-12-22), pendiente de observar en la aplicación. Decisión [AD-113](decisiones.md#ad-113-lista-de-addons-en-un-archivo-json).
