> Estado: aprobado por el usuario el 2026-12-24 al pedir la feature completa
> Última actualización: 2026-12-24
> Modo: new-feature

# Plan: orden en la documentación

## Orden

1. HU-85: la CI no puede exigir cero errores antes de corregirlos.
2. HU-86.

## Pendiente de que el equipo lo revise

- AD-28 y AD-29 se reconstruyeron a partir del código. De AD-27 no quedó ningún rastro.
- El usuario aprobó HU-29 a HU-34 el 2026-12-24, sin implementar. HU-33 sigue abierta, aunque HU-60 y HU-64 ya cubren casi todo lo que pide.
- RNF-10.1 no tenía historia. Ahora la cubre CA-10.8, que falta observar en las tres resoluciones.
- En HU-19, las filas `blocked` del 2026-12-20 están después de las `pass` del 2026-12-21, así que el recuento usa las antiguas. No se movieron para no cambiar resultados.

## Riesgos

- Es un cambio grande en archivos que edita todo el equipo. Conviene hacerlo cuando nadie tenga cambios pendientes en `docs/`.

## Autorización

Autorizado al agente el 2026-12-24: hacerla completa, con commits y push a `develop`.
