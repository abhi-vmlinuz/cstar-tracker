#!/usr/bin/env bash
# Check that this machine can build and run cstar-tracker.
#   ./scripts/check-deps.sh          runtime: pdflatex, shell tools, LaTeX packages
#   ./scripts/check-deps.sh --build  also: cargo, rustc, make, install
set -u

build=0
[ "${1:-}" = "--build" ] && build=1

missing=0
check_cmd() {
  if command -v "$1" >/dev/null 2>&1; then
    printf 'ok       %s\n' "$1"
  else
    printf 'MISSING  %s\n' "$1"
    missing=1
  fi
}

commands=(bash awk sed find sort grep pdflatex)
if [ "$build" -eq 1 ]; then
  commands+=(cargo rustc make install)
fi
for cmd in "${commands[@]}"; do
  check_cmd "$cmd"
done

if command -v kpsewhich >/dev/null 2>&1; then
  for file in article.cls geometry.sty graphicx.sty xcolor.sty colortbl.sty \
    array.sty tabularx.sty tikz.sty tgtermes.sty tgheros.sty; do
    if kpsewhich "$file" >/dev/null 2>&1; then
      printf 'ok       %s\n' "$file"
    else
      printf 'MISSING  %s (a TeX Live package)\n' "$file"
      missing=1
    fi
  done
else
  printf 'skip     TeX package check (kpsewhich not found)\n'
fi

if [ "$missing" -eq 0 ]; then
  echo "All dependencies found."
else
  echo "Some dependencies are missing - see the README install notes." >&2
fi
exit "$missing"
