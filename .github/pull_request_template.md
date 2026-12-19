## Qué cambia

<!-- Resumen breve y el porqué. -->

## Tipo

- [ ] feat
- [ ] fix
- [ ] refactor / chore / docs / test

## Lista de verificación (CLAUDE.md)

- [ ] El título del PR sigue Conventional Commits.
- [ ] Respeta la dirección de capas (`domain` ← `application` ← `infra-*` ← `ui-gpui`).
- [ ] Sin `unwrap()` / `expect()` fuera de pruebas; todo `unsafe` lleva `// SAFETY:`.
- [ ] Pruebas nuevas o actualizadas (regresión si es un fix).
- [ ] Sin secretos, tokens ni datos personales en el diff.
- [ ] Los commits y este PR tienen una persona responsable y no incluyen coautores ni atribuciones de IA.
- [ ] Dependencia nueva: justificada y con licencia compatible.
- [ ] Cambio de arquitectura: incluye la decisión en `docs/features/<slug>/decisiones.md`.
- [ ] No añade addons preinstalados ni referencias a contenido sin licencia.
