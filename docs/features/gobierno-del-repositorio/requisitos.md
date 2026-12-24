> Estado: borrador, pendiente de que el usuario revise el texto (el contenido lo aceptó el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: gobierno del repositorio

El usuario pidió el 2026-12-24 auditar y configurar las reglas, la CI y la organización, con `kairo` y `flagscope` como ejemplo. No cambia el alcance del producto.

## No funcionales

### RNF-03.1: Reglas y estándares coherentes con el repositorio

Refines: RNF-03
Característica ISO/IEC 25010: mantenibilidad (analizabilidad).
Las reglas deben describir el estado real del repositorio, y cada estándar declarado debe decir en qué se aplica.
Fuente: declaración del usuario (2026-12-24).

### RNF-03.2: Comprobaciones reproducibles en cada integración

Refines: RNF-03
Característica ISO/IEC 25010: mantenibilidad (capacidad de prueba).
La CI debe ejecutarse en cada push a `develop` y en cada pull request a `main`, con la versión de Rust, las acciones y las herramientas fijadas.
Fuente: propuesta del asistente aceptada por el usuario (2026-12-24).

### RNF-03.3: Protección del repositorio y de la organización

Refines: RNF-03
Característica ISO/IEC 25010: seguridad (integridad).
GitHub debe tener activas las protecciones gratuitas que decide AD-132.
Fuente: declaración del usuario (2026-12-24): configurarlo desde el navegador y usar solo lo gratuito.
