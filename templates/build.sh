#!/usr/bin/env bash
# Build attendance report PDFs.
#   ./build.sh        -> attendance-mca.pdf and attendance-msc.pdf
#   ./build.sh mca    -> only attendance-mca.pdf
set -euo pipefail
cd "$(dirname "$0")"

programs=("$@")
if [ ${#programs[@]} -eq 0 ]; then
  programs=(mca msc)
fi

for prog in "${programs[@]}"; do
  echo "Building attendance-$prog.pdf"
  for pass in 1 2; do
    pdflatex -interaction=nonstopmode -halt-on-error \
      -jobname="attendance-$prog" \
      "\def\AttendanceProgram{$prog}\input{attendance_report}" >/dev/null
  done
  rm -f "attendance-$prog.aux" "attendance-$prog.out"
done

echo "Done."
