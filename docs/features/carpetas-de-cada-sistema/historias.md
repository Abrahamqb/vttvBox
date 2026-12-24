> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Historias de usuario: carpetas de cada sistema

## HU-96: Guardar cada cosa donde el sistema la espera

Cubre: RNF-01.1.

**Historia.** Como persona que usa vttvBox en Linux o macOS, quiero que lo descargado vaya a la caché, para que mis copias de seguridad y limpiezas funcionen como con el resto de aplicaciones.

**Criterios de aceptación.**

1. CA-96.1: En Linux, la base de datos sigue en `$XDG_DATA_HOME/vttvBox` y las imágenes, el vídeo temporal y el último Inicio van a `$XDG_CACHE_HOME/vttvBox` (por defecto `~/.cache/vttvBox`).
2. CA-96.2: En macOS, la base de datos sigue en `~/Library/Application Support/vttvBox` y lo demás va a `~/Library/Caches/vttvBox`.
3. CA-96.3: En Windows todo sigue en `%LOCALAPPDATA%\vttvBox`, y una instalación con datos los conserva.
4. CA-96.4: En Linux y macOS, las imágenes que ya estaban guardadas pasan a la carpeta nueva.

**Estado.** implementada, sin verificar (2026-12-24): falta observar Linux, macOS y, en Windows, el vídeo temporal y una instalación anterior. Decisión AD-141.
