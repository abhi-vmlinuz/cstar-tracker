use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::model::{Cohort, Programme, Student};

pub const APP_DIR: &str = "cstar-tracker";

const TEMPLATE_TEX: &str = include_str!("../templates/attendance_report.tex");
const BUILD_SH: &str = include_str!("../templates/build.sh");
const ABSENTEES_SH: &str = include_str!("../templates/make-absentees.sh");

#[derive(Debug, Clone)]
pub struct Config {
    pub workspace: PathBuf,
    pub attendance_dir: PathBuf,
    pub template_dir: PathBuf,
    pub students: PathBuf,
    pub batch: String,
    pub semester: String,
    pub college: String,
    pub department: String,
    pub logo_left: String,
    pub logo_right: String,
    pub cohorts: [Cohort; 2],
}

#[derive(Deserialize)]
struct RawConfig {
    workspace: PathBuf,
    #[serde(default)]
    students: Option<PathBuf>,
    #[serde(default)]
    attendance_dir: Option<PathBuf>,
    #[serde(default)]
    template_dir: Option<PathBuf>,
    #[serde(default = "default_batch")]
    batch: String,
    #[serde(default = "default_semester")]
    semester: String,
    #[serde(default = "default_college")]
    college: String,
    #[serde(default = "default_department")]
    department: String,
    #[serde(default = "default_logo_left")]
    logo_left: String,
    #[serde(default = "default_logo_right")]
    logo_right: String,
    cohorts: Vec<RawCohort>,
}

#[derive(Deserialize)]
struct RawCohort {
    key: String,
    label: String,
    prefix: String,
}

fn default_batch() -> String {
    "2026".into()
}

fn default_semester() -> String {
    "II".into()
}

fn default_college() -> String {
    "Rajagiri College of Social Sciences (Autonomous)".into()
}

fn default_department() -> String {
    "Department of Computer Science".into()
}

fn default_logo_left() -> String {
    "../../Assets/RCSS_crn.png".into()
}

fn default_logo_right() -> String {
    "../../Assets/CSTAR_LOGO_NO_BG.png".into()
}

pub fn default_config_path() -> PathBuf {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DIR).join("config.toml")
}

pub fn load(path: &Path) -> Result<Config, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e} (run `cstar-tracker init`)", path.display()))?;
    let raw: RawConfig =
        toml::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))?;

    if raw.cohorts.len() != 2 {
        return Err(format!(
            "{}: the report layout draws exactly two cohorts, found {}",
            path.display(),
            raw.cohorts.len()
        ));
    }

    let mut cohorts: [Cohort; 2] = [
        Cohort {
            key: String::new(),
            label: String::new(),
            prefix: String::new(),
        },
        Cohort {
            key: String::new(),
            label: String::new(),
            prefix: String::new(),
        },
    ];
    for (slot, raw_cohort) in raw.cohorts.into_iter().enumerate() {
        let cohort = Cohort {
            key: raw_cohort.key.trim().to_string(),
            label: raw_cohort.label.trim().to_string(),
            prefix: raw_cohort.prefix.trim().to_string(),
        };
        cohort
            .validate()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        cohorts[slot] = cohort;
    }
    if cohorts[0].key.eq_ignore_ascii_case(&cohorts[1].key) {
        return Err(format!(
            "{}: cohort keys must differ (both are {:?})",
            path.display(),
            cohorts[0].key
        ));
    }

    let config_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let workspace = resolve(&expand_tilde(raw.workspace), config_dir);
    let students = resolve(
        &expand_tilde(raw.students.unwrap_or_else(|| "students.csv".into())),
        config_dir,
    );
    let template_dir = resolve(
        &expand_tilde(
            raw.template_dir
                .unwrap_or_else(|| "Templates/AttendanceReport".into()),
        ),
        &workspace,
    );
    let attendance_dir = resolve(
        &expand_tilde(raw.attendance_dir.unwrap_or_else(|| "Attendance".into())),
        &workspace,
    );

    if !template_dir.join("attendance_report.tex").is_file() {
        return Err(format!(
            "{}: no attendance_report.tex (run `cstar-tracker init` with this workspace)",
            template_dir.display()
        ));
    }
    if !students.is_file() {
        return Err(format!(
            "{}: student seed file not found (see `cstar-tracker import`)",
            students.display()
        ));
    }

    Ok(Config {
        workspace,
        attendance_dir,
        template_dir,
        students,
        batch: raw.batch.trim().to_string(),
        semester: raw.semester.trim().to_string(),
        college: raw.college.trim().to_string(),
        department: raw.department.trim().to_string(),
        logo_left: raw.logo_left.trim().to_string(),
        logo_right: raw.logo_right.trim().to_string(),
        cohorts,
    })
}

fn expand_tilde(path: PathBuf) -> PathBuf {
    if let Ok(rest) = path.strip_prefix("~") {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    path
}

fn resolve(path: &Path, base: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

// ---------------------------------------------------------------- students

pub fn load_students(config: &Config) -> Result<Vec<Student>, String> {
    parse_students(&config.students, &config.cohorts)
}

/// Parse a seed CSV with a `programme,name` header. Row order per programme
/// determines the generated roll numbers.
pub fn parse_students(path: &Path, cohorts: &[Cohort; 2]) -> Result<Vec<Student>, String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .delimiter(seed_delimiter(path))
        .from_path(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;

    let headers = reader
        .headers()
        .map_err(|e| format!("{}: {e}", path.display()))?
        .clone();
    let programme_column = find_column(&headers, &["programme", "program", "cohort"])
        .ok_or_else(|| format!("{}: missing `programme` column", path.display()))?;
    let name_column = find_column(&headers, &["name", "student", "student name"])
        .ok_or_else(|| format!("{}: missing `name` column", path.display()))?;

    let mut students = Vec::new();
    let mut numbers = [0usize; 2];
    let mut seen = HashSet::new();

    for (row, record) in reader.records().enumerate() {
        let record = record.map_err(|e| format!("{} row {}: {e}", path.display(), row + 2))?;
        let programme = record.get(programme_column).unwrap_or("").trim();
        let name = record.get(name_column).unwrap_or("").trim();
        if programme.is_empty() && name.is_empty() {
            continue;
        }
        if name.is_empty() {
            return Err(format!(
                "{} row {}: empty student name",
                path.display(),
                row + 2
            ));
        }
        let slot = cohorts
            .iter()
            .position(|cohort| {
                cohort.key.eq_ignore_ascii_case(programme)
                    || cohort.label.eq_ignore_ascii_case(programme)
            })
            .ok_or_else(|| {
                let keys: Vec<&str> = cohorts.iter().map(|c| c.key.as_str()).collect();
                format!(
                    "{} row {}: unknown programme {:?} (expected {})",
                    path.display(),
                    row + 2,
                    programme,
                    keys.join(" / ")
                )
            })?;

        if !seen.insert((slot, name.to_uppercase())) {
            return Err(format!(
                "{} row {}: duplicate student {:?}",
                path.display(),
                row + 2,
                name
            ));
        }

        numbers[slot] += 1;
        students.push(Student {
            name: name.to_string(),
            programme: Programme::from_slot(slot),
            number: numbers[slot],
            prefix: cohorts[slot].prefix.clone(),
        });
    }

    for (slot, cohort) in cohorts.iter().enumerate() {
        if numbers[slot] == 0 {
            return Err(format!(
                "{}: no students for programme {:?}",
                path.display(),
                cohort.key
            ));
        }
    }

    Ok(students)
}

/// TSV files use tabs; everything else is treated as comma-separated.
fn seed_delimiter(path: &Path) -> u8 {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case("tsv") => b'\t',
        _ => b',',
    }
}

fn find_column(headers: &csv::StringRecord, names: &[&str]) -> Option<usize> {
    headers.iter().position(|header| {
        let header = header.trim_start_matches('\u{feff}').trim();
        names.iter().any(|name| header.eq_ignore_ascii_case(name))
    })
}

// ------------------------------------------------------------------- init

pub struct InitOptions {
    pub config_path: PathBuf,
    pub workspace: PathBuf,
    pub from_csv: Option<PathBuf>,
    pub force: bool,
}

pub fn init(options: &InitOptions) -> Result<Vec<String>, String> {
    if options.config_path.exists() && !options.force {
        return Err(format!(
            "{} already exists (use --force to overwrite)",
            options.config_path.display()
        ));
    }

    let workspace = fs::canonicalize(&options.workspace).map_err(|e| {
        format!(
            "workspace {} does not exist: {e}",
            options.workspace.display()
        )
    })?;

    let config_dir = options
        .config_path
        .parent()
        .ok_or("config path has no parent directory")?
        .to_path_buf();
    fs::create_dir_all(&config_dir)
        .map_err(|e| format!("cannot create {}: {e}", config_dir.display()))?;

    let cohorts = default_cohorts();
    let students_path = config_dir.join("students.csv");

    if let Some(source) = &options.from_csv {
        // Validate before writing anything, then store a normalised CSV so a
        // TSV or CRLF source does not leave a seed the loader cannot read.
        let parsed = parse_students(source, &cohorts)?;
        write_seed(&students_path, &parsed, &cohorts)?;
    } else if !students_path.exists() {
        fs::write(&students_path, "programme,name\n")
            .map_err(|e| format!("cannot write {}: {e}", students_path.display()))?;
    }

    let template_dir = workspace.join("Templates/AttendanceReport");
    let mut messages = Vec::new();
    install_templates(&template_dir)?;
    messages.push(format!("template: {}", template_dir.display()));

    let attendance_dir = workspace.join("Attendance");
    fs::create_dir_all(&attendance_dir)
        .map_err(|e| format!("cannot create {}: {e}", attendance_dir.display()))?;

    let config_text = render_config(&workspace, &cohorts);
    fs::write(&options.config_path, config_text)
        .map_err(|e| format!("cannot write {}: {e}", options.config_path.display()))?;
    messages.push(format!("config:   {}", options.config_path.display()));
    messages.push(format!("students: {}", students_path.display()));
    messages.push(format!("output:   {}", attendance_dir.display()));
    Ok(messages)
}

fn default_cohorts() -> [Cohort; 2] {
    [
        Cohort {
            key: "mca".into(),
            label: "MCA".into(),
            prefix: "MCA".into(),
        },
        Cohort {
            key: "msc".into(),
            label: "MSc".into(),
            prefix: "MSC".into(),
        },
    ]
}

fn install_templates(template_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(template_dir.join("data"))
        .map_err(|e| format!("cannot create {}: {e}", template_dir.display()))?;

    write_if_missing(
        &template_dir.join("attendance_report.tex"),
        TEMPLATE_TEX,
        false,
    )?;
    write_if_missing(&template_dir.join("build.sh"), BUILD_SH, true)?;
    write_if_missing(&template_dir.join("make-absentees.sh"), ABSENTEES_SH, true)?;
    Ok(())
}

fn write_if_missing(path: &Path, content: &str, executable: bool) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    fs::write(path, content).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    if executable {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = fs::metadata(path)
                .map_err(|e| format!("cannot stat {}: {e}", path.display()))?
                .permissions();
            permissions.set_mode(0o755);
            fs::set_permissions(path, permissions)
                .map_err(|e| format!("cannot chmod {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

fn render_config(workspace: &Path, cohorts: &[Cohort; 2]) -> String {
    format!(
        "# cstar-tracker configuration
#
# workspace:   root folder that owns the reports. Not the install directory and
#              not this config's folder. attendance_dir/template_dir hang off it.
# students:    seed with one header row and two columns (programme,name),
#              relative to this config file.
# attendance_dir / template_dir: relative to the workspace.
# logo_left / logo_right: relative to template_dir, because LaTeX runs there.
#              Use \"\" or a missing file to omit a logo; the build still works.
#
# The layout draws exactly two cohorts, one PDF each, in this order.

workspace = {workspace:?}
students = \"students.csv\"
attendance_dir = \"Attendance\"
template_dir = \"Templates/AttendanceReport\"
batch = \"2026\"
semester = \"II\"
college = \"Rajagiri College of Social Sciences (Autonomous)\"
department = \"Department of Computer Science\"
logo_left = \"../../Assets/RCSS_crn.png\"
logo_right = \"../../Assets/CSTAR_LOGO_NO_BG.png\"

[[cohorts]]
key = {key0:?}
label = {label0:?}
prefix = {prefix0:?}

[[cohorts]]
key = {key1:?}
label = {label1:?}
prefix = {prefix1:?}
",
        workspace = workspace,
        key0 = cohorts[0].key,
        label0 = cohorts[0].label,
        prefix0 = cohorts[0].prefix,
        key1 = cohorts[1].key,
        label1 = cohorts[1].label,
        prefix1 = cohorts[1].prefix,
    )
}

// ----------------------------------------------------------------- import

pub fn import(config_path: &Path, source: &Path) -> Result<usize, String> {
    let config = load(config_path)?;
    let students = parse_students(source, &config.cohorts)?;
    write_seed(&config.students, &students, &config.cohorts)?;
    Ok(students.len())
}

/// Serialise the validated list back to a canonical CSV. The destination is
/// only touched after parsing succeeded.
fn write_seed(path: &Path, students: &[Student], cohorts: &[Cohort; 2]) -> Result<(), String> {
    let mut writer =
        csv::Writer::from_path(path).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    writer
        .write_record(["programme", "name"])
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    for student in students {
        writer
            .write_record([
                cohorts[student.programme.slot()].key.as_str(),
                student.name.as_str(),
            ])
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    writer
        .flush()
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn cohorts() -> [Cohort; 2] {
        default_cohorts()
    }

    fn temp_csv(name: &str, body: &str) -> PathBuf {
        let path = env::temp_dir().join(name);
        let mut file = fs::File::create(&path).unwrap();
        file.write_all(body.as_bytes()).unwrap();
        path
    }

    #[test]
    fn csv_rows_assign_rolls_in_order() {
        let path = temp_csv(
            "cstar_seed_ok.csv",
            "programme,name\nMCA,ABHISHEK A\nMCA,ABHISHEK VINCENT\nMSc,AALIYA A SALIM\n",
        );
        let students = parse_students(&path, &cohorts()).unwrap();
        assert_eq!(students[0].roll(), "MCA001");
        assert_eq!(students[1].roll(), "MCA002");
        assert_eq!(students[2].roll(), "MSC001");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unknown_programme_is_rejected() {
        let path = temp_csv("cstar_seed_bad.csv", "programme,name\nBSc,Someone\n");
        let error = parse_students(&path, &cohorts()).unwrap_err();
        assert!(error.contains("unknown programme"), "{error}");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn duplicates_are_rejected() {
        let path = temp_csv(
            "cstar_seed_dup.csv",
            "programme,name\nMCA,A\nMCA,A\nMSc,B\n",
        );
        let error = parse_students(&path, &cohorts()).unwrap_err();
        assert!(error.contains("duplicate"), "{error}");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_cohort_is_rejected() {
        let path = temp_csv("cstar_seed_empty.csv", "programme,name\nMCA,A\n");
        let error = parse_students(&path, &cohorts()).unwrap_err();
        assert!(error.contains("no students"), "{error}");
        let _ = fs::remove_file(path);
    }
}
