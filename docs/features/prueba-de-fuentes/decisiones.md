> Estado: propuesto (el usuario eligió el comportamiento el 2026-12-24; falta que apruebe los documentos)
> Última actualización: 2026-12-24
> Modo: new-feature

# Decisiones: prueba de fuentes

## AD-155: Probar una fuente es recibir su principio
Date: 2026-12-24
Context: el usuario pidió probar las 10 primeras fuentes descargando 15 MB de cada una y quitar de la lista las que no entreguen nada. También pidió que se le preguntara antes si había otra forma.
Options:
- A) Recibir los primeros datos, con 15 segundos de plazo.
- B) Descargar 15 MB. Da una idea de la velocidad, pero gasta hasta 150 MB por lista, y una fuente lenta y válida puede no llegar a tiempo.
Decision: A, elegida por el usuario entre las opciones del asistente. También eligió que las que fallan pasen a un grupo al final en lugar de desaparecer y que la opción empiece apagada.
Consequences:
- Orden: el usuario eligió primero conservar el de los filtros y, al verlo en uso el mismo día, pidió ir de la más rápida a la más lenta. La rapidez pesa más que las semillas y que la variante exacta del español, pero no saca una fuente de su grupo de idioma.
- En un torrent se usa la sesión aparte de AD-106 y la misma lectura da el idioma. Las pruebas y las comprobaciones de idioma comparten las 5 a la vez, porque en el motor la espera gastaría el plazo. Lo mínimo que entrega un torrent es una pieza entera.
- En un enlace directo se pide solo el principio (`Range`) y se lee el primer trozo. Hasta ahora los enlaces directos no se tocaban antes de elegirlos: su servidor ve la dirección IP del equipo, y por eso la opción empieza apagada y su texto lo dice.
- El aviso del motor de torrents menciona también esta prueba.
- El resultado no se guarda en el dispositivo: una fuente que hoy no responde puede hacerlo mañana.
Status: active
