use std::collections::HashMap;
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
    validate_cohorts(&cohorts).map_err(|e| format!("{}: {e}", path.display()))?;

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
    if attendance_dir.exists() && !attendance_dir.is_dir() {
        return Err(format!(
            "{}: attendance_dir exists but is not a directory",
            attendance_dir.display()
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
    // (cohort slot, uppercased name) -> 1-based row number where it first appeared
    let mut seen: HashMap<(usize, String), usize> = HashMap::new();
    // Every problem in the file, so one fix-and-rerun cycle is enough.
    let mut problems: Vec<String> = Vec::new();

    for (row, record) in reader.records().enumerate() {
        let row = row + 2; // 1-based, plus the header line
        let record = record.map_err(|e| format!("{} row {row}: {e}", path.display()))?;
        let programme = record.get(programme_column).unwrap_or("").trim();
        let name = record.get(name_column).unwrap_or("").trim();
        if programme.is_empty() && name.is_empty() {
            continue;
        }
        if name.is_empty() {
            problems.push(format!("row {row}: empty student name"));
            continue;
        }
        let Some(slot) = cohorts.iter().position(|cohort| {
            cohort.key.eq_ignore_ascii_case(programme)
                || cohort.label.eq_ignore_ascii_case(programme)
        }) else {
            let keys: Vec<&str> = cohorts.iter().map(|c| c.key.as_str()).collect();
            problems.push(format!(
                "row {row}: unknown programme {programme:?} (expected {})",
                keys.join(" / ")
            ));
            continue;
        };

        if let Some(first) = seen.insert((slot, name.to_uppercase()), row) {
            problems.push(format!(
                "row {row}: duplicate student {name:?} (first seen in row {first})"
            ));
            continue;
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
            problems.push(format!(
                "no students for programme {:?} (add rows with programme {})",
                cohort.key, cohort.key
            ));
        }
    }

    if !problems.is_empty() {
        return Err(format!(
            "{} has {} problem{}, nothing was imported:\n{}",
            path.display(),
            problems.len(),
            if problems.len() == 1 { "" } else { "s" },
            problems
                .iter()
                .map(|problem| format!("  {problem}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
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
    pub force_templates: bool,
    /// Report header text and term. `None` uses the built-in defaults.
    pub branding: Option<Branding>,
    /// The two cohorts, in report order. `None` uses the built-in defaults.
    pub cohorts: Option<[Cohort; 2]>,
}

pub fn init(options: &InitOptions) -> Result<Vec<String>, String> {
    if options.config_path.is_dir() {
        return Err(format!(
            "{} is a directory, not a config file",
            options.config_path.display()
        ));
    }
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
    if !workspace.is_dir() {
        return Err(format!(
            "workspace {} is not a directory",
            workspace.display()
        ));
    }

    let cohorts = options.cohorts.clone().unwrap_or_else(default_cohorts);
    validate_cohorts(&cohorts)?;
    // Validate the seed before touching the filesystem, so a bad file leaves
    // no half-initialised config directory behind.
    let imported = match &options.from_csv {
        Some(source) => Some(parse_students(source, &cohorts)?),
        None => None,
    };
    let branding = options.branding.clone().unwrap_or_else(default_branding);

    let config_dir = options
        .config_path
        .parent()
        .ok_or("config path has no parent directory")?
        .to_path_buf();
    fs::create_dir_all(&config_dir)
        .map_err(|e| format!("cannot create {}: {e}", config_dir.display()))?;

    let students_path = config_dir.join("students.csv");
    let students_note = match &imported {
        Some(parsed) => {
            write_seed(&students_path, parsed, &cohorts)?;
            format!(
                "students: {} ({} imported)",
                students_path.display(),
                parsed.len()
            )
        }
        None if students_path.exists() => {
            format!("students: {} (kept existing)", students_path.display())
        }
        None => {
            write_atomic(&students_path, b"programme,name\n")?;
            format!(
                "students: {} (empty seed - add students or run import)",
                students_path.display()
            )
        }
    };

    let template_dir = workspace.join("Templates/AttendanceReport");
    let template_note = install_templates(&template_dir, options.force_templates)?;

    let attendance_dir = workspace.join("Attendance");
    fs::create_dir_all(&attendance_dir)
        .map_err(|e| format!("cannot create {}: {e}", attendance_dir.display()))?;

    let config_text = render_config(&workspace, &cohorts, &branding);
    write_atomic(&options.config_path, config_text.as_bytes())?;

    Ok(vec![
        format!("config:   {}", options.config_path.display()),
        students_note,
        template_note,
        format!("output:   {}", attendance_dir.display()),
    ])
}

/// Header text and term shown on the report. Values are printed verbatim.
#[derive(Debug, Clone)]
pub struct Branding {
    pub batch: String,
    pub semester: String,
    pub college: String,
    pub department: String,
}

/// Each cohort must be well formed, and the two must be distinguishable by
/// key and by PDF file name.
pub fn validate_cohorts(cohorts: &[Cohort; 2]) -> Result<(), String> {
    for cohort in cohorts {
        cohort.validate()?;
    }
    if cohorts[0].key.eq_ignore_ascii_case(&cohorts[1].key) {
        return Err(format!(
            "cohort keys must differ (both are {:?})",
            cohorts[0].key
        ));
    }
    if cohorts[0].file_token() == cohorts[1].file_token() {
        return Err(format!(
            "cohort prefixes {:?} and {:?} produce the same report file name {:?}",
            cohorts[0].prefix,
            cohorts[1].prefix,
            cohorts[0].file_token()
        ));
    }
    Ok(())
}

pub fn default_branding() -> Branding {
    Branding {
        batch: default_batch(),
        semester: default_semester(),
        college: default_college(),
        department: default_department(),
    }
}

pub fn default_cohorts() -> [Cohort; 2] {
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

fn install_templates(template_dir: &Path, force: bool) -> Result<String, String> {
    fs::create_dir_all(template_dir.join("data"))
        .map_err(|e| format!("cannot create {}: {e}", template_dir.display()))?;

    let files = [
        ("attendance_report.tex", TEMPLATE_TEX, false),
        ("build.sh", BUILD_SH, true),
        ("make-absentees.sh", ABSENTEES_SH, true),
    ];
    let mut written = 0;
    let mut kept = 0;
    for (name, content, executable) in files {
        let path = template_dir.join(name);
        if path.exists() && !force {
            kept += 1;
            continue;
        }
        write_atomic(&path, content.as_bytes())?;
        if executable {
            set_executable(&path)?;
        }
        written += 1;
    }

    let hint = if kept > 0 && !force {
        " (pass --force-templates to upgrade)"
    } else {
        ""
    };
    Ok(format!(
        "template: {} ({written} written, {kept} kept){hint}",
        template_dir.display()
    ))
}

fn set_executable(path: &Path) -> Result<(), String> {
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
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Write through a sibling temp file and rename, so an interrupted run never
/// leaves a truncated config or seed behind.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let temp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&temp, bytes).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        format!("cannot write {}: {e}", path.display())
    })
}

fn render_config(workspace: &Path, cohorts: &[Cohort; 2], branding: &Branding) -> String {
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
batch = {batch:?}
semester = {semester:?}
college = {college:?}
department = {department:?}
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
        batch = branding.batch,
        semester = branding.semester,
        college = branding.college,
        department = branding.department,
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

// ---------------------------------------------------------------- editing

/// Validate an edited list, keep a `.bak` copy of the seed, then replace it
/// atomically. Returns the backup path when one was written.
pub fn save_students(config: &Config, students: &[Student]) -> Result<Option<PathBuf>, String> {
    validate_students(students, &config.cohorts)?;
    let backup = if config.students.is_file() {
        let path = backup_path(&config.students);
        fs::copy(&config.students, &path)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Some(path)
    } else {
        None
    };
    write_seed(&config.students, students, &config.cohorts)?;
    Ok(backup)
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    PathBuf::from(name)
}

/// The in-memory counterpart of `parse_students`: same rules, without a file.
pub fn validate_students(students: &[Student], cohorts: &[Cohort; 2]) -> Result<(), String> {
    let mut problems = Vec::new();
    if students.is_empty() {
        problems.push("the student list is empty".to_string());
    }
    let mut seen: HashMap<(usize, String), usize> = HashMap::new();
    let mut numbers = [0usize; 2];
    for (index, student) in students.iter().enumerate() {
        let name = student.name.trim();
        if name.is_empty() {
            problems.push(format!("row {}: empty student name", index + 1));
            continue;
        }
        let slot = student.programme.slot();
        numbers[slot] += 1;
        if let Some(first) = seen.insert((slot, name.to_uppercase()), index + 1) {
            problems.push(format!(
                "row {}: duplicate student {name:?} (first seen in row {first})",
                index + 1
            ));
        }
    }
    for (slot, cohort) in cohorts.iter().enumerate() {
        if numbers[slot] == 0 {
            problems.push(format!("no students for programme {:?}", cohort.key));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// Serialise the validated list back to a canonical CSV. The destination is
/// only touched after parsing succeeded.
fn write_seed(path: &Path, students: &[Student], cohorts: &[Cohort; 2]) -> Result<(), String> {
    let mut buffer = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut buffer);
        writer
            .write_record(["programme", "name"])
            .map_err(|e| format!("cannot encode seed for {}: {e}", path.display()))?;
        for student in students {
            writer
                .write_record([
                    cohorts[student.programme.slot()].key.as_str(),
                    student.name.as_str(),
                ])
                .map_err(|e| format!("cannot encode seed for {}: {e}", path.display()))?;
        }
        writer
            .flush()
            .map_err(|e| format!("cannot encode seed for {}: {e}", path.display()))?;
    }
    write_atomic(path, &buffer)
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
    fn every_seed_problem_is_reported_at_once() {
        let path = temp_csv(
            "cstar_seed_many.csv",
            "programme,name\nBSc,Someone\nMCA,A\nMCA,A\nMCA,\n",
        );
        let error = parse_students(&path, &cohorts()).unwrap_err();
        assert!(error.contains("4 problems"), "{error}");
        assert!(
            error.contains("row 2: unknown programme \"BSc\""),
            "{error}"
        );
        assert!(
            error.contains("row 4: duplicate student \"A\" (first seen in row 3)"),
            "{error}"
        );
        assert!(error.contains("row 5: empty student name"), "{error}");
        assert!(
            error.contains("no students for programme \"msc\""),
            "{error}"
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn missing_cohort_is_rejected() {
        let path = temp_csv("cstar_seed_empty.csv", "programme,name\nMCA,A\n");
        let error = parse_students(&path, &cohorts()).unwrap_err();
        assert!(error.contains("no students"), "{error}");
        let _ = fs::remove_file(path);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("cstar_{}_{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn init_options(workspace: &Path, config: &Path) -> InitOptions {
        InitOptions {
            config_path: config.to_path_buf(),
            workspace: workspace.to_path_buf(),
            from_csv: None,
            force: false,
            force_templates: false,
            branding: None,
            cohorts: None,
        }
    }

    #[test]
    fn init_rejects_a_malformed_cohort_before_writing() {
        let dir = temp_dir("init_bad_cohort");
        let workspace = dir.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        let config_path = dir.join("config/config.toml");

        let mut options = init_options(&workspace, &config_path);
        options.cohorts = Some([
            Cohort {
                key: "bad key".into(),
                label: "Bad".into(),
                prefix: "BAD".into(),
            },
            Cohort {
                key: "good".into(),
                label: "Good".into(),
                prefix: "GOOD".into(),
            },
        ]);
        let error = init(&options).unwrap_err();
        assert!(error.contains("must be letters, digits"), "{error}");
        assert!(!config_path.exists());
        assert!(!dir.join("config/students.csv").exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn init_writes_the_chosen_profile() {
        let dir = temp_dir("init_profile");
        let workspace = dir.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        let config_path = dir.join("config/config.toml");

        let mut options = init_options(&workspace, &config_path);
        options.branding = Some(Branding {
            batch: "2027".into(),
            semester: "I".into(),
            college: "Test College".into(),
            department: "Department of Tests".into(),
        });
        options.cohorts = Some([
            Cohort {
                key: "ba".into(),
                label: "BA".into(),
                prefix: "BA".into(),
            },
            Cohort {
                key: "bsc".into(),
                label: "BSc".into(),
                prefix: "B.Sc".into(),
            },
        ]);
        init(&options).unwrap();

        let config = load(&config_path).unwrap();
        assert_eq!(config.batch, "2027");
        assert_eq!(config.semester, "I");
        assert_eq!(config.college, "Test College");
        assert_eq!(config.department, "Department of Tests");
        assert_eq!(config.cohorts[0].key, "ba");
        assert_eq!(config.cohorts[1].file_token(), "BSC");

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn init_creates_the_layout_and_protects_existing_files() {
        let dir = temp_dir("init_layout");
        let workspace = dir.join("workspace");
        fs::create_dir_all(&workspace).unwrap();
        let config = dir.join("config/config.toml");

        init(&init_options(&workspace, &config)).unwrap();
        assert!(config.is_file());
        assert!(dir.join("config/students.csv").is_file());
        assert!(workspace
            .join("Templates/AttendanceReport/attendance_report.tex")
            .is_file());
        assert!(workspace
            .join("Templates/AttendanceReport/build.sh")
            .is_file());
        assert!(workspace.join("Attendance").is_dir());

        // Second run refuses unless forced.
        let error = init(&init_options(&workspace, &config)).unwrap_err();
        assert!(error.contains("already exists"), "{error}");

        // Forced run rewrites the config but keeps local template edits.
        let template = workspace.join("Templates/AttendanceReport/attendance_report.tex");
        fs::write(&template, "local edit").unwrap();
        let mut forced = init_options(&workspace, &config);
        forced.force = true;
        init(&forced).unwrap();
        assert_eq!(fs::read_to_string(&template).unwrap(), "local edit");

        let mut upgrade = init_options(&workspace, &config);
        upgrade.force = true;
        upgrade.force_templates = true;
        init(&upgrade).unwrap();
        assert_ne!(fs::read_to_string(&template).unwrap(), "local edit");

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn init_rejects_a_file_as_workspace() {
        let dir = temp_dir("init_file_ws");
        let file = dir.join("not-a-dir");
        fs::write(&file, "x").unwrap();
        let error = init(&init_options(&file, &dir.join("config.toml"))).unwrap_err();
        assert!(error.contains("not a directory"), "{error}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn init_validates_the_seed_before_writing() {
        let dir = temp_dir("init_bad_seed");
        let source = temp_csv("cstar_init_bad.csv", "programme,name\nBSc,Someone\n");
        let mut options = init_options(&dir, &dir.join("config.toml"));
        options.from_csv = Some(source.clone());

        let error = init(&options).unwrap_err();
        assert!(error.contains("unknown programme"), "{error}");
        assert!(!dir.join("config.toml").exists());
        assert!(!dir.join("students.csv").exists());

        let _ = fs::remove_file(source);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_report_tokens_are_rejected() {
        let dir = temp_dir("dup_tokens");
        let template = dir.join("Templates/AttendanceReport");
        fs::create_dir_all(&template).unwrap();
        fs::write(template.join("attendance_report.tex"), "x").unwrap();
        fs::write(dir.join("students.csv"), "programme,name\n").unwrap();
        let config = dir.join("config.toml");
        fs::write(
            &config,
            format!(
                "workspace = {dir:?}\n\
                 [[cohorts]]\nkey = \"mca\"\nlabel = \"MCA\"\nprefix = \"MCA\"\n\
                 [[cohorts]]\nkey = \"msc\"\nlabel = \"MSc\"\nprefix = \"M.C.A\"\n",
                dir = dir
            ),
        )
        .unwrap();

        let error = load(&config).unwrap_err();
        assert!(error.contains("same report file name"), "{error}");
        let _ = fs::remove_dir_all(dir);
    }
}
