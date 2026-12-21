> Estado: borrador
> Última actualización: 2026-12-21
> Modo: new-feature

# Decisiones: addons completos

## AD-45: Las capacidades que faltan de los addons van en una feature nueva, como propuestas

**Fecha** 2026-12-21

**Contexto.** La prueba con addons externos (`docs/04-calidad.md`) mostró cinco capacidades que faltan: catálogos de addons, subtítulos de addons, pedir solo lo declarado, identificadores que no son de IMDb y aviso de streams descartados. El usuario aprobó registrarlas como propuestas, sin implementarlas todavía.

**Opciones.**
- A) Añadirlas a `primera-prueba-de-reproduccion` (donde viven HU-02, HU-03 y HU-05). Esa feature es la primera prueba, ya tiene criterios en `blocked` y reabrirla mezclaría un corte cerrado con trabajo nuevo.
- B) Añadirlas a `interfaz-adaptativa`. Esa feature es de interfaz; estas capacidades son de protocolo de addons y su ciclo de aprobación es distinto.
- C) Feature nueva `addons-completos`, con `requisitos.md`, `historias.md` y `decisiones.md`, numerando HU-35 a HU-39 a continuación de HU-34.

**Decisión.** C. Cada corte del repositorio es una feature con su propio ciclo de aprobación (`series-por-episodios`, `streams-por-torrent`), las cinco capacidades comparten origen y tocan la misma frontera (`infra-addons` y `application`), y las propuestas quedan aisladas hasta que el usuario las apruebe. Las historias refinan HU-02, HU-03 y HU-05 sin editarlas.

**Consecuencias.** Hay una carpeta más que mantener. Si el usuario aprueba una historia, se añade un plan y la decisión técnica correspondiente (por ejemplo, de dónde sale el identificador alterno de HU-38) antes de escribir código.

**Estado** Propuesta.

## AD-46: Posible revisión de AD-28 por HU-36

**Fecha** 2026-12-21

**Contexto.** El código cita AD-28 (subtítulos que ofrece cada stream, con un tope por stream), y `docs/04-calidad.md` lo resume como "solo se usan los subtítulos que trae cada stream". El texto de AD-28 no está en ningún `decisiones.md` del repositorio ni en el índice de `docs/03-arquitectura.md` (salta de AD-26 a AD-30). HU-36 pediría subtítulos al recurso `subtitles` de los addons, lo que cambiaría ese comportamiento.

**Decisión.** No se cambia AD-28. Se anota HU-36 como posible revisión y, cuando el usuario la apruebe, se registrará una decisión nueva que reemplace o complemente AD-28. Contradicción preguntada al usuario (AGENTS.md, regla de la casa): se sigue sin esperar la respuesta.

**Pregunta abierta.** Recuperar o reconstruir el texto de AD-28 en `decisiones.md` para que el índice no tenga el hueco AD-27 a AD-29.

**Consecuencias.** Mientras tanto, HU-36 es solo una propuesta y el código sigue como está.

**Estado** Propuesta.
