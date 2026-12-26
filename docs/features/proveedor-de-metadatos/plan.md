> Estado: aprobado
> Última actualización: 2026-12-25
> Modo: new-feature

# Plan HU-46

1. Delimitar la excepción y revisar RF-01, RF-10, RF-15, RF-19 y RNF-02.
2. Implementar el índice de identidades, la preferencia y el cliente tipado. Probar con SQLite temporal y servidores locales.
3. Integrar selección, validación, credenciales del sistema y renovación del catálogo. Verificar las puertas de calidad y registrar los criterios observables.

# Plan HU-49

1. Puerto `ImageCache`, adaptador `DiskImages`, caso de uso `ImageSpace`, conexión en la raíz de composición y selector en Configuración, hoy en Almacenamiento (HU-103).
2. Observar en Windows, con una carpeta de datos temporal, dos aperturas seguidas.
3. Pendiente: borrar las imágenes y el Inicio guardado al quitar la clave de TMDB (AD-84, AD-112), antes de distribuir.

# Plan HU-106

1. Tarjetas y campo de clave a la vista solo cuando hace falta.
2. Observar en Windows. Los criterios que piden una clave válida de TMDB necesitan que el usuario preste la suya.
3. Descartado el 2026-12-25: textos en español para Cinemeta con Wikidata y Wikipedia (AD-149). Cinemeta se retiró (AD-168).

# Plan HU-123

1. Integrar la clave al compilar con `--release` y retirar Cinemeta, MetaHub y Wikimedia.
2. Resolver por IMDb las portadas ya guardadas y las de los catálogos de addons.
3. Reducir Configuración → Catálogo a la clave y poner el logotipo en «Acerca de».
4. Observar en Windows la versión optimizada con una carpeta de datos temporal.
