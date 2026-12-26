> Estado: aprobado (pedido por el usuario el 2026-12-24)
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: perfiles de la casa

## HU-104: Tener los perfiles justos

Cubre: RF-09.2 y RF-09.3.

**Historia.** Como persona que comparte el equipo, quiero un número razonable de perfiles y quitar los que sobran, para que la pantalla de entrada sea fácil de leer.

**Criterios de aceptación.**

1. CA-104.1: Con 10 perfiles no se ofrece «Agregar perfil». Al eliminar uno vuelve a ofrecerse.
2. CA-104.2: Crear un undécimo perfil se rechaza también fuera de la pantalla, sin guardar nada.
3. CA-104.3: Un dispositivo que ya tuviera más de 10 los conserva todos y puede usarlos, editarlos y eliminarlos.
4. CA-104.4: En «Administrar perfiles» (antes «Editar perfiles»), solo el perfil enfocado, o el que está bajo el puntero, muestra un icono para editar y otro para eliminar. El icono que se señala o se enfoca se ensancha con su texto, «Editar» o «Eliminar», y aparta al otro sin mover nada más. Un lector de pantalla oye además de quién son. «Eliminar» pregunta antes, con el foco en «Cancelar».
5. CA-104.5: Eliminar y editar se alcanzan con ratón, con teclado y con mando.
6. CA-104.6: Con 10 perfiles, la pantalla se ve entera o se desplaza sin cortar nada, en Escritorio y en Televisión.

**Estado.** implementada, sin verificar (2026-12-24): falta un mando. Decisión AD-147.

## HU-105: Un avatar con vida

Cubre: RF-09.4 y RNF-11.1.

**Historia.** Como persona que comparte el equipo, quiero que mi perfil tenga un personaje propio, para reconocerlo sin leer el nombre.

**Criterios de aceptación.**

1. CA-105.1: Cada perfil muestra un personaje de blobatar, el mismo en la pantalla de perfiles y en la barra, y sigue siendo el mismo al renombrarlo y al reabrir.
2. CA-105.2: Diez perfiles creados seguidos tienen personajes distintos.
3. CA-105.3: Al señalar o enfocar un perfil, su personaje respira, parpadea y mira alrededor. Los demás están quietos.
4. CA-105.4: Con las animaciones desactivadas en el sistema, ningún personaje se mueve y el enfocado se sigue distinguiendo por su anillo.
5. CA-105.5: Mostrar los avatares no hace ninguna petición de red.

**Estado.** implementada, sin verificar (2026-12-24): falta verla con las animaciones de Windows apagadas. Decisión AD-148.

## HU-107: Un avatar que mira alrededor

Cubre: RF-09.4 y RF-19.1. Petición del usuario del 2026-12-24.

**Historia.** Como persona que usa la aplicación, quiero que mi avatar de la barra esté siempre vivo, y poder apagarlo si prefiero que el equipo trabaje menos.

**Criterios de aceptación.**

1. CA-107.1: El avatar de la barra parpadea y mueve los ojos sin que nadie lo señale, y no cambia de sitio ni de tamaño.
2. CA-107.2: Configuración tiene una sección Rendimiento con un interruptor para esa animación, encendido por defecto.
3. CA-107.3: Al apagarlo, el avatar de la barra se queda quieto al instante, y la elección se conserva al reabrir. Los de la pantalla de perfiles siguen animándose al señalarlos.
4. CA-107.4: Con las animaciones desactivadas en el sistema no se mueve, aunque el interruptor esté encendido, y Rendimiento lo explica.
5. CA-107.5: Entre un movimiento y el siguiente no se dibuja nada, y con la ventana minimizada tampoco.
6. CA-107.6: La sección y el interruptor se alcanzan con ratón, con teclado y con mando.

**Estado.** implementada, sin verificar (2026-12-24): faltan un mando y las animaciones de Windows apagadas. Decisión AD-152.
