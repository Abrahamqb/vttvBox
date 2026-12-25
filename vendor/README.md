# vendor

## librqbit 9.1.0 (AD-78)

Copia del paquete publicado en crates.io (licencia Apache-2.0: aviso en `LICENSE-librqbit` y texto en `LICENSE-APACHE-2.0`), sin `webui/`, con `librqbit.patch` aplicado. `webui/` solo la usa la característica `webui`, que no se activa. `Cargo.toml` usa esta copia mediante `[patch.crates-io]`.

El parche solo permite elegir cuánto se adelanta la lectura, olvidar una pieza y no servirla a otros, avisar de una pieza rechazada por su hash y no volver a reservar una pieza que se está comprobando.

Comprobar que no difiere en nada más, desde la raíz del repositorio:

```sh
git apply -R --check vendor/librqbit.patch
git apply -R vendor/librqbit.patch
git diff --no-index --ignore-cr-at-eol <registro de cargo>/librqbit-9.1.0 vendor/librqbit   # solo webui/ y .cargo-ok
git checkout -- vendor/librqbit
```

Actualizar la versión: copiar el paquete nuevo en `vendor/librqbit` sin `webui/`, confirmar la copia sin cambios en su propio commit, ejecutar `git apply --3way vendor/librqbit.patch` y volver a generar el parche con `git diff --output=vendor/librqbit.patch <commit de la copia> -- vendor/librqbit`. `cargo audit` puede no avisar sobre un crate por ruta: revisar RustSec a mano.

## gpui_renderer_d3d11 0.3.0 (AD-158)

Copia del paquete publicado en crates.io (licencia Apache-2.0, texto en su `LICENSE-APACHE`), con `gpui_renderer_d3d11.patch` aplicado. Solo se usa en Windows.

El parche solo añade dos capas debajo de la interfaz, una para el vídeo y otra negra que tapa el escritorio, y `set_video_chain`, que pone en ella la superficie de vídeo de mpv. Sin llamarla, se dibuja igual que antes.

Se comprueba y se actualiza como `librqbit`, con sus nombres. Tiene que ser la misma versión que `gpui`.
