> Estado: aprobado (pedido por el usuario el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: perfiles de la casa

## AD-147: Diez perfiles como máximo, comprobados al crear
Date: 2026-12-24
Context: no había límite. El usuario pidió 10.
Decision: `ManageProfiles::create` rechaza el undécimo. No es una restricción de la base de datos, para que quien ya tenga más no pierda ninguno. La pantalla deja de ofrecer «Agregar perfil» al llegar al límite.
Consequences: «Editar perfiles» pasa a llamarse «Administrar perfiles», porque el nombre anterior no decía que ahí se eliminan. «Eliminar» sale del formulario y queda bajo cada perfil al editar. «Editar» y «Eliminar» son iconos, y solo los enseña el perfil enfocado o señalado (pedido por el usuario el 2026-12-24). El icono que se señala o se enfoca se ensancha con su texto y aparta al otro, en 150 ms o de una vez con las animaciones desactivadas (pedido por el usuario el 2026-12-24, en lugar de una etiqueta flotante, que tapaba «Listo»). «Eliminar» se pone rojo al ensancharse, como en su confirmación (AD-150). Es una excepción pedida a CA-77.3: el otro icono sí cambia de sitio. Amplía CA-23.4. Con más de cuatro fichas el avatar baja de 144 a 112 píxeles, para que diez quepan de una vez en la ventana más pequeña. El panel de los formularios pasa a ser opaco: el cristal de AD-38 dejaba leer el texto de detrás.
Status: active

## AD-148: Avatares de blobatar dibujados por la aplicación
Date: 2026-12-24
Context: el usuario pidió usar blobatar (https://blobatar.dev, MIT) con sus animaciones. Es una biblioteca de JavaScript y CSS, y la aplicación no lleva navegador.
Options:
- A) Generar una vez 24 personajes con la biblioteca, guardar sus formas en el código y reproducir en GPUI su animación de reposo.
- B) Llevar a Rust el generador completo. Son varios cientos de líneas para dibujar personajes que nadie distingue de los de A.
- C) Pedirlos a su servidor. Enviaría un dato de cada perfil por la red, contra RNF-11.
Decision: A (elegida por el asistente).
Consequences: sustituye los avatares de AD-114. El personaje depende del número interno del perfil y no de su nombre: renombrarlo no lo cambia. Con 24, dos perfiles pueden coincidir solo si se crearon y eliminaron muchos entre medias. Las expresiones de la biblioteca (enfado, sorpresa y otras) no se incluyen. La licencia está en `crates/ui-gpui/assets/blobatar/` y «Acerca de» la menciona, igual que la tipografía y los iconos.
Status: active

## AD-152: El avatar de la barra solo mueve los ojos, y se apaga en Rendimiento
Date: 2026-12-24
Context: el usuario pidió que el avatar de la barra esté siempre animado, moviendo los ojos, y poder apagarlo en una sección nueva, Rendimiento, pensada para ajustes parecidos. En GPUI, cada fotograma de la barra vuelve a dibujar la pantalla entera: con la animación completa, Inicio gastaba sin parar el 49 % de un núcleo.
Options:
- A) Mover solo los ojos y pedir fotogramas únicamente mientras se mueven, con un temporizador hasta el siguiente gesto.
- B) La animación completa, con respiración. Nunca para, así que dibuja siempre.
- C) La animación completa a menos fotogramas por segundo. Gasta menos que B, pero se ve a saltos.
Decision: A (elegida por el asistente dentro de lo pedido).
Consequences: gasta entre el 4 y el 8 % de un núcleo. La mirada llega cuatro veces más lejos que en blobatar, porque a 40 px la original no se movía ni un píxel. Es la única animación continua de la interfaz y una excepción a «Movimiento» en `docs/features/interfaz-adaptativa/diseno.md`. El interruptor solo afecta a la barra: los perfiles siguen animándose al señalarlos. No sustituye a «Reducir movimiento» (HU-34), que sigue sin hacer y podrá vivir en la misma sección. Si el sistema pide menos movimiento, manda el sistema.
Status: active
