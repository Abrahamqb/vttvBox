> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24). Programarla sigue reservado al usuario
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: listas propias

Los números HU-108 y HU-109 son provisionales hasta que se aprueben.

## HU-108: Agregar mi lista

Cubre: RF-L1, RNF-L1 y RNF-L2.

**Historia.** Como espectador, quiero agregar la dirección de mi propia lista M3U, para tener mis canales en la misma aplicación.

**Criterios de aceptación.**

1. CA-108.1: En una instalación nueva, la sección está vacía, explica qué es una lista M3U y ofrece «Agregar lista». No nombra ni enlaza ninguna.
2. CA-108.2: Antes de guardar la primera lista sale un aviso de que las listas son ajenas al proyecto y se usan bajo responsabilidad de la persona. Si no se acepta, no se guarda ni se consulta nada.
3. CA-108.3: Tras agregarla se ven los nombres de sus canales. Actualizar vuelve a leerla. Quitar borra la lista y su dirección.
4. CA-108.4: La pantalla muestra solo el servidor de la lista. Una dirección con usuario y clave no aparece en registros, errores ni exportaciones.
5. CA-108.5: Una lista inaccesible, una no válida y una que supera el límite dan mensajes distintos, y la lista anterior se conserva.
6. CA-108.6: Una lista de internet no puede abrir direcciones IP privadas escritas en ella. Una lista de la red local sí.
7. CA-108.7: En modo Televisión se escribe `https://ejemplo.invalid/a_b.m3u?x=1` solo con mando.

**Estado.** documento aprobado (2026-12-24); hacerla está por decidir. Decisión propuesta [AD-153](decisiones.md#ad-153-listas-m3u-aportadas-por-la-persona).

## HU-109: Ver un canal en directo

Cubre: RF-L2.

**Historia.** Como espectador, quiero buscar un canal de mi lista y verlo, para no usar otra aplicación.

**Criterios de aceptación.**

1. CA-109.1: Escribir parte del nombre deja solo los canales que coinciden.
2. CA-109.2: Con una lista local de 20.000 canales, el foco se mueve dentro del umbral de RNF-09.
3. CA-109.3: Un canal se reproduce con la etiqueta «En directo», sin barra de tiempo, saltos, siguiente episodio ni «Omitir intro».
4. CA-109.4: Tras ver un canal 10 minutos, «Continuar viendo» no cambia.
5. CA-109.5: Si el canal no abre o se corta, se ofrecen «Reintentar» y volver a la lista.

**Estado.** documento aprobado (2026-12-24); hacerla está por decidir. Decisión propuesta [AD-153](decisiones.md#ad-153-listas-m3u-aportadas-por-la-persona).
