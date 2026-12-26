> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: auditoría de seguridad

## HU-90: Saber qué hay que proteger

Cubre: RNF-17.

**Historia.** Como integrante del equipo, quiero un modelo de amenazas breve, para dirigir la revisión a lo que importa.

**Criterios de aceptación.**

1. CA-90.1: Un documento en `docs/` enumera las entradas no confiables: addons, metadatos, subtítulos, torrents, archivos importados y vídeo.
2. CA-90.2: Cada entrada indica qué podría dañar y qué control existe hoy, con su ubicación en el código.
3. CA-90.3: El documento nombra lo que queda fuera de la revisión.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-91: Auditar antes de publicar

Cubre: RNF-17.

**Historia.** Como integrante del equipo, quiero una auditoría completa del código, para encontrar fallos antes que otra persona.

**Criterios de aceptación.**

1. CA-91.1: La auditoría termina sobre un commit identificado.
2. CA-91.2: Cada hallazgo queda como confirmado, descartado o sin confirmar, con su motivo.
3. CA-91.3: El informe completo no está en el repositorio público.

**Estado.** aprobada (2026-12-24), sin implementar.

## HU-92: Corregir lo confirmado

Cubre: RNF-17.

**Historia.** Como usuario, quiero que los fallos graves estén corregidos, para usar la aplicación sin ese riesgo.

**Criterios de aceptación.**

1. CA-92.1: Cada hallazgo confirmado alto o crítico tiene una corrección y una prueba de regresión que falla sin ella.
2. CA-92.2: Los hallazgos confirmados de menor gravedad tienen una decisión registrada: corregir o aceptar.
3. CA-92.3: Los detalles que permitan explotar un fallo no se publican antes que su corrección.

**Estado.** aprobada (2026-12-24), sin implementar.
