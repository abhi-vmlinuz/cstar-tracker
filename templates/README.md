# Daily Attendance Report - LaTeX template

Reusable A4 attendance sheet for the Department of Computer Science,
Rajagiri College of Social Sciences. One page per programme.

## Files

```
attendance_report.tex   layout (header, summary, table, signatures)
data/mca.tex            MCA values + 63 students
data/msc.tex            MSc values + 30 students
build.sh                compiles the PDFs
make-absentees.sh       consolidated absentee list (markdown) for one day
```

Logos are pulled from `../../Assets/` (`RCSS_crn.png`, `CSTAR_LOGO_NO_BG.png`).

## Build

```bash
./build.sh        # both programmes -> attendance-mca.pdf, attendance-msc.pdf
./build.sh mca    # just MCA
```

or directly:

```bash
pdflatex -jobname=attendance-mca "\def\AttendanceProgram{mca}\input{attendance_report}"
pdflatex -jobname=attendance-mca "\def\AttendanceProgram{mca}\input{attendance_report}"
```

Run it twice: the page frame uses TikZ overlay marks that need a second pass.

## Updating values

Everything is in `data/<programme>.tex` - no layout code needs touching:

```latex
\AttendanceProgramme{MCA}          % shown as "Programme : MCA"
\AttendanceRollPrefix{MCA}         % roll numbers: MCA001, MCA002, ...
\AttendanceBatch{2026}
\AttendanceSemester{II}
\AttendanceDate{08 December 2026 (Tuesday)}
\AttendanceCourse{}                % blank line on the form if empty
\AttendanceFaculty{}
```

Students are listed in order; roll numbers are generated automatically
from the list position:

```latex
\AttendanceStudent{ABHINANDH V ANIL}{P}   % present
\AttendanceStudent{MEERA THOMAS}{A}       % absent
```

The summary box (enrolled / present / absent / rate) is calculated from
the list - never edit those numbers by hand.

## Adding another programme

Create `data/<name>.tex` with the same commands, then:

```bash
./build.sh <name>
```
