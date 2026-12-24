> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: modo portable

## Funcionales

### RF-30: Modo portable

La aplicación debe poder guardar sus datos en una carpeta junto a su ejecutable. Es opcional y está apagado por defecto.
Fuente: declaración del usuario (2026-12-24): si la aplicación llega a ser portable, la gente no querrá que guarde archivos en su AppData, y cada opción debe ser opcional en Configuración.

## No funcionales

### RNF-11.2: Cambiar de sitio no pierde datos

Refines: RNF-11
Característica ISO/IEC 25010: fiabilidad (recuperabilidad).
Activar o quitar el modo portable no debe borrar ni sobrescribir ningún dato de la persona, tampoco si falla a medias.
Fuente: declaración del usuario (2026-12-24). [umbral inferido por el asistente]

## Límite conocido

La clave de TMDB se queda en el almacén de claves del equipo, también en modo portable. Llevarla en un archivo junto a la aplicación incumpliría RNF-16.
