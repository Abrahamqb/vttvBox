> Estado: aprobado
> Última actualización: 2026-12-18
> Modo: new-project

# Contexto

## Problema

Quien quiere ver películas y series de distintas fuentes tiene que usar varias aplicaciones o sitios. Cada uno trae su propio catálogo, su propia forma de mostrar metadatos, su propio reproductor y su propio manejo de formatos de video y subtítulos. No hay un lugar neutral en el escritorio que reúna todo eso y que no dependa de una sola fuente de contenido. [inferido]

## Usuarios

- **Espectador (escritorio):** explora un catálogo de películas y series con sus metadatos, elige un título y lo reproduce eligiendo pista de audio y subtítulos. Usa perfiles locales, sin inicio de sesión. [inferido: el usuario describió la primera prueba desde este rol]

No se identificó otro tipo de usuario. Quienes escriben addons son terceros externos al proyecto y no son usuarios del producto.

## Restricciones

Solo las que declaró el usuario:

- El lenguaje principal es Rust.
- La interfaz usa GPUI, de forma nativa y como interfaz principal (decisión del usuario del 2026-12-18, que reemplaza a WinUI).
- Los addons y subtítulos se cargan con el motor de Stremio escrito en Rust, para tener toda la compatibilidad. `stremio-core` va embebido. Todo corre en el mismo proceso, sin puertos en uso, para poder compilar también para móviles: el motor de torrents viene integrado y apagado por defecto, y se activa solo con el consentimiento del usuario (declaración del usuario, 2026-12-20, AD-34).
- La reproducción debe ser flexible y cubrir la mayoría de los formatos de video. HLS, MKV y MP4 son ejemplos y no una lista cerrada.
- Los metadatos de películas y series salen de Cinemeta por defecto o TMDB con clave propia (AD-81).
- El contenido llega solo mediante extensiones (addons) externas, que no vienen incluidas. Los proveedores de contenido adicionales se agregarán más adelante. La aplicación avisa al usuario de que los addons externos no están asociados al proyecto, pueden ser peligrosos y se usan bajo su propia responsabilidad. El proyecto se concibe como agregador neutral e intermediario tecnológico pasivo, amparado en el uso sustancial no infractor.
- La licencia de las dependencias no limita la elección (declaración del usuario, 2026-12-20, AD-35).
- No hay cuentas de usuario. Solo existen perfiles locales, sin inicio de sesión.
- El objetivo a largo plazo es que funcione en cualquier sistema operativo, incluidos los dispositivos móviles. El primer objetivo funcional es Windows.
- No hay fecha límite.
- El repositorio será público en algún momento.
- Flujo de trabajo del repositorio: solo existen `develop` y `main`. Todo el trabajo va directo a `develop` y pasa a `main` por pull request (confirmado por el usuario el 2026-12-18, AD-13).

El usuario no decidió el reproductor ni la estructura de capas. Las capas hexagonales de `AGENTS.md` las propuso el asistente y el usuario no las rechazó. Se registran como decisiones en `docs/03-arquitectura.md`.

## Equipo

Grupo de dos personas. Los roles de cada una no están registrados. Como el repositorio será público, los documentos usan roles y no nombres.

## Metodología

Elegida: Kanban con límite de trabajo en curso de dos historias, apoyado en prácticas XP (integración continua y revisión en el pull request de `develop` a `main`).
Razón: son dos personas sin fecha de entrega, y el alcance se irá descubriendo a medida que se pruebe la reproducción y los addons, por lo que los requisitos pueden cambiar. Nadie ocupa el rol de product owner, así que las ceremonias de Scrum no tendrían contraparte. La integración continua ya existe en el repositorio y las historias llevan criterios verificables, lo que favorece trabajar con pruebas.
Consecuencias: no hay compromiso por iteración. El avance se mide por tiempo de ciclo por historia, no por velocidad. Las historias deben poder terminarse en pocos días. Con límite de dos en curso, cada persona lleva una historia a la vez. Los cambios llegan directo a `develop` y pasan a `main` por pull request con el CI en verde; esa es la única revisión (reabierta y decidida en AD-13, 2026-12-18). Si en la práctica se salta el límite o la revisión del pull request a `main`, la elección se reabre como decisión.

## Glosario

- **Título:** película o serie del catálogo.
- **Catálogo:** lista de títulos que el usuario explora en la interfaz.
- **Metadatos:** datos descriptivos de un título (nombre, año, sinopsis, póster) obtenidos del proveedor elegido.
- **Addon:** extensión externa que expone catálogos, streams o subtítulos mediante el protocolo de Stremio. No forma parte del proyecto.
- **Stream:** fuente reproducible de un título, entregada por un addon.
- **Pista de audio:** una de las pistas de sonido de un stream (idioma o mezcla). [inferido: se interpretó "pista" como pista de audio]
- **Subtítulo:** texto sincronizado entregado por un addon o embebido en el stream.
- **Perfil:** conjunto local de preferencias y datos de un espectador, sin credenciales ni inicio de sesión.
- **Motor de torrents:** componente integrado en la aplicación que descarga por BitTorrent, en el dispositivo del usuario, los streams que lo requieren y se los entrega al reproductor dentro del mismo proceso. Viene apagado.
- **Reproductor:** componente que decodifica y muestra un stream.
- **Núcleo:** código en Rust con la lógica del producto, sin interfaz.
