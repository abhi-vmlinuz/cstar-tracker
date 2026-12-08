# cstar-tracker

A small terminal tool for taking daily attendance in a department. You mark the
absentees; it writes:

```
Attendance/MM-DD-YYYY-<COHORT>.pdf     one report per cohort
Attendance/MM-DD-YYYY-absentees.md     consolidated list with roll numbers
```

The layout is LaTeX. The tool fills `data/*.tex`, calls `build.sh`, then calls
`make-absentees.sh`, so the PDFs look the same whether you drive them from the
TUI or by hand.

## Install

Needs Rust, `pdflatex` (TeX Live) and bash.

```sh
git clone git@github.com:abhi-vmlinuz/cstar-tracker.git
cd cstar-tracker
sudo make install          # /usr/local/bin/cstar-tracker
# or: make install PREFIX=$HOME/.local
```

`make` targets: `build`, `check`, `test`, `lint`, `install`, `uninstall`,
`clean`, `run`.

## First run

Set up a workspace (the directory that will hold the template and the output
folder):

```sh
cd /path/to/department-repo
cstar-tracker init                 # writes ~/.config/cstar-tracker/config.toml
cstar-tracker import students.csv  # copies the seed in and validates it
```

`init` creates:

| Path | Purpose |
|---|---|
| `~/.config/cstar-tracker/config.toml` | what to read and where to write |
| `~/.config/cstar-tracker/students.csv` | seed list (`init` leaves it empty) |
| `<workspace>/Templates/AttendanceReport/` | LaTeX layout + build scripts |
| `<workspace>/Attendance/` | generated PDFs and markdown |

If the config already exists, `init` refuses to clobber it unless you pass
`--force`. `--config FILE` puts the config somewhere else, and
`--workspace DIR` points at a directory other than the current one.

## Seeding students

The seed is a two-column CSV or TSV:

```csv
programme,name
MCA,ABHINANDH V ANIL
MCA,ABHISHEK A
MCA,ABHISHEK VINCENT
MSc,AALIYA A SALIM
```

Rules:

- Header is required. `programme` (or `program`/`cohort`) and `name` (or
  `student`) are matched case-insensitively.
- `programme` must match a cohort `key` or `label` from the config.
- **Row order per programme decides the roll numbers**: the first MCA row is
  `MCA001`, the second `MCA002`, and so on. Keep the order you want printed.
- Blank rows are skipped. Duplicate names in one programme and unknown
  programmes abort the import with the row number.
- A `.tsv` extension selects tab-separated parsing.

`cstar-tracker import FILE` validates the file before copying it into place, so
a bad seed never replaces a good one. To give the tool to another department,
hand them the binary, this README, and their own CSV.

Config lives at `~/.config/cstar-tracker/config.toml` (or
`$XDG_CONFIG_HOME/cstar-tracker/config.toml`):

```toml
workspace = "/home/user/dept"
students = "students.csv"                  # relative to the config file
attendance_dir = "Attendance"              # relative to the workspace
template_dir = "Templates/AttendanceReport"
batch = "2026"
semester = "II"
college = "Rajagiri College of Social Sciences (Autonomous)"
department = "Department of Computer Science"
logo_left = "../../Assets/RCSS_crn.png"    # relative to template_dir
logo_right = "../../Assets/CSTAR_LOGO_NO_BG.png"

[[cohorts]]
key = "mca"
label = "MCA"
prefix = "MCA"

[[cohorts]]
key = "msc"
label = "MSc"
prefix = "MSC"
```

The layout draws exactly two cohorts. Logos are optional: point the paths at
`""` or leave the files missing and the header omits them. `key` names the data
file (`data/mca.tex`) and is what a programme column must contain; `label` is
printed on the PDF; `prefix` builds the roll numbers.

## Daily use

Run `cstar-tracker` anywhere; the config decides the workspace.

- Everyone starts present.
- Type to fuzzy-search (fzf-style scoring: typos and out-of-order tokens work,
  `vin abhi` finds `ABHISHEK VINCENT`). Roll numbers match too.
- `↑`/`↓` move, `Enter` toggles absent, `Ctrl+U` clears the search.
- `Ctrl+S` saves and generates, `Esc` clears the search, `Esc` again quits.

Non-interactive runs:

```sh
cstar-tracker --date 2026-12-08 --absent-file Attendance/12-08-2026.md
cstar-tracker --absent "Siddharth,Ann maria"
cstar-tracker --dry-run --absent-file Attendance/12-08-2026.md
```

The markdown reader takes `- Name` or `* Name` bullets. Names are resolved
against the seed with prefix, Levenshtein and order bonuses; an ambiguous name
aborts with the candidates instead of guessing.

## Layout

```
src/main.rs       CLI, TUI loop, non-interactive runs
src/config.rs     config load, CSV/TSV seeding, init, import
src/model.rs      cohorts, students, roll numbers, date formatting
src/fuzzy.rs      fzf-style filter + name resolution (with tests)
src/app.rs        selection state, counts, key handling
src/ui.rs         ratatui rendering
src/generate.rs   LaTeX data files, PDF build, markdown
templates/        attendance_report.tex, build.sh, make-absentees.sh
examples/         sample seed
```

`build.sh <key>...` builds `attendance-<key>.pdf` for each data file.
`make-absentees.sh MM-DD-YYYY <key>...` writes the consolidated markdown and
honours `ATTENDANCE_DIR`.

## Development

```sh
make test    # unit tests for seeding, fuzzy matching, dates, sanitising
make lint    # clippy, warnings denied
cargo run -- --config /tmp/test.toml --date 2026-12-08 --dry-run
```
