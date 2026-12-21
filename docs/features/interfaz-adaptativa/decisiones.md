# Decisiones de interfaz adaptativa

## AD-38: Dirección visual e interacción de la interfaz adaptativa

**Fecha** 2026-12-20

**Contexto.** vttvBox necesita una identidad visual propia y una interfaz que se pueda recorrer en escritorio y a distancia. GPUI es la interfaz nativa principal (AD-10). La experiencia comprende Inicio, fichas, fuentes, reproductor, catálogo, búsqueda, biblioteca, perfiles y configuración.

**Decisión aprobada por el usuario.** Los [doce mockups originales](diseno.md) son la referencia para la composición, jerarquía y recorrido de cada pantalla. El modo Escritorio usa navegación lateral. El modo Televisión usa navegación superior. La interfaz admite ratón, teclado y mando, con foco visible al navegar por teclado o mando. Ambos modos presentan las mismas funciones y conservan el contexto de navegación al cambiar de presentación.

Los fondos generales de la interfaz serán sólidos y neutros, sin degradados decorativos genéricos ni halos sintéticos. Esta regla prevalece sobre los fondos de los PNG. Se conserva el cristal translúcido aprobado para paneles y controles superpuestos, incluidos los controles del reproductor sobre el video; es un tratamiento localizado y no un fondo ambiental. Las imágenes del contenido se usan en sus áreas correspondientes. Cuando haya texto o controles sobre una imagen o un fotograma, se puede poner un velo local de color y opacidad uniformes para darles contraste. El desenfoque local detrás de paneles translúcidos queda pendiente de verificación en GPUI; si no es viable, afecta al rendimiento o no da contraste suficiente, se eleva la opacidad o se usa una superficie sólida.

**Consecuencias.** El tratamiento visual se mantiene en `ui-gpui`. Los servicios de datos, reproducción y persistencia se consumen mediante los puertos y casos de uso de `application`. Los mockups orientan el diseño de las vistas. Los datos de muestra, las políticas de cambio automático de modo y los controles que requieren capacidades nuevas deberán concretarse en sus historias. La [evaluación técnica](viabilidad.md) identifica las capacidades disponibles y las pruebas pendientes.

**Estado** Activa.

## AD-39: Conciliación de los mockups con los requisitos vigentes

**Fecha** 2026-12-20

**Contexto.** En la revisión de los [requisitos de la interfaz adaptativa](requisitos.md#contradicciones-y-huecos) se identificaron seis diferencias entre las referencias visuales y el comportamiento requerido o pendiente de definir. Se consultaron al usuario el 2026-12-20. Ese día aprobó mostrar la sinopsis al enfocar o pasar el ratón (C-1) y el crédito discreto a TMDB en Inicio (C-2).

| Referencia | Diferencia | Resolución | Estado |
| --- | --- | --- | --- |
| C-1 | RF-02 y CA-01.2 requieren póster, nombre y sinopsis por título. Las tarjetas de Inicio y Catálogo de los mockups 01 y 07 no muestran la sinopsis. | Mantener el póster y el nombre en la tarjeta y mostrar la sinopsis del título al enfocarlo con teclado o mando, o al pasar el ratón. | Aprobada. |
| C-2 | Las referencias omiten la atribución que piden RF-10 y CA-01.4. AD-19 la sitúa en el pie de la interfaz principal. | Mostrar el crédito de TMDB de forma discreta y legible en el pie de Inicio. Repetirlo en Configuración → Acerca de sigue como propuesta. | Crédito en Inicio aprobado. |
| C-3 | Las referencias no ubican el control de torrents de RF-11 ni la marca de las fuentes que lo requieren (HU-07 y HU-08). | Ubicar el encendido y apagado en Configuración → Privacidad y marcar qué fuentes necesitan el motor. Mantener el motor apagado al iniciar y pedir consentimiento explícito antes de encenderlo desde Configuración o desde una fuente. | Propuesta. |
| C-4 | La barra superior del modo Televisión carece de un acceso a Configuración. | Abrir Configuración desde el menú del avatar, accesible con ratón, teclado y mando. | Propuesta. |
| C-5 | La ficha del mockup 02 muestra 4K y HDR como atributos del título. Esos datos corresponden a una fuente concreta. | Mostrar 4K y HDR en la fila de la fuente únicamente cuando el addon o el stream los declaren para esa fuente. | Propuesta. |
| C-6 | El mockup 11 presenta el cambio automático de modo activado y RF-23 deja pendiente la regla de detección. | Ofrecer la elección manual de Escritorio o Televisión. Dejar el cambio automático para cuando se apruebe un criterio de detección. | Propuesta. |

**Estado** C-1 y el crédito en Inicio de C-2 aprobados. Las demás medidas siguen pendientes de respuesta del usuario.
