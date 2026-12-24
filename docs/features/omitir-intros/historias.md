> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: omitir intros

## HU-101: Omitir la intro

Cubre: RF-32.1 y RNF-18.1.

**Historia.** Como espectador, quiero saltar la intro de una película o de un episodio con un botón, para no buscar su final a mano.

**Criterios de aceptación.**

1. CA-101.1: En un episodio con intro conocida, el botón «Omitir intro» sale abajo a la derecha al empezar la intro y se va al terminar. Tiene el diseño de la píldora «Siguiente episodio» y se llena según pasa la intro. Sin controles está en la esquina, a 24 px de los bordes; con ellos sube a 24 px por encima de la banda y pasa a marfil. Al pulsarlo, el vídeo salta al final de la intro. Durante los primeros 500 ms tras salir los controles, un clic donde estaba también cuenta.
2. CA-101.2: En una película con intro conocida ocurre lo mismo.
3. CA-101.3: Enter y el botón principal del mando también la omiten. Espacio sigue pausando. Esc o «Atrás» quitan el botón sin salir del reproductor. Con el panel de pistas abierto no hay botón y las teclas son del panel.
4. CA-101.4: Si no hay intro conocida, no sale nada y el vídeo se ve como siempre.
5. CA-101.5: Si la API falla, tarda o no hay conexión con ella, el vídeo sigue sin pausas ni avisos en pantalla. El terminal muestra una nota corta, sin el título ni la dirección consultada.
6. CA-101.6: Al cambiar de episodio o de fuente no queda el botón del vídeo anterior.

**Estado.** por verificar (2026-12-24): faltan los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-145](decisiones.md#ad-145-theintrodb-da-los-tiempos-de-las-intros).

## HU-102: Apagar el botón de omitir intros

Cubre: RF-32.2.

**Historia.** Como espectador, quiero apagar esta función, para que no se consulte otro servicio con lo que veo.

**Criterios de aceptación.**

1. CA-102.1: En Configuración → General hay un interruptor «Omitir intros», encendido por defecto. Debajo dice que los tiempos son de TheIntroDB, que recibe qué título se ve.
2. CA-102.2: Apagado, no se consulta TheIntroDB ni sale el botón. La elección se recuerda al volver a abrir.

**Estado.** por verificar (2026-12-24): faltan los criterios `blocked` de `docs/04-calidad.md`. Decisión [AD-145](decisiones.md#ad-145-theintrodb-da-los-tiempos-de-las-intros).
