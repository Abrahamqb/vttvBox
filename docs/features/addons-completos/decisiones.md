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

## AD-74: OpenSubtitles v3 como servicio de subtítulos de respaldo

**Fecha** 2026-12-21

**Contexto.** El usuario pidió "OpenSubtitles pro o el V3 por defecto" para cuando un addon o proveedor no traiga subtítulos. Contradice lo registrado: `AGENTS.md` §6 dice que la aplicación se distribuye sin ningún addon preinstalado, y RNF-02 exige 0 direcciones de addons preconfiguradas en el código. Por la regla de la casa del 2026-12-20 se acepta la solicitud, se pregunta y se registra aquí.

**Opciones.**
- A) Servicio interno de respaldo con OpenSubtitles v3, detrás de un puerto propio (`SubtitleFinder`). No es un addon instalado: no aparece en Configuración, no se consulta para streams y solo entrega texto de subtítulos.
- B) Preinstalar el addon v3 en la lista de addons. Contradice de lleno §6, y además la aplicación no pide subtítulos a los addons (HU-36, sin aprobar).
- C) La versión Pro. Necesita una configuración propia de cada usuario, así que no puede venir por defecto.

**Decisión.** A (pedido del usuario; la forma la propuso el asistente).
- Solo se consulta si el stream no trae subtítulos y el medio, ya cargado, no tiene pistas de subtítulos.
- Se ofrecen hasta 3 en español (`spa`) y 3 en inglés (`eng`). El servicio puede devolver más de 200 y se descargan al ofrecerlos. En los cinco títulos consultados el 2026-12-21 no apareció un código propio para español latino.
- Van primero los de nombre de archivo más parecido al texto de la fuente elegida, y al final los de copias grabadas en cine, cuyos tiempos no suelen servir. Es una aproximación: no garantiza la sincronía.
- En el selector se ven solo como "OpenSubtitles (es)" u "OpenSubtitles (en)" (pedido del usuario, 2026-12-21). Los del mismo idioma se distinguen por su orden.
- Los fallos se registran sin avisar en pantalla.

**Consecuencias.** Excepción a RNF-02, limitada a esta dirección. Al usarse el respaldo, el servicio recibe el identificador de IMDb del título (con temporada y episodio) y la dirección IP del usuario; no hay ajuste para apagarlo. Es un servicio de terceros sin garantía de disponibilidad, y sus condiciones de uso no se han revisado: hay que hacerlo antes de distribuir la aplicación. HU-36 sigue como propuesta.

**Pregunta abierta.** Si `AGENTS.md` §6 y RNF-02 deben cambiar su texto para recoger esta excepción.

**Estado** Activa.
