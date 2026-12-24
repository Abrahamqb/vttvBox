#!/usr/bin/env bash
# Comprueba que PR_TITLE sea una frase corta sin prefijo (AD-135).
# Con --selftest prueba sus propias reglas. El verbo en imperativo lo revisa una persona.
set -euo pipefail
export LC_ALL=C.UTF-8

check() {
  local title=$1 types='feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert'
  [[ $title =~ ^[[:upper:]] ]] || { echo "Empieza con mayúscula."; return 1; }
  [ "${#title}" -lt 60 ] || { echo "Usa menos de 60 caracteres (tiene ${#title})."; return 1; }
  [[ $title != *. ]] || { echo "Quita el punto final."; return 1; }
  ! grep -qiE "^($types)(\([^)]*\))?!?:" <<<"$title" || { echo "Quita el prefijo de commit."; return 1; }
  ! grep -qiE '^(develop|main)$' <<<"$title" || { echo "Di qué cambia, no el nombre de la rama."; return 1; }
}

if [ "${1:-}" = --selftest ]; then
  for good in 'Añade el salto al siguiente episodio' 'Ábrelo en pantalla completa' 'Publica la versión 0.1.0'; do
    check "$good" >/dev/null || { echo "Debía aceptar: $good"; exit 1; }
  done
  for bad in 'feat: Develop' 'Fix(ui): corrige el foco' 'añade algo' 'Añade algo.' 'Develop' '' "A$(printf 'ñ%.0s' {1..59})"; do
    ! check "$bad" >/dev/null || { echo "Debía rechazar: $bad"; exit 1; }
  done
  echo "Reglas de título comprobadas."
  exit
fi

if ! reason=$(check "$PR_TITLE"); then
  echo "::error::Título del pull request: $reason"
  exit 1
fi
