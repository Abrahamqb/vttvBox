## Qué cambia

<!-- Resumen breve y el porqué. -->

## Tipo

- [ ] feat
- [ ] fix
- [ ] refactor / chore / docs / test

## Lista de verificación (AGENTS.md)

- [ ] El título es una frase corta en imperativo, sin prefijo, y los commits siguen Conventional Commits.
- [ ] Respeta la dirección de capas (`domain` ← `application` ← `infra-*` ← `ui-gpui`).
- [ ] Sin `unwrap()` / `expect()` fuera de pruebas; todo `unsafe` lleva `// SAFETY:`.
- [ ] Cada cambio de código tiene su historia, y sus criterios están al día en `docs/04-calidad.md`.
- [ ] Pruebas nuevas o actualizadas (regresión si es un fix).
- [ ] Sin secretos, tokens ni datos personales en el diff.
- [ ] Los commits y este PR tienen una persona responsable y no incluyen coautores ni atribuciones de IA.
- [ ] Dependencia nueva: justificada y con mantenimiento activo.
- [ ] Cambio de arquitectura: incluye la decisión en `docs/features/<slug>/decisiones.md`.
- [ ] No añade addons preinstalados ni referencias a contenido sin licencia.
