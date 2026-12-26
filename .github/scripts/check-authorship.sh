#!/usr/bin/env bash
# Comprueba que ningún commit, rama o pull request atribuya autoría a una IA.
# Lee BASE y HEAD (rango de commits) y, si existen, PR_BRANCH, PR_TITLE y PR_BODY.
set -euo pipefail

tools='claude (code|opus|sonnet|haiku|fable)|\[?claude code|chatgpt|openai|codex|copilot|gemini|cursor|codeium|devin|aider'
emails='@(anthropic|openai|cursor)\.com|copilot|devin-ai'
identity="$tools|$emails"
credit="^[[:space:]]*(co-authored-by|signed-off-by|assisted-by|generated-by):.*($identity|claude)|(generated|created|written|made) (with|by|using) .{0,3}($tools|claude|ai\b)"
failed=0

fail() {
  echo "::error::$1"
  failed=1
}

# Una rama nueva o un historial reescrito no tiene base utilizable: se usa main.
git merge-base "$BASE" "$HEAD" >/dev/null 2>&1 || BASE=origin/main

commits=$(git rev-list "$BASE..$HEAD")
for commit in $commits; do
  short=${commit:0:8}
  ! git log -1 --format='%an <%ae>%n%cn <%ce>' "$commit" | grep -iE -- "$identity" >/dev/null ||
    fail "$short tiene una IA como autora o committer."
  ! git log -1 --format=%B "$commit" | grep -iE -- "$credit" >/dev/null ||
    fail "$short atribuye el trabajo a una IA en su mensaje."
done

! grep -qiE '^(claude|codex|copilot|cursor|devin)/' <<<"${PR_BRANCH:-}" || fail "El nombre de la rama atribuye el trabajo a una IA."
! grep -qiE -- "$credit" <<<"${PR_TITLE:-}"$'\n'"${PR_BODY:-}" || fail "El texto del pull request atribuye el trabajo a una IA."

[ "$failed" -ne 0 ] || echo "Revisados $(wc -w <<<"$commits") commits."
exit "$failed"
