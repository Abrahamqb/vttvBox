> Estado: aprobado (el usuario aprobó todos los documentos el 2026-12-24). Programarla sigue reservado al usuario
> Última actualización: 2026-12-24
> Modo: new-feature

# Requisitos: listas propias

Idea del usuario (2026-12-24): un apartado de TV donde cada persona ponga la URL de su propia lista M3U, sin que la aplicación traiga ninguna integrada. Todo lo demás de estos documentos lo propuso el asistente, tras analizar la idea desde tres posturas (a favor, en contra y suponiendo que fracasó). El usuario aprobó los documentos el 2026-12-24.

Antes de programar se añade el requisito de sistema a `docs/02-requisitos.md`, se amplía RNF-02 para exigir también 0 listas y se cambia `docs/01-alcance.md`, que hoy cubre películas y series.

## Funcionales

### RF-L1: Agregar una lista propia

La persona debe poder agregar, actualizar y quitar una lista M3U mediante su dirección, tras aceptar un aviso de responsabilidad.
Fuente: declaración del usuario (2026-12-24); el aviso es propuesta del asistente, como el de los addons.

### RF-L2: Encontrar y ver un canal

La persona debe poder buscar un canal de su lista por nombre y reproducirlo como directo.
Fuente: propuesta del asistente. [inferido]

## No funcionales

### RNF-L1: Neutralidad

Característica ISO/IEC 25010: adecuación funcional (corrección), como RNF-02.
Una instalación nueva tiene 0 listas y 0 canales, y no hace ninguna petición a listas. La aplicación y el repositorio no sugieren ni enlazan dónde conseguirlas.
Fuente: declaración del usuario (2026-12-24) y `AGENTS.md`, sección 6.

### RNF-L2: La lista no es de confianza

Característica ISO/IEC 25010: seguridad (confidencialidad y resistencia).
La lista se lee con límites de tamaño, de cantidad y de tiempo. Solo se usan el nombre y la dirección `http(s)` de cada canal. Las direcciones pueden llevar usuario y clave: no aparecen en registros, errores ni exportaciones.
Fuente: propuesta del asistente a partir de `AGENTS.md`, sección 3.
