# Installing cstar-tracker

This guide takes a fresh machine to a working setup: dependencies, the binary,
a workspace, and the student list. For daily use and the config reference, see
[README.md](README.md).

## 1. Requirements

cstar-tracker is a Rust binary that drives `pdflatex` and two bash scripts, so a
machine needs:

| Need | Why |
|---|---|
| Rust (`cargo`, `rustc`) | to build the binary |
| `make` and `install` | Makefile targets |
| TeX Live with `pdflatex` | renders the report PDFs |
| bash, coreutils, findutils, gawk, sed, grep, sort | the build and absentee scripts |

Only the binary, TeX Live, bash and the usual core utilities are needed at
runtime. Rust is needed only on the machine that builds it.

### Check what is missing

```sh
bash scripts/check-deps.sh          # runtime: pdflatex, shell tools, LaTeX packages
bash scripts/check-deps.sh --build  # also: cargo, rustc, make, install
```

or `make doctor`. It prints `ok` or `MISSING` per dependency and exits non-zero
if anything is missing. The runtime check also looks for these TeX files:
`article.cls`, `geometry.sty`, `graphicx.sty`, `xcolor.sty`, `colortbl.sty`,
`array.sty`, `tabularx.sty`, `tikz.sty`, `tgtermes.sty`, `tgheros.sty`.

### Install the packages

| Need | Fedora | Debian / Ubuntu | Arch |
|---|---|---|---|
| Rust | `sudo dnf install rust cargo` | `sudo apt install cargo rustc` | `sudo pacman -S rustup` |
| TeX | `sudo dnf install texlive-scheme-basic texlive-collection-latexextra texlive-pgf texlive-tex-gyre` | `sudo apt install texlive-latex-base texlive-latex-recommended texlive-latex-extra texlive-pictures texlive-fonts-recommended texlive-fonts-extra` | `sudo pacman -S texlive-basic texlive-latex texlive-latexrecommended texlive-latexextra texlive-pictures texlive-fontsextra` |
| Shell tools | preinstalled | `sudo apt install bash coreutils findutils gawk sed` | preinstalled |

Only Fedora has been tested end to end; the other columns are the usual
package names.

#### Void Linux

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

This works on both the glibc and musl variants of Void.

If `check-deps.sh` reports a missing `.sty`, find the package that owns it:

```sh
tlmgr search --file geometry.sty --global     # what TeX Live calls it
xbps-query -o "$(kpsewhich geometry.sty)"     # which xbps package installed it
```

On other distros ask the package manager:

```sh
dnf provides '*/geometry.sty'
apt-file search geometry.sty
pacman -F geometry.sty
```

## 2. Build and install the binary

```sh
git clone git@github.com:abhi-vmlinuz/cstar-tracker.git
cd cstar-tracker
make doctor
make build
sudo make install-only             # /usr/local/bin/cstar-tracker
```

User-local install, no root:

```sh
make install PREFIX=$HOME/.local    # builds, then copies to ~/.local/bin
```

`install` builds then copies; `install-only` copies an existing binary. Under
`sudo`, use `install-only` so Cargo never writes into `target/` as root.
`PREFIX` is absolute (`/usr/local` by default), so `sudo` does not redirect it to
root's home. For the user-local install, make sure `$HOME/.local/bin` is on your
`PATH`.

Verify:

```sh
cstar-tracker --version
command -v cstar-tracker
```

### Shell completions

`install-only` (or `make install-completions` on its own) also installs bash
and fish completions under the same `PREFIX`:

| Shell | Installed file |
|---|---|
| bash | `<prefix>/share/bash-completion/completions/cstar-tracker` |
| fish | `<prefix>/share/fish/vendor_completions.d/cstar-tracker.fish` |

With `PREFIX=$HOME/.local` both land in `~/.local/share/...`, which
bash-completion and fish read by default. With the default `/usr/local`,
bash-completion may not scan that directory; if completions do not appear, add
this to `~/.bashrc`:

```sh
source /usr/local/share/bash-completion/completions/cstar-tracker
```

To install without make:

```sh
cp completions/cstar-tracker.bash ~/.local/share/bash-completion/completions/cstar-tracker
cp completions/cstar-tracker.fish ~/.config/fish/completions/cstar-tracker.fish
```

The completions cover `init`, `import`, `edit` and the run options.

## 3. Create the workspace

The workspace is the folder that owns the template and the generated reports.
Use the department repository root, for CSTAR `~/CSTAR`, so reports are
versioned next to everything else. It is not the install directory and not the
config directory.

```sh
mkdir -p ~/CSTAR
cd ~/CSTAR
# or: git clone <department repo> ~/CSTAR && cd ~/CSTAR
```

## 4. Initialise the workspace

In a terminal, with no flags, `init` asks for each value. Press Enter to keep
the default in brackets:

```
$ cstar-tracker init
Workspace directory [/home/you/CSTAR]:
College [Rajagiri College of Social Sciences (Autonomous)]:
Department [Department of Computer Science]:
Batch [2026]:
Semester [II]:
Cohort 1 key [mca]:  Cohort 1 label [MCA]:  Cohort 1 roll prefix [MCA]:
Cohort 2 key [msc]:  Cohort 2 label [MSc]:  Cohort 2 roll prefix [MSC]:
Students CSV/TSV (Enter to skip):
```

Any flag skips the questions, which is what scripts and CI want:

```sh
cstar-tracker init --workspace .
```

This writes:

| Path | Purpose |
|---|---|
| `~/.config/cstar-tracker/config.toml` | what to read and where to write |
| `~/.config/cstar-tracker/students.csv` | the student seed (header only at first) |
| `<workspace>/Templates/AttendanceReport/` | LaTeX layout, `build.sh`, `make-absentees.sh`, `data/` |
| `<workspace>/Attendance/` | output folder, created if missing |

Options:

- `--config FILE` puts the config somewhere else, for example one config per
  department. Pass the same `--config` to later commands.
- `--workspace DIR` targets a directory other than the current one.
- `--from-csv FILE` (or `--from-tsv`) imports the student list in the same step.
- `--college TEXT`, `--department TEXT`, `--batch TEXT`, `--semester TEXT`
  set the header text and term instead of the defaults.
- `--cohort KEY:LABEL:PREFIX` sets one cohort and must be given exactly twice,
  for example `--cohort mca:MCA:MCA --cohort msc:MSc:MSC`.
- `--force` overwrites an existing config; `--force-templates` overwrites
  installed template files.

When the wizard imports a CSV, it validates it against the cohorts you just
chose, not the built-in defaults. A bad CSV aborts before anything is written.

`init` keeps local edits: it never overwrites template files without
`--force-templates`, and an existing `students.csv` is kept unless you pass
`--from-csv`.

## 5. Import the student list

This is the step that turns a spreadsheet export into the seed the tool reads.

### The file format

One header row and at least two columns:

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

- Header matching and programme matching are case-insensitive.
- Extra columns are ignored, so a full spreadsheet export still imports.
- A `.tsv` extension selects tab-separated parsing. Every other extension is
  treated as CSV. Google Sheets and Excel can export either.
- Each programme value must match a cohort `key` or `label` from the config
  (`mca` / `MCA`, `msc` / `MSc` by default).

### Ways to import

At init, on a fresh workspace:

```sh
cd ~/CSTAR
cstar-tracker init --workspace . --from-csv ~/Downloads/students.csv
```

After the workspace exists, which replaces the seed in place:

```sh
cstar-tracker import ~/Downloads/students.csv
# imported 87 students from /home/you/Downloads/students.csv into the configured seed
```

`import` accepts `--config FILE` when you use a non-default config.

Or edit the list in a TUI:

```sh
cstar-tracker edit
```

`/` searches, ↑/↓ move, Enter edits a name, Tab moves a student to the other
cohort, `a` adds, `d` deletes, `J`/`K` reorder (which renumbers the rolls), `u`
undoes and Ctrl+S saves. Each save keeps the previous seed as
`students.csv.bak`.

Or edit the seed by hand:

```sh
$EDITOR ~/.config/cstar-tracker/config.toml
$EDITOR ~/.config/cstar-tracker/students.csv
```

`import` rewrites the seed in canonical form (`programme,name` with the cohort
keys), so extra columns and comments in the source file are dropped.

### What import checks

`import` parses and validates the whole file first and only then replaces the
seed, so a bad file never destroys a good list. Every problem is reported in
one pass, each with its row number, and then nothing is imported:

```
error: /home/you/students.csv has 3 problems, nothing was imported:
  row 12: unknown programme "BSc" (expected mca / msc)
  row 27: duplicate student "ABHISHEK A" (first seen in row 5)
  row 41: empty student name
```

It reports:

- a missing `programme` or `name` header,
- an empty student name,
- an unknown programme (only the configured cohorts are accepted),
- a duplicate name within a programme,
- a programme with zero students.

Blank rows are skipped.

### Roll numbers come from row order

Each cohort's roll number is the row position plus the cohort `prefix`: the
first MCA row is `MCA001`, the second `MCA002`, and the first MSc row is
`MSC001`. The seed has two columns because the roll is derived, never stored.

Consequence: inserting a student in the middle renumbers everyone after them.
Append new students at the end once roll numbers have been published. To
reorder deliberately, sort the CSV before importing.

If your cohorts are not `mca`/`msc`, note that `init --from-csv` validates
against the built-in default cohorts. In that case run `init` without
`--from-csv`, edit the `[[cohorts]]` blocks in the config, then run
`cstar-tracker import`.

### Check the import

```sh
cstar-tracker --dry-run
```

It prints the date, the per-cohort totals and the absent count, and writes
nothing:

```
14 December 2026 (Monday)
Batch 2026 · Semester II · dry run, nothing written

MCA: 0 absent / 60
MSc: 0 absent / 27

total absent: 0 of 87
```

A header-only seed fails here on purpose (`no students for programme ...`), so
you never generate an empty report.

## 6. Adjust the config

`~/.config/cstar-tracker/config.toml` controls what is printed and where the
reports go. The fields to check for a new department:

```toml
workspace = "/home/you/CSTAR"
college = "Rajagiri College of Social Sciences (Autonomous)"
department = "Department of Computer Science"
batch = "2026"
semester = "II"

[[cohorts]]
key = "mca"
label = "MCA"
prefix = "MCA"
```

The wizard already fills these in; edit the file when they change. The
[config reference](README.md#config-reference) covers every field. The layout
draws exactly two cohorts, and their `prefix` values must produce different PDF
names.

### Logos (optional)

Logos are relative to `template_dir` (LaTeX runs there), so the default
`../../Assets/RCSS_crn.png` means `<workspace>/Assets/RCSS_crn.png`. If a logo
path is empty or the file does not exist, that logo is omitted and the header
text stays centred; the build does not fail. `pdflatex` accepts PNG, JPEG and
PDF, not SVG.

## 7. First attendance run

```sh
cstar-tracker
```

Everyone starts present. Type to fuzzy-search, `Enter` toggles absent,
`Ctrl+S` saves and generates, `Esc` clears the search, `Esc` again quits.

For a day that already has a markdown list:

```sh
cstar-tracker --date 2026-12-08 --absent-file Attendance/12-08-2026.md
cstar-tracker --absent "Siddharth,Ann maria"
cstar-tracker --dry-run --absent-file Attendance/12-08-2026.md
```

Outputs land in `<workspace>/Attendance/`:

```
Attendance/12-08-2026-MCA.pdf
Attendance/12-08-2026-MSC.pdf
Attendance/12-08-2026-absentees.md
```

A non-interactive run refuses to overwrite an existing report for the same
date. Pass `--force` to regenerate it.

## 8. Upgrading and uninstalling

```sh
cd cstar-tracker
git pull
make build
sudo make install-only
```

Upgrading the binary does not upgrade an installed template. To refresh the
embedded template files, back up `config.toml` first, because `--force`
rewrites it as well as allowing the template update:

```sh
cp ~/.config/cstar-tracker/config.toml ~/.config/cstar-tracker/config.toml.bak
cstar-tracker init --workspace ~/CSTAR --force --force-templates
# re-apply any local config edits
```

`init --force` keeps an existing `students.csv` unless `--from-csv` is passed,
so the student list is not lost.

Uninstall the binary and the completions (use the same `PREFIX` you
installed with):

```sh
sudo make uninstall
```

The config, workspace templates and reports are left alone. Remove
`~/.config/cstar-tracker/` and the workspace by hand if you want them gone.

## Troubleshooting

| Symptom | Cause |
|---|---|
| `cstar-tracker: command not found` | the install prefix is not on `PATH` |
| `cannot read ...config.toml` | run `cstar-tracker init` or pass `--config` |
| `no attendance_report.tex` | `template_dir` is wrong or `init` was never run for this workspace |
| `no students for programme` | seed is header-only or a cohort has no rows |
| `unknown programme "..."` | the CSV programme value matches no cohort `key` or `label` |
| `duplicate student "..."` | the same name appears twice in one programme |
| `cohort prefixes ... produce the same report file name` | give the two cohorts distinct `prefix` values |
| `... is not a directory` | `workspace` or `attendance_dir` points at a file |
| `... already exists (pass --force to overwrite)` | a report for that date is already generated |
| build fails with `File ... not found` | a logo path is wrong; set it to `""` to rule that out |
| build fails with `File ... .sty not found` | a TeX package is missing; run `make doctor` |
| logo not showing | path is relative to `template_dir`, not the workspace; check the extension |
| ambiguous name | use more of the name, or edit the markdown; the error lists the candidates |
