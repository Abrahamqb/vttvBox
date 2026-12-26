> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: gobierno del repositorio

## AD-132: Protecciones de GitHub activas con el repositorio público

Date: 2026-12-24
Context: AD-14 retiró los rulesets mientras el repositorio fuera privado. Ya es público, `protect-main` y `protect-develop` están activos y `AGENTS.md` seguía diciendo lo contrario.
Alternatives considered:
- A) Usar las protecciones gratuitas de GitHub, con los ajustes hechos por una persona propietaria desde el navegador.
- B) Seguir solo con disciplina. Deja sin usar controles que ya no cuestan nada.
- C) Activar también las actualizaciones automáticas de Dependabot. Crean ramas propias y chocan con AD-13.
Decision: A (aceptada por el usuario).
Consequences:
- `main` exige pull request y `CI gate` en verde. `main` y `develop` no admiten borrado ni force push. No se crean otras ramas.
- Repositorio: escaneo y bloqueo de secretos, alertas de Dependabot, reporte privado de vulnerabilidades, CodeQL y aprobación de workflows de colaboradores externos.
- Organización: verificación en dos pasos obligatoria, y solo los propietarios cambian la visibilidad, borran o transfieren repositorios.
- No se limita qué métodos de dos pasos se admiten: alguien del equipo podría quedarse sin acceso.
- Si el repositorio vuelve a ser privado en el plan gratuito, parte de estas protecciones deja de aplicarse y esta decisión se reabre.
Status: active

## AD-133: Flujo continuo basado en Kanban, sin límite de historias en curso

Date: 2026-12-24
Context: `00-contexto.md` declaraba un límite de dos historias en curso que el equipo no usa: los commits del 2026-12-21 citan 30 historias distintas. El 2026-12-24 había 321 criterios en `blocked` y 149 en `pass`.
Alternatives considered:
- A) Flujo continuo con estados explícitos, sin límite numérico, y verificación obligatoria antes de publicar.
- B) Kanban con límite. El usuario lo rechazó porque no trabajan con un límite.
- C) Scrum. No hay fechas, sprints ni product owner.
Decision: A (aceptada por el usuario).
Consequences: una historia implementada no está terminada hasta que todos sus criterios están en `pass`. Sin límite, lo pendiente de verificar puede acumularse: la barrera es no publicar una versión con historias sin verificar.
Status: active

## AD-134: Estándares de ingeniería en una tabla con uso concreto

Date: 2026-12-24
Context: `AGENTS.md` citaba cuatro normas ISO y repartía las reglas prácticas entre varias secciones. ISO/IEC 25010 clasifica los requisitos no funcionales e ISO/IEC/IEEE 42010 ordena la arquitectura. ISO/IEC 5055 e ISO/IEC/IEEE 29119 solo se nombraban allí.
Alternatives considered:
- A) Una tabla en `00-contexto.md` con área, referencia y uso, enlazada desde `AGENTS.md`, sin 5055 ni 29119.
- B) Conservar las cuatro normas. Dos no gobiernan ningún artefacto.
Decision: A (el usuario siguió la recomendación del asistente).
Consequences: Clippy, `cargo deny`, `cargo audit` y el registro de criterios siguen igual. La documentación obligatoria del código, en español, se activa por crates en una feature propia.
Status: active

## AD-135: Títulos de pull request como frase, sin prefijo

Date: 2026-12-24
Context: la CI exigía Conventional Commits en el título y aparecían títulos como `feat: Develop`, que no dicen qué cambia.
Alternatives considered:
- A) Frase corta con mayúscula inicial y verbo en imperativo, como en `kairo`. Los commits conservan Conventional Commits.
- B) Mantener el prefijo.
Decision: A (decisión del usuario).
Consequences: `.github/scripts/check-pr-title.sh` comprueba mayúscula, longitud, punto final y prefijo. El verbo en imperativo lo revisa una persona. Una versión se titula `Publica la versión <versión>`.
Status: active

## AD-136: CI en cada push a develop y herramientas fijadas

Date: 2026-12-24
Context: AD-13 dejó la CI solo en el pull request a `main`. Las acciones usaban etiquetas móviles, Rust era `stable` y `rustsec/audit-check` no podía publicar su informe.
Alternatives considered:
- A) CI en push a `develop` y en pull request, acciones por SHA, `rust-toolchain.toml`, `--locked` y herramientas por versión.
- B) Mantener versiones móviles. La CI puede cambiar de resultado sin que cambie el código.
Decision: A (aceptada por el usuario).
Consequences:
- Subir de versión de Rust o de una herramienta es un cambio explícito. `rust-toolchain.toml` también fija la versión local.
- `cargo audit` y `cargo deny` se ejecutan directamente.
- `domain` y `application` se prueban además en Linux. macOS se prueba en `macos.yml`, un workflow aparte e informativo que no afecta a `CI gate` (decisión del usuario, 2026-12-24): su trabajo pasó más de 11 minutos en cola y retenía la CI. Un fallo en macOS no impide fusionar, así que hay que mirarlo a mano. RNF-01 sigue sin cubrirse en móvil, y la aplicación completa solo se ha comprobado en Windows.
- La cobertura se mide en el trabajo de Linux, que ya ejecuta las pruebas del núcleo, y no en el de Windows. Los dos son obligatorios.
- `clippy::undocumented_unsafe_blocks` pasa a ser un error.
Status: active

## AD-137: Skill groundwork obligatoria y repositorio al día antes de trabajar

Date: 2026-12-24
Context: `docs/` ya sigue el formato de `jess-devs/groundwork`, y dos personas trabajan sobre la misma rama.
Alternatives considered:
- A) Exigir la skill y comprobar el remoto antes de leer o cambiar código y antes de cada push.
- B) Dejarlo a criterio de cada sesión.
Decision: A (decisión del usuario).
Consequences: quien use un asistente necesita la skill instalada (`npx skills add jess-devs/groundwork -g`), y la IA la carga y la sigue en cada sesión, no solo al crear features (precisado por el usuario el 2026-12-24). Ante cambios locales o ramas divergentes, la IA se detiene y pregunta.
Status: active

## AD-138: Retirar las capturas con títulos comerciales

Date: 2026-12-24
Context: AD-26 versionó las capturas sin recortar mientras el repositorio fuera privado y pidió revisarlas antes de hacerlo público. Ya es público. Se revisaron las 155 imágenes de `docs/` y `experiments/`, y 78 mostraban títulos o pósteres comerciales, algunas junto a "Reproducir". Eran datos de ejemplo de TMDB con vídeos de prueba propios.
Alternatives considered:
- A) Quitar esas 78 capturas y conservar el texto de cada observación.
- B) Pixelarlas. El título seguiría visible en el texto de la interfaz.
- C) Reescribir también el historial. Exige un force push, que los rulesets bloquean, y rompe las copias del equipo.
Decision: A (el usuario pidió quitarlas).
Consequences: los resultados del registro siguen valiendo por lo que describen, sin la imagen. Las capturas siguen en el historial de Git. Las nuevas se guardan en `evidencia/`, que `.gitignore` excluye, y no se suben (decisión del usuario, 2026-12-24); las que ya estaban versionadas y no muestran títulos comerciales se conservan. Las imágenes que sí se publican usan títulos inventados o películas de licencia libre, como las del README.
Status: active

## AD-151: Licencia PolyForm Noncommercial 1.0.0

Date: 2026-12-24
Context: el repositorio es público y no tenía licencia. El usuario y Abrahamqb quieren que cualquiera pueda modificar el código y hacer forks, y que nadie lo use para comerciar ni lo cierre.
Alternatives considered:
- A) PolyForm Noncommercial 1.0.0. Prohíbe el uso comercial y permite modificar y compartir. No obliga a publicar el código de un fork no comercial.
- B) AGPL-3.0. Obliga a publicar el código, pero permite comerciar.
- C) AGPL-3.0 con Commons Clause. Busca las dos cosas, pero la combinación es discutible legalmente.
Decision: A (acordada por el usuario y Abrahamqb, comunicada por el usuario el 2026-12-24).
Consequences: `LICENSE.md` es el texto oficial de la versión 1.0.0, sin cambios. El aviso de copyright está en el README a nombre de `vttvteam`, elegido por el usuario el 2026-12-24; la licencia obliga a conservarlo al compartir el código. El proyecto es de código disponible y no se presenta como open source. Un fork cerrado y no comercial está permitido. Lo de terceros conserva su licencia. No sustituye la consulta legal pendiente de `AGENTS.md`, sección 6.
Status: active

## AD-156: Las maquetas no se suben al repositorio
Date: 2026-12-24
Context: el repositorio tenía 25 archivos de maquetas de dos features. El usuario no quiere ninguna.
Options:
- A) Quitarlas de la versión actual y que Git ignore sus carpetas.
- B) Reescribir también el historial. Exige un force push, que los rulesets bloquean, y rompe las copias del equipo.
Decision: A (que no haya maquetas lo decidió el usuario; no tocar el historial es propuesta del asistente, como en AD-138).
Consequences: siguen en el historial de Git y en el equipo que las tenía. Los números 01 a 13 que citan los documentos ya no enlazan nada. Lo aprobado en una maqueta se describe con texto en su historia o en el diseño de la feature.
Status: active

## AD-169: La clave de TMDB se guarda como secreto de GitHub Actions

Date: 2026-12-26
Context: AD-168 integra la clave al compilar con `--release`. Una compilación en GitHub no tiene el `.env` local, así que saldría sin clave. AD-132 pide que los ajustes de GitHub se hagan desde el navegador, y el usuario pidió al asistente que lo hiciera.
Alternatives considered:
- A) Crear el secreto de repositorio `TMDB_API_KEY` con `gh`, desde la sesión de una cuenta con permiso de administración.
- B) Crearlo a mano desde el navegador.
Decision: A (el usuario pidió configurarlo; usar `gh` es elección del asistente). Es una excepción a AD-132 solo para este secreto.
Consequences:
- El secreto existe desde el 2026-12-26. Ningún workflow lo usa todavía, porque no hay uno que compile versiones publicables. El que se cree debe pasarlo como variable de entorno `TMDB_API_KEY` solo al paso de compilación.
- GitHub no entrega los secretos a los pull requests de forks. Esas compilaciones salen sin clave.
- Si cambia la clave, se actualizan el secreto y el `.env` local.
Status: active
