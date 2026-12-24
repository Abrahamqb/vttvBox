> Estado: aprobado por el usuario el 2026-12-24, al pedir la feature completa
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: documentación del código

## HU-87: Entender el núcleo sin leerlo entero

Cubre: RNF-03.5.

**Historia.** Como integrante del equipo, quiero los tipos, casos de uso y puertos del núcleo documentados, para usarlos sin leer su implementación.

**Criterios de aceptación.**

1. CA-87.1: `missing_docs`, `missing_errors_doc` y `missing_panics_doc` son errores en `domain` y `application` y Clippy pasa.
2. CA-87.2: `cargo doc` termina sin avisos en esos crates.
3. CA-87.3: Una persona del equipo lee los comentarios y confirma que explican qué hace cada elemento, sin limitarse a repetir su nombre.
4. CA-87.4: El cambio no modifica el comportamiento: solo toca comentarios, atributos de lint y configuración.

**Estado.** implementada, sin verificar (2026-12-24): falta la lectura de una persona del equipo.

## HU-88: Entender los adaptadores

Cubre: RNF-03.5.

**Historia.** Como integrante del equipo, quiero los adaptadores documentados, para usarlos sin leer su implementación.

**Criterios de aceptación.**

1. CA-88.1: `missing_docs`, `missing_errors_doc` y `missing_panics_doc` son errores en los cinco crates `infra-*` y Clippy pasa.
2. CA-88.2: `cargo doc` termina sin avisos en esos crates.
3. CA-88.3: Una persona del equipo lee los comentarios y confirma que explican qué hace cada elemento, sin limitarse a repetir su nombre.
4. CA-88.4: El cambio no modifica el comportamiento: solo toca comentarios, atributos de lint y configuración.

**Estado.** implementada, sin verificar (2026-12-24): falta la lectura de una persona del equipo.

## HU-89: Entender la interfaz

Cubre: RNF-03.5.

**Historia.** Como integrante del equipo, quiero los componentes de la interfaz documentados, para usarlos sin leer su implementación.

**Criterios de aceptación.**

1. CA-89.1: `missing_docs`, `missing_errors_doc` y `missing_panics_doc` son errores en `ui-gpui` y Clippy pasa.
2. CA-89.2: `cargo doc` termina sin avisos en ese crate.
3. CA-89.3: Una persona del equipo lee los comentarios y confirma que explican qué hace cada elemento, sin limitarse a repetir su nombre.
4. CA-89.4: El cambio no modifica el comportamiento: solo toca comentarios, atributos de lint y configuración.

**Estado.** implementada, sin verificar (2026-12-24): falta la lectura de una persona del equipo.
