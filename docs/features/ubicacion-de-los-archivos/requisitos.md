> Estado: borrador, por revisar por el usuario. Pidió redactarla y hacerla el 2026-12-24
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: ubicación de los archivos

## Funcionales

### RF-31: Ver y elegir dónde se guardan los archivos

Configuración debe mostrar dónde se guardan los datos y dónde lo descargado, y permitir elegir otra carpeta para lo descargado, con una ruta por defecto a la que se puede volver.
Fuente: declaración del usuario (2026-12-24): la aplicación debe mostrar dónde se almacenan las cosas, con cada opción opcional y una ruta por defecto.

## No funcionales

### RNF-11.3: La carpeta elegida no pierde archivos ajenos

Refines: RNF-11
Característica ISO/IEC 25010: seguridad física (operación restringida).
La aplicación solo debe borrar archivos dentro de una subcarpeta creada por ella.
Fuente: el motor de torrents borra su carpeta entera al arrancar y al apagarse (AD-34). [inferido]
