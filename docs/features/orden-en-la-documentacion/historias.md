> Estado: aprobado por el usuario el 2026-12-24 al pedir la feature completa
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: orden en la documentación

## HU-85: Confiar en las referencias de la documentación

Cubre: RNF-03.4.

**Historia.** Como integrante del equipo, quiero que cada identificador lleve a una definición, para no tomar decisiones con referencias rotas.

**Criterios de aceptación.**

1. CA-85.1: El comprobador termina con 0 errores sobre `docs/`.
2. CA-85.2: HU-29 a HU-34 tienen criterios de aceptación o figuran como retiradas en `docs/01-alcance.md`.
3. CA-85.3: Las referencias a las decisiones 27, 28 y 29, que no existen, llevan a una decisión existente o explican que ese número no se usó.
4. CA-85.4: El registro solo usa `pass`, `fail` o `blocked` como resultado.
5. CA-85.5: Ningún criterio cambia de resultado por esta limpieza: los totales de antes y después coinciden, sin contar los criterios nuevos.

**Estado.** verificada (2026-12-24).

## HU-86: Impedir que la documentación se vuelva a romper

Cubre: RNF-03.4.

**Historia.** Como integrante del equipo, quiero que la CI compruebe la documentación, para enterarme en el momento de un error.

**Criterios de aceptación.**

1. CA-86.1: Un push a `develop` con una referencia a un criterio inexistente hace fallar `CI gate`.
2. CA-86.2: Un push con la documentación correcta pasa ese control.
3. CA-86.3: La versión del comprobador que usa la CI está fijada.

**Estado.** por verificar (2026-12-24). Decisión AD-139.
