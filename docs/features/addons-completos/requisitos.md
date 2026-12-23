> Estado: borrador, propuestas pendientes de aprobación (ninguna se implementa todavía)
> Última actualización: 2026-12-21
> Modo: new-feature

# Requisitos: addons completos

Corte propuesto que cubre lo que la prueba con addons externos del usuario (2026-12-21, `docs/04-calidad.md`) mostró que la aplicación todavía no soporta. Cada entrada refina un requisito de `docs/02-requisitos.md` y no amplía su alcance. El usuario aprobó registrarlas como propuestas, igual que HU-29 a HU-34 de `interfaz-adaptativa`: no se planifican ni se implementan sin una aprobación posterior.

Todas las entradas son `propuesta`. Ningún texto de este corte nombra ni enlaza addons de terceros (AGENTS.md, sección 6, y RNF-02): los ejemplos usan tipos de addon, no nombres.

## Funcionales

### RF-24.1: Catálogos que declaran los addons instalados

Refines: RF-24
Estado: propuesta.
El sistema debe mostrar, además del catálogo de TMDB, los catálogos que declaran en su manifiesto los addons instalados, con el nombre y el tipo (película o serie) que declaran, y abrir los títulos de esos catálogos con la misma ficha que los de TMDB. Un catálogo de un addon quitado deja de mostrarse. [inferido: dónde se ubican en la interfaz no está decidido]
Fuente: hallazgo de la prueba con addons externos del 2026-12-21 (dos addons declaraban 12 y 70 catálogos y ninguno aparecía).

### RF-25.1: Subtítulos pedidos a los addons

Refines: RF-25, RF-07
Estado: propuesta.
El sistema debe pedir subtítulos a los addons que declaran el recurso de subtítulos para el título en reproducción y ofrecerlos en el selector de pistas, junto con los que traiga el stream. Un fallo de un addon de subtítulos no impide la reproducción. Posible revisión de AD-28 (hoy solo se usan los subtítulos de cada stream); se registra en `decisiones.md` y no se cambia aquí.
Fuente: RF-07 ya prevé subtítulos "que entreguen los addons"; hallazgo de la prueba del 2026-12-21 (un addon de subtítulos con 16 subtítulos en español para la película y ninguno visible).

### RF-25.2: Subtítulos de respaldo

Refines: RF-07
Estado: aprobado por el usuario (2026-12-21).
El sistema debe buscar subtítulos en un servicio público de respaldo (OpenSubtitles v3) cuando ni el addon ni el medio en reproducción traen ninguno, y ofrecerlos en el selector de pistas.
Fuente: declaración del usuario (2026-12-21): "Opensubtitles pro o el V3 por defecto en caso de que algún addon o proveedor no traiga".

### RF-26.1: Pedir a cada addon solo lo que declara

Refines: RF-26, RF-04
Estado: aprobado por el usuario (2026-12-21) para el recurso de streams; el resto de recursos sigue como propuesta.
El sistema debe pedir a cada addon únicamente los recursos (streams, subtítulos, catálogo, metadatos) y los tipos de contenido que declara su manifiesto, y no debe mostrar un error por un recurso que el addon nunca declaró.
Fuente: hallazgo de la prueba del 2026-12-21 (los addons de catálogo y de subtítulos dejaban un recuadro de error en todas las fichas).

### RF-27.1: Identificadores que no son de IMDb

Refines: RF-27, RF-04
Estado: propuesta.
El sistema debe usar, en metadatos y en la petición de streams, los prefijos de identificador que el addon declara en su manifiesto (por ejemplo los de addons de anime) además del identificador de IMDb, de modo que un título que un addon identifica de otra forma pueda obtener sus fuentes. Hoy las peticiones usan solo el identificador de IMDb (AD-32). [inferido: de dónde sale el identificador alterno no está decidido]
Fuente: hallazgo de la prueba del 2026-12-21 (no se pudo observar con el addon de anime, que no se instaló).

### RF-28.1: Avisar de los streams descartados

Refines: RF-28, RF-04
Estado: propuesta.
El sistema debe avisar al usuario, o como mínimo registrar con `tracing`, cuántos streams de un addon se descartaron por no traer una `url` http(s) ni un `infoHash`, en lugar de perderlos en silencio. El registro no incluye URLs con credenciales (AGENTS.md, sección 3).
Fuente: hallazgo de la prueba del 2026-12-21 (por petición directa, un addon devolvió 22 streams y solo 21 eran HTTP).

### RF-03.3: Exportar e importar la lista de addons

El sistema debe permitir guardar los addons instalados en un archivo JSON e instalar los de un archivo así, con el aviso de RF-12.
Fuente: petición del usuario del 2026-12-22 (HU-67).

## No funcionales

### RNF-13: Los descartes son observables

Característica ISO/IEC 25010: mantenibilidad (analizabilidad).

Estado: propuesta. Toda entrada que la aplicación descarta de la respuesta de un addon deja constancia verificable (aviso o registro), de modo que "no aparece" se pueda distinguir de "se descartó".
Fuente: RF-28.1.

### RNF-14: Sin peticiones a recursos no declarados

Característica ISO/IEC 25010: eficiencia de desempeño (utilización de recursos).

Estado: propuesta. La aplicación no envía a un addon peticiones de un recurso o tipo que su manifiesto no declara.
Fuente: RF-26.1.

## Sin requisito todavía

- Dónde se ven los catálogos de addons en la navegación, cómo se combinan con el catálogo de TMDB y si los filtros ("extra") del manifiesto se soportan: pregunta abierta.
- Qué identificador alterno se usa para un título de TMDB y de dónde sale (otro servicio de equivalencias o el propio addon): pregunta abierta, requiere decisión antes de implementar RF-27.1.
- Si el aviso de streams descartados es visible para el usuario o solo un registro: pregunta abierta; el mínimo es el registro.
