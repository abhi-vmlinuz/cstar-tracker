#!/usr/bin/env bash
# Build the consolidated absentee list (markdown) for one day.
#
#   ./make-absentees.sh 12-08-2026 [key ...]
#
# Reads data/<key>.tex for each key (default: every data/*.tex file) and writes
# $ATTENDANCE_DIR/<date>-absentees.md (default: ../../Attendance).
set -euo pipefail
cd "$(dirname "$0")"

date_token="${1:-}"
if [ -z "$date_token" ]; then
  echo "usage: ./make-absentees.sh MM-DD-YYYY [key ...]" >&2
  exit 1
fi
shift || true

keys=("$@")
if [ ${#keys[@]} -eq 0 ]; then
  mapfile -t keys < <(
    find data -maxdepth 1 -name '*.tex' -printf '%f\n' | sed 's/\.tex$//' | sort
  )
fi

out="${ATTENDANCE_DIR:-../../Attendance}/${date_token}-absentees.md"
display_date="$(sed -n 's/^\\AttendanceDate{\(.*\)}$/\1/p' "data/${keys[0]}.tex")"

emit() {
  local file="$1"
  awk '
    /^\\AttendanceProgramme\{/ { prog = $0; sub(/^\\AttendanceProgramme\{/, "", prog); sub(/\}$/, "", prog) }
    /^\\AttendanceRollPrefix\{/ { prefix = $0; sub(/^\\AttendanceRollPrefix\{/, "", prefix); sub(/\}$/, "", prefix) }
    /^\\AttendanceStudent\{/ {
      n++
      line = $0
      sub(/^\\AttendanceStudent\{/, "", line)
      sub(/\}$/, "", line)
      split(line, parts, "}{")
      if (parts[2] == "A") {
        absent++
        rows[absent] = sprintf("| %d | %s%03d | %s |", n, prefix, n, parts[1])
      }
    }
    END {
      printf "### %s — **%d absent**\n\n", prog, absent
      if (absent == 0) {
        print "_None._\n"
      } else {
        print "| Sl. No. | Roll No. | Student Name |"
        print "|---|---|---|"
        for (i = 1; i <= absent; i++) print rows[i]
        print ""
      }
    }
  ' "$file"
}

{
  printf '# Absentees — %s\n\n' "$display_date"
  total=0
  parts=()
  for key in "${keys[@]}"; do
    file="data/${key}.tex"
    [ -f "$file" ] || continue
    emit "$file"
    count=$(grep -c '^\\AttendanceStudent{[^}]*}{A}' "$file" || true)
    total=$((total + count))
    label=$(sed -n 's/^\\AttendanceProgramme{\(.*\)}$/\1/p' "$file")
    parts+=("${label} ${count}")
  done
  joined=$(printf '%s + ' "${parts[@]}")
  joined=${joined% + }
  printf '**Total absent: %d** (%s)\n' "$total" "$joined"
} > "$out"

echo "Wrote $out"
