# cstar-tracker

A terminal tool for taking daily attendance in a department. You mark the
absentees; it writes:

```
Attendance/MM-DD-YYYY-<COHORT>.pdf     one report per cohort
Attendance/MM-DD-YYYY-absentees.md     consolidated list with roll numbers
```

Reports are LaTeX. The tool fills `data/*.tex`, calls `build.sh`, then calls
`make-absentees.sh`, so the PDFs are identical whether you drive them from the
TUI or run the scripts by hand.

---

## Install

Needs Rust, `pdflatex` (TeX Live) and bash.

```sh
git clone git@github.com:abhi-vmlinuz/cstar-tracker.git
cd cstar-tracker
make build
sudo make install-only     # /usr/local/bin/cstar-tracker

# user-local, no root:
make install PREFIX=$HOME/.local
```

`make` targets: `build`, `check`, `test`, `lint`, `install`, `install-only`,
`uninstall`, `clean`, `run`, `doctor`.

`install` builds then copies; `install-only` copies an existing binary. Under
`sudo`, use `install-only` so Cargo never writes into `target/` as root.
`PREFIX` is absolute (`/usr/local` by default), so `sudo` does not redirect it
to root's home. `PREFIX=$HOME/.local` is expanded by your shell before `sudo`
ever sees it, but there is no reason to elevate for a directory you own.

---

## Installing on another machine

The LaTeX template and the build scripts are compiled into the binary
(`include_str!`), so a new machine only needs the binary, TeX Live and bash.
You never copy `templates/` by hand: `init` writes the embedded copies into the
workspace.

### 1. Check what is missing

```sh
bash scripts/check-deps.sh          # runtime: pdflatex, shell tools, LaTeX packages
bash scripts/check-deps.sh --build  # also: cargo, rustc, make, install
```

or `make doctor`. It prints `ok`/`MISSING` per dependency and exits non-zero if
anything is missing.

### 2. Install the dependencies

| Need | Fedora | Debian / Ubuntu | Arch |
|---|---|---|---|
| Rust | `sudo dnf install rust cargo` | `sudo apt install cargo rustc` | `sudo pacman -S rustup` |
| TeX | `sudo dnf install texlive-scheme-basic texlive-collection-latexextra texlive-pgf texlive-tex-gyre` | `sudo apt install texlive-latex-base texlive-latex-recommended texlive-latex-extra texlive-pictures texlive-fonts-recommended texlive-fonts-extra` | `sudo pacman -S texlive-basic texlive-latex texlive-latexrecommended texlive-latexextra texlive-pictures texlive-fontsextra` |
| Shell tools | preinstalled | `sudo apt install bash coreutils findutils gawk sed` | preinstalled |

### Void Linux

Void splits TeX Live into collection packages, so install the collections the
template actually uses:

```sh
sudo xbps-install -S rust git make texlive-latexextra texlive-fontsextra
```

- `rust` provides both `rustc` and `cargo`.
- `texlive-latexextra` pulls in `texlive-core` and `texlive-pictures`
  (`tikz`, `xcolor`, `colortbl`, `geometry`, `tabularx`, ...).
- `texlive-fontsextra` provides the TeX Gyre fonts (`tgtermes`, `tgheros`).
- `texlive` (the full scheme) also works, but it is several GB.
- Shell tools (`bash`, `coreutils`, `findutils`, `gawk`, `sed`, `grep`) are
  part of the base system.

This works on both the glibc and musl variants of Void; musl only changes the
C library the binary links against. If `check-deps.sh` reports a missing
`.sty`, find the package that owns it:

```sh
tlmgr search --file geometry.sty --global     # what TeX Live calls it
xbps-query -o "$(kpsewhich geometry.sty)"     # which xbps package installed it
```

Only Fedora has been tested end to end; the other columns are the usual package
names. If one differs, ask the package manager which package ships the file
`check-deps.sh` reports missing:

```sh
dnf provides '*/geometry.sty'
apt-file search geometry.sty
pacman -F geometry.sty
```

The template needs `article`, `geometry`, `graphicx`, `xcolor`, `colortbl`,
`array`, `tabularx`, `tikz` and the TeX Gyre Termes/Heros fonts (`tgtermes`,
`tgheros`).

### 3. Build, install, initialise

```sh
make build
sudo make install-only             # or: make install PREFIX=$HOME/.local

cd /path/to/department-repo
cstar-tracker init --workspace .
cstar-tracker --dry-run
```

Nothing else is tied to the machine: the config lives in
`~/.config/cstar-tracker/`, the template and the reports live in the workspace,
so copying those two locations reproduces the setup exactly.

---

## How the paths fit together

There are three separate locations. Confusing them is the usual source of
"I changed the config and nothing happened".

| Location | What it is | Chosen by |
|---|---|---|
| `~/.config/cstar-tracker/` | your personal config + student seed | `--config` |
| `<workspace>/Templates/AttendanceReport/` | LaTeX layout, build scripts, daily `data/*.tex` | `workspace` + `template_dir` |
| `<workspace>/Attendance/` | the PDFs and markdown you hand out | `workspace` + `attendance_dir` |

`workspace` is the root of the repository or folder that owns the reports.
For CSTAR that is `~/CSTAR`. It is **not** where the binary is installed and
**not** where the config lives. Use the department repo root so the generated
reports are versioned next to everything else.

Every other path is resolved from one of those:

```
config.toml
  workspace        absolute, or relative to the config file
  students         relative to the config file
  template_dir     relative to workspace
  attendance_dir   relative to workspace
  logo_left        relative to template_dir  (LaTeX's working directory)
  logo_right       relative to template_dir
```

One binary can serve several departments: keep one config per department and
pass `--config` to pick between them.

---

## First run

### If you already have a workspace and a seed

```sh
cd /path/to/department-repo
cstar-tracker init --workspace . --from-csv students.csv
cstar-tracker --dry-run          # should list students without writing anything
```

### If you are starting from nothing

```sh
cd /path/to/department-repo
cstar-tracker init --workspace .
$EDITOR ~/.config/cstar-tracker/students.csv
cstar-tracker --dry-run
```

`init` creates a header-only seed (`programme,name`), so a run fails until you
add students or use `--from-csv`. That failure is intentional: it stops you
generating an empty report.

What `init` writes:

| Path | Purpose |
|---|---|
| `~/.config/cstar-tracker/config.toml` | what to read and where to write |
| `~/.config/cstar-tracker/students.csv` | the seed list |
| `<workspace>/Templates/AttendanceReport/` | LaTeX layout + build scripts + `data/` |
| `<workspace>/Attendance/` | created if missing |

`init` never overwrites existing template files unless you pass
`--force-templates`. That protects local edits, but it also means upgrading the
tool does not upgrade an installed template by default. The config is left
alone unless you pass `--force`, and an existing `students.csv` is kept (a
`--from-csv` import replaces it). The config and seed are written atomically,
so an interrupted `init` never leaves a truncated file.

`--config FILE` writes the config somewhere else; `--workspace DIR` points at a
directory other than the current one.

---

## Config reference

`~/.config/cstar-tracker/config.toml` (or
`$XDG_CONFIG_HOME/cstar-tracker/config.toml`):

```toml
workspace = "/home/user/dept"
students = "students.csv"                  # relative to the config file
attendance_dir = "Attendance"              # relative to the workspace
template_dir = "Templates/AttendanceReport" # relative to the workspace
batch = "2026"
semester = "II"
college = "Rajagiri College of Social Sciences (Autonomous)"
department = "Department of Computer Science"
logo_left = "../../Assets/RCSS_crn.png"    # relative to template_dir
logo_right = "../../Assets/CSTAR_LOGO_NO_BG.png"

[[cohorts]]
key = "mca"       # data/mca.tex, and the `programme` value in the seed
label = "MCA"     # printed on the PDF
prefix = "MCA"    # roll numbers: MCA001, MCA002, ...

[[cohorts]]
key = "msc"
label = "MSc"
prefix = "MSC"
```

| Field | Required | Default | Meaning |
|---|---|---|---|
| `workspace` | yes | — | root that owns template and outputs |
| `students` | no | `students.csv` | seed file, relative to the config |
| `attendance_dir` | no | `Attendance` | output folder, relative to workspace |
| `template_dir` | no | `Templates/AttendanceReport` | LaTeX folder, relative to workspace |
| `batch` | no | `2026` | printed on the form only |
| `semester` | no | `II` | printed on the form only |
| `college` | no | Rajagiri | header line |
| `department` | no | Department of Computer Science | header line |
| `logo_left` | no | `../../Assets/RCSS_crn.png` | header logo, relative to `template_dir` |
| `logo_right` | no | `../../Assets/CSTAR_LOGO_NO_BG.png` | header logo, relative to `template_dir` |
| `cohorts` | yes | — | exactly two blocks, in report order |

The layout draws **exactly two cohorts**, one PDF each. `key` must be unique
and is also the `programme` value accepted in the seed (matched
case-insensitively, so `mca`, `MCA` and the label `MCA` all work).

---

## Students and seeding

The seed is a CSV or TSV with **one header row and two columns**:

```csv
programme,name
MCA,ABHINANDH V ANIL
MCA,ABHISHEK A
MCA,ABHISHEK VINCENT
MSc,AALIYA A SALIM
```

| Column | Accepted header names |
|---|---|
| programme | `programme`, `program`, `cohort` |
| name | `name`, `student`, `student name` |

Header matching and programme matching are case-insensitive. Extra columns are
ignored, so a spreadsheet export with additional fields still imports.

Rules:

- **Row order per programme decides the roll numbers.** The first MCA row is
  `MCA001`, the second `MCA002`, and so on. This is why the seed has two
  columns, not three: the roll is derived from the position plus the cohort's
  `prefix`, so it cannot drift out of sync with the list.
- Consequence: inserting a student in the middle renumbers everyone after
  them. Append new students at the end if roll numbers have already been
  published.
- Blank rows are skipped.
- Unknown programme, duplicate name within a programme, missing header, or a
  programme with zero students abort the import with the row number.
- A `.tsv` extension selects tab-separated parsing; every other extension is
  treated as CSV.
- `import` validates the whole file first and only then replaces the seed, so
  a bad file never destroys a good list.

```sh
cstar-tracker import students.csv
```

The absentee markdown and the PDFs show **three columns** (`Sl. No.`,
`Roll No.`, `Student Name`). That is not a third seed column — serial and roll
are generated at build time.

---

## Logos and branding

The header has three configurable pieces: `college`, `department`, and the two
logos. Logos are optional and are handled gracefully:

- Paths are relative to `template_dir`, because `build.sh` runs LaTeX inside
  that directory. With the default layout that makes `../../Assets/...` equal
  to `<workspace>/Assets/...`.
- If a path is empty (`""`) or the file does not exist, that logo is simply
  omitted. The build does not fail and the header text stays centred.
- Left logo is capped at 28 mm high, right logo at 26 mm high. Width scales
  with the image, so crop very wide images first — the header column is 30 mm.
- `pdflatex` accepts PNG, JPEG and PDF images. SVG is not supported.

For a new department with no crests:

```toml
college = "Some College (Autonomous)"
department = "Department of Physics"
logo_left = ""
logo_right = ""
```

Or copy images into the workspace and reference them:

```toml
logo_left = "../../Assets/college.png"   # = <workspace>/Assets/college.png
logo_right = ""
```

---

## Daily use

Run `cstar-tracker` anywhere; the config decides the workspace.

- Everyone starts present.
- Type to fuzzy-search. Scoring is fzf-style, so typos and out-of-order tokens
  work: `vin abhi` finds `ABHISHEK VINCENT`, `abhisek` finds him too. Roll
  numbers match as well (`mca003`).
- `↑`/`↓` move, `Enter` toggles absent, `Ctrl+U` clears the search.
- `Ctrl+S` saves and generates, `Esc` clears the search, `Esc` again quits.

Non-interactive runs, for a day that already has a markdown list:

```sh
cstar-tracker --date 2026-12-08 --absent-file Attendance/12-08-2026.md
cstar-tracker --absent "Siddharth,Ann maria"
cstar-tracker --dry-run --absent-file Attendance/12-08-2026.md
```

A non-interactive run refuses to overwrite an existing report for the same
date; pass `--force` to regenerate it.

The markdown reader takes `- Name` or `* Name` bullets, grouped or not. An
`--absent-file` path is tried relative to the current directory first, then to
the workspace. Names are resolved against the seed with prefix, Levenshtein and
token-order bonuses; an ambiguous name aborts and prints the candidates instead
of guessing.

---

## Outputs

For `--date 2026-12-08` and the two cohorts above:

```
Attendance/12-08-2026-MCA.pdf
Attendance/12-08-2026-MSC.pdf
Attendance/12-08-2026-absentees.md
```

The file token is `MM-DD-YYYY`; the date printed inside is
`DD Month YYYY (Weekday)`. PDF names use the cohort `prefix` with punctuation
stripped (`M.Sc` → `12-08-2026-MSC.pdf`).

The markdown lists both cohorts with serial, roll and name, plus the combined
total. It is generated from the same `data/*.tex` as the PDFs, never hand-edited.

---

## Manual build

The TUI is optional. The installed template directory works by itself:

```sh
cd <workspace>/Templates/AttendanceReport
./build.sh                 # every data/*.tex
./build.sh mca             # one cohort
./make-absentees.sh 12-08-2026
```

`data/<key>.tex` holds the values for one report:

```latex
\AttendanceProgramme{MCA}
\AttendanceRollPrefix{MCA}
\AttendanceBatch{2026}
\AttendanceSemester{II}
\AttendanceDate{08 December 2026 (Tuesday)}
\AttendanceCollege{Rajagiri College of Social Sciences (Autonomous)}
\AttendanceDepartment{Department of Computer Science}
\AttendanceLogoLeft{../../Assets/RCSS_crn.png}
\AttendanceLogoRight{../../Assets/CSTAR_LOGO_NO_BG.png}
\AttendanceCourse{}
\AttendanceFaculty{}

\AttendanceStudent{ABHINANDH V ANIL}{P}   % P = present
\AttendanceStudent{ISHIMWE DIEME}{A}      % A = absent
```

`make-absentees.sh` honours `ATTENDANCE_DIR` if the output folder moved.

---

## Troubleshooting

| Symptom | Cause |
|---|---|
| `cannot read ...config.toml` | run `cstar-tracker init` or pass `--config` |
| `no attendance_report.tex` | `template_dir` is wrong or `init` was never run for this workspace |
| `no students for programme` | seed is header-only or a cohort has no rows |
| `cohort prefixes ... produce the same report file name` | the two cohorts need distinct `prefix` values |
| `... is not a directory` | `workspace` or `attendance_dir` points at a file |
| `... already exists (pass --force to overwrite)` | a report for that date is already generated |
| build fails with `File ... not found` | a logo path is wrong; set it to `""` to rule that out |
| build fails with `File ... .sty not found` | a TeX package is missing; run `make doctor` to see which |
| logo not showing | path is relative to `template_dir`, not the workspace; check the extension (PNG/JPEG/PDF) |
| ambiguous name | use more of the name, or edit the markdown; the error lists the candidates |

---

## Development

```
src/main.rs       CLI, TUI loop, non-interactive runs
src/config.rs     config load, CSV/TSV seeding, init, import
src/model.rs      cohorts, students, roll numbers, date formatting
src/fuzzy.rs      fzf-style filter + name resolution (with tests)
src/app.rs        selection state, counts, key handling
src/ui.rs         ratatui rendering
src/generate.rs   LaTeX data files, PDF build, markdown
templates/        attendance_report.tex, build.sh, make-absentees.sh
scripts/          check-deps.sh (make doctor)
examples/         sample seed
```

```sh
make test    # seeding, fuzzy matching, dates, LaTeX escaping
make lint    # clippy, warnings denied
cargo run -- --config /tmp/test.toml --date 2026-12-08 --dry-run
```

### Co-authored commits

Every commit — by a human or by any agent — must be co-authored by both
accounts, `abhi-vmlinuz` and `darwinXNU`. A `commit-msg` hook enforces this by
appending any missing trailer:

```sh
git config core.hooksPath .githooks   # once per clone
```

`AGENTS.md` carries the full rule for agents. Verify before pushing:

```sh
git log -1 --format=%B | grep -i '^Co-authored-by:'
```
