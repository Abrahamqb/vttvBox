> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: inglés y traducción

## HU-93: Usar la aplicación en inglés

Cubre: RF-29.

**Historia.** Como usuario que no habla español, quiero la interfaz en inglés, para entender cada pantalla.

**Criterios de aceptación.**

1. CA-93.1: Configuración permite elegir español o inglés, y la interfaz cambia.
2. CA-93.2: La elección sigue después de reiniciar.
3. CA-93.3: En una instalación nueva, la aplicación usa el idioma del sistema si es uno de los dos, y si no, inglés.
4. CA-93.4: Con inglés elegido, un recorrido por todas las pantallas, avisos y errores no muestra textos propios en español.
5. CA-93.5: Los textos en inglés no se cortan ni se superponen en los modos Escritorio y Televisión.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-94: Añadir o corregir un idioma sin tocar la interfaz

Cubre: RF-29.

**Historia.** Como integrante del equipo, quiero los textos fuera del código de las pantallas, para traducir sin riesgo.

**Criterios de aceptación.**

1. CA-94.1: Los textos de la interfaz están en un único lugar por idioma.
2. CA-94.2: La CI falla si a un idioma le falta un texto que otro tiene.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-95: Contribuir desde otro país

Cubre: RNF-03.6.

**Historia.** Como persona que solo lee inglés, quiero el repositorio en inglés, para poder contribuir.

**Criterios de aceptación.**

1. CA-95.1: `README.md`, `CONTRIBUTING.md` y `AGENTS.md` están en inglés.
2. CA-95.2: Los comentarios públicos del código están en inglés.
3. CA-95.3: Los documentos nuevos se escriben en inglés, y `AGENTS.md` lo indica.

**Estado.** aprobada (2026-12-24), sin implementar.
