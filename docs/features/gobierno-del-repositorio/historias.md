> Estado: borrador, pendiente de que el usuario revise el texto (el contenido lo aceptó el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: gobierno del repositorio

## HU-82: Trabajar con reglas y estándares que dicen la verdad

Cubre: RNF-03.1.

**Historia.** Como integrante del equipo, quiero reglas y estándares concretos que coincidan con el repositorio, para saber qué se espera de cada cambio.

**Criterios de aceptación.**

1. CA-82.1: `AGENTS.md` no afirma que el repositorio sea privado ni que falten protecciones, y enlaza los estándares de `docs/00-contexto.md`.
2. CA-82.2: Cada fila de la tabla de estándares indica una referencia y su uso en vttvBox.
3. CA-82.3: `docs/00-contexto.md` describe los estados de una historia y no fija un límite de historias en curso.
4. CA-82.4: Los enlaces relativos de los documentos `.md` propios apuntan a archivos que existen.
5. CA-82.5: En `ui-gpui`, solo la raíz de composición (`compose.rs` y `main.rs`) y las pruebas usan crates `infra-*`.

**Estado.** por verificar (2026-12-24). Decisiones AD-133, AD-134 y AD-137.

## HU-83: Enterarse de un error al integrarlo

Cubre: RNF-03.2.

**Historia.** Como integrante del equipo, quiero que la CI compruebe cada push a `develop`, para no descubrir los errores en el pull request a `main`.

**Criterios de aceptación.**

1. CA-83.1: Un push a `develop` ejecuta la CI y `CI gate` termina en verde.
2. CA-83.2: Un pull request titulado `feat: Develop` falla en el control de título, y uno titulado `Añade el salto al siguiente episodio` lo pasa.
3. CA-83.3: Un commit con un coautor de IA hace fallar el control de autoría.
4. CA-83.4: Todas las acciones del workflow están fijadas por SHA completo, y Rust, Gitleaks y las herramientas de Cargo por versión.
5. CA-83.5: Las pruebas de `domain` y `application` pasan en Linux.
6. CA-83.6: Un push a `develop` prueba el núcleo en macOS, y `CI gate` termina sin esperar ese resultado.

**Estado.** por verificar (2026-12-24). Decisiones AD-135 y AD-136.

## HU-84: Proteger el repositorio público

Cubre: RNF-03.3.

**Historia.** Como integrante del equipo, quiero que GitHub impida los errores peligrosos, para no depender solo de la disciplina.

**Criterios de aceptación.**

1. CA-84.1: Están activos el escaneo de secretos, el bloqueo de secretos al subir, las alertas de Dependabot y el reporte privado de vulnerabilidades.
2. CA-84.2: Los workflows de pull requests de colaboradores externos necesitan aprobación.
3. CA-84.3: Solo los propietarios de la organización pueden cambiar la visibilidad de un repositorio, borrarlo o transferirlo.
4. CA-84.4: La organización exige verificación en dos pasos.
5. CA-84.5: GitHub rechaza la creación de ramas distintas de `develop` y `main`.
6. CA-84.6: CodeQL termina un análisis del repositorio.
7. CA-84.7: Ninguna captura de `docs/` ni `experiments/` muestra títulos o pósteres comerciales.

**Estado.** por verificar (2026-12-24). Falta CA-84.5. Decisiones AD-132 y AD-138.
