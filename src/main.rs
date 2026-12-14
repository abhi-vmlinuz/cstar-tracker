mod app;
mod config;
mod editor;
mod editor_ui;
mod fuzzy;
mod generate;
mod model;
mod ui;
mod wizard;

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDate};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use app::{Action, App};
use config::{Config, InitOptions};
use generate::Summary;
use model::{Cohort, Settings};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

enum Command {
    Run(RunArgs),
    Init(InitArgs),
    Import(ImportArgs),
    Edit(EditArgs),
}

struct RunArgs {
    config: PathBuf,
    date: NaiveDate,
    absent: Vec<String>,
    absent_file: Option<PathBuf>,
    dry_run: bool,
    force: bool,
}

struct InitArgs {
    config: PathBuf,
    workspace: Option<PathBuf>,
    from_csv: Option<PathBuf>,
    force: bool,
    force_templates: bool,
    branding: config::Branding,
    cohorts: Option<Box<[Cohort; 2]>>,
    /// Whether any flag was passed. No flags plus a terminal means the wizard.
    touched: bool,
}

struct ImportArgs {
    config: PathBuf,
    source: PathBuf,
}

struct EditArgs {
    config: PathBuf,
}

fn run() -> Result<(), String> {
    let Some(command) = parse_args()? else {
        return Ok(());
    };

    match command {
        Command::Init(mut args) => {
            let workspace = match args.workspace.take() {
                Some(path) => path,
                None => std::env::current_dir()
                    .map_err(|e| format!("cannot read current directory: {e}"))?,
            };
            let messages = if wizard::should_prompt(wizard::stdin_is_terminal(), args.touched) {
                wizard::run(&InitOptions {
                    config_path: args.config,
                    workspace,
                    from_csv: args.from_csv,
                    force: args.force,
                    force_templates: args.force_templates,
                    branding: None,
                    cohorts: None,
                })?
            } else {
                wizard::init(
                    &wizard::Answers {
                        workspace,
                        branding: args.branding,
                        cohorts: args
                            .cohorts
                            .map(|cohorts| *cohorts)
                            .unwrap_or_else(config::default_cohorts),
                        from_csv: args.from_csv,
                    },
                    &args.config,
                    args.force,
                    args.force_templates,
                )?
            };
            for message in messages {
                println!("{message}");
            }
            Ok(())
        }
        Command::Import(args) => {
            let count = config::import(&args.config, &args.source)?;
            println!(
                "imported {count} students from {} into the configured seed",
                args.source.display()
            );
            Ok(())
        }
        Command::Edit(args) => {
            let config = config::load(&args.config)?;
            let students = config::load_students(&config)?;
            run_editor(
                editor::Editor::new(students, config.cohorts.clone()),
                &config,
            )
        }
        Command::Run(args) => run_session(args),
    }
}

fn run_session(args: RunArgs) -> Result<(), String> {
    let config = config::load(&args.config)?;
    let students = config::load_students(&config)?;
    let settings = Settings {
        date: args.date,
        batch: config.batch.clone(),
        semester: config.semester.clone(),
        cohorts: config.cohorts.clone(),
    };
    let mut app = App::new(students, config.cohorts.clone());

    let non_interactive = args.absent_file.is_some() || !args.absent.is_empty();
    if non_interactive {
        let names = collect_names(&args, &config)?;
        for name in &names {
            match fuzzy::resolve(&app.students, name) {
                Ok(index) => {
                    app.set_absent(index, true);
                    let student = &app.students[index];
                    println!("marked absent: {} {}", student.roll(), student.name);
                }
                Err(fuzzy::ResolveError::Missing) => {
                    return Err(format!("no student matches \"{name}\""))
                }
                Err(fuzzy::ResolveError::Ambiguous(indices)) => {
                    let candidates: Vec<String> = indices
                        .iter()
                        .map(|&index| {
                            let student = &app.students[index];
                            format!("{} {}", student.roll(), student.name)
                        })
                        .collect();
                    return Err(format!(
                        "ambiguous name \"{name}\": {}",
                        candidates.join(" / ")
                    ));
                }
            }
        }
    }

    if args.dry_run {
        print_plan(&app, &settings);
        return Ok(());
    }

    if non_interactive && !args.force {
        let markdown = config
            .attendance_dir
            .join(format!("{}-absentees.md", settings.token()));
        if markdown.exists() {
            return Err(format!(
                "{} already exists (pass --force to overwrite)",
                markdown.display()
            ));
        }
    }

    let summary = if non_interactive {
        Some(generate::generate(
            &config,
            &settings,
            &app.students,
            &app.absent,
        )?)
    } else {
        run_tui(app, &config, &settings)?
    };

    if let Some(summary) = summary {
        print_summary(&summary);
    }
    Ok(())
}

fn parse_args() -> Result<Option<Command>, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().cloned().unwrap_or_default();

    match first.as_str() {
        "" => Ok(Some(Command::Run(default_run_args()))),
        "-h" | "--help" | "help" => {
            print_help();
            Ok(None)
        }
        "-V" | "--version" | "version" => {
            println!("cstar-tracker {}", env!("CARGO_PKG_VERSION"));
            Ok(None)
        }
        "init" => {
            if wants_help(&args[1..]) {
                print_help();
                return Ok(None);
            }
            parse_init(args[1..].iter().cloned()).map(Some)
        }
        "import" => {
            if wants_help(&args[1..]) {
                print_help();
                return Ok(None);
            }
            parse_import(args[1..].iter().cloned()).map(Some)
        }
        "edit" => {
            if wants_help(&args[1..]) {
                print_help();
                return Ok(None);
            }
            parse_edit(args[1..].iter().cloned()).map(Some)
        }
        _ => parse_run(args.into_iter()).map(Some),
    }
}

fn wants_help(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "-h" || arg == "--help")
}

fn default_run_args() -> RunArgs {
    RunArgs {
        config: config::default_config_path(),
        date: Local::now().date_naive(),
        absent: Vec::new(),
        absent_file: None,
        dry_run: false,
        force: false,
    }
}

fn parse_run(iter: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut args = default_run_args();
    let mut iter = iter;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => args.config = PathBuf::from(iter.next().ok_or("--config needs a value")?),
            "--date" => {
                let value = iter.next().ok_or("--date needs a value")?;
                args.date = parse_date(&value)?;
            }
            "--absent" => {
                let value = iter.next().ok_or("--absent needs a value")?;
                args.absent.extend(
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|name| !name.is_empty())
                        .map(str::to_string),
                );
            }
            "--absent-file" => {
                args.absent_file = Some(PathBuf::from(
                    iter.next().ok_or("--absent-file needs a value")?,
                ))
            }
            "--dry-run" => args.dry_run = true,
            "--force" => args.force = true,
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    Ok(Command::Run(args))
}

fn parse_init(iter: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut config = config::default_config_path();
    let mut workspace = None;
    let mut from_csv = None;
    let mut force = false;
    let mut force_templates = false;
    let mut branding = config::default_branding();
    let mut cohort_specs: Vec<String> = Vec::new();
    let mut touched = false;
    let mut iter = iter;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => {
                config = PathBuf::from(iter.next().ok_or("--config needs a value")?);
                touched = true;
            }
            "--workspace" => {
                workspace = Some(PathBuf::from(
                    iter.next().ok_or("--workspace needs a value")?,
                ));
                touched = true;
            }
            "--from-csv" | "--from-tsv" => {
                from_csv = Some(PathBuf::from(
                    iter.next().ok_or("--from-csv needs a value")?,
                ));
                touched = true;
            }
            "--college" => {
                branding.college = iter.next().ok_or("--college needs a value")?;
                touched = true;
            }
            "--department" => {
                branding.department = iter.next().ok_or("--department needs a value")?;
                touched = true;
            }
            "--batch" => {
                branding.batch = iter.next().ok_or("--batch needs a value")?;
                touched = true;
            }
            "--semester" => {
                branding.semester = iter.next().ok_or("--semester needs a value")?;
                touched = true;
            }
            "--cohort" => {
                cohort_specs.push(
                    iter.next()
                        .ok_or("--cohort needs a value like mca:MCA:MCA")?,
                );
                touched = true;
            }
            "--force" => {
                force = true;
                touched = true;
            }
            "--force-templates" => {
                force_templates = true;
                touched = true;
            }
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }

    let cohorts = if cohort_specs.is_empty() {
        None
    } else {
        if cohort_specs.len() != 2 {
            return Err(format!(
                "--cohort must be given exactly twice (one per cohort), got {}",
                cohort_specs.len()
            ));
        }
        let cohorts = [parse_cohort(&cohort_specs[0])?, parse_cohort(&cohort_specs[1])?];
        config::validate_cohorts(&cohorts)?;
        Some(Box::new(cohorts))
    };

    Ok(Command::Init(InitArgs {
        config,
        workspace,
        from_csv,
        force,
        force_templates,
        branding,
        cohorts,
        touched,
    }))
}

/// `KEY:LABEL:PREFIX`, for example `mca:MCA:MCA`.
fn parse_cohort(spec: &str) -> Result<Cohort, String> {
    let mut parts = spec.splitn(3, ':');
    let key = parts.next().unwrap_or("").trim();
    let label = parts.next().unwrap_or("").trim();
    let prefix = parts.next().unwrap_or("").trim();
    if key.is_empty() || label.is_empty() || prefix.is_empty() {
        return Err(format!(
            "invalid --cohort {spec:?}, expected KEY:LABEL:PREFIX (for example mca:MCA:MCA)"
        ));
    }
    let cohort = Cohort {
        key: key.into(),
        label: label.into(),
        prefix: prefix.into(),
    };
    cohort.validate()?;
    Ok(cohort)
}

fn parse_import(iter: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut config = config::default_config_path();
    let mut source = None;
    let mut iter = iter;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => config = PathBuf::from(iter.next().ok_or("--config needs a value")?),
            value if !value.starts_with('-') && source.is_none() => {
                source = Some(PathBuf::from(value))
            }
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    let source = source.ok_or("import needs a seed file: cstar-tracker import students.csv")?;
    Ok(Command::Import(ImportArgs { config, source }))
}

fn parse_edit(iter: impl Iterator<Item = String>) -> Result<Command, String> {
    let mut config = config::default_config_path();
    let mut iter = iter;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => config = PathBuf::from(iter.next().ok_or("--config needs a value")?),
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    Ok(Command::Edit(EditArgs { config }))
}

fn parse_date(value: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(value, "%m-%d-%Y"))
        .map_err(|_| format!("invalid date \"{value}\", expected YYYY-MM-DD"))
}

fn collect_names(args: &RunArgs, config: &Config) -> Result<Vec<String>, String> {
    let mut names = args.absent.clone();
    if let Some(path) = &args.absent_file {
        let resolved = if path.exists() {
            path.clone()
        } else {
            config.workspace.join(path)
        };
        let content = fs::read_to_string(&resolved)
            .map_err(|e| format!("cannot read {}: {e}", resolved.display()))?;
        names.extend(parse_absent_file(&content));
    }
    Ok(names)
}

fn parse_absent_file(content: &str) -> Vec<String> {
    content
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line
                .strip_prefix("- ")
                .or_else(|| line.strip_prefix("* "))?;
            let name = rest.trim();
            if name.is_empty() {
                None
            } else {
                Some(name.to_string())
            }
        })
        .collect()
}

fn print_plan(app: &App, settings: &Settings) {
    let counts = app.counts();
    println!("\n{}", settings.display_date());
    println!(
        "Batch {} · Semester {} · dry run, nothing written\n",
        settings.batch, settings.semester
    );
    for (slot, cohort) in counts.cohorts.iter().enumerate() {
        println!("{}: {} absent / {}", cohort.label, cohort.absent, cohort.total);
        for (index, student) in app.students.iter().enumerate() {
            if student.programme.slot() == slot && app.absent[index] {
                println!("  {} {}", student.roll(), student.name);
            }
        }
    }
    println!(
        "\ntotal absent: {} of {}",
        counts.absent_total(),
        counts.total
    );
}

fn print_summary(summary: &Summary) {
    println!("\n{}", summary.display_date);
    println!("  {}", summary.md.display());
    for cohort in &summary.cohorts {
        println!("  {}", cohort.pdf.display());
    }

    println!();
    for cohort in &summary.cohorts {
        println!("{}: {} absent / {}", cohort.label, cohort.absent.len(), cohort.total);
        for entry in &cohort.absent {
            println!("  {} {}", entry.roll, entry.name);
        }
    }
    println!("\ntotal absent: {}", summary.absent_total());
}

/// Restores the terminal on every exit path, including the early `?` returns
/// between entering raw mode and creating the `Terminal`.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(
            io::stdout(),
            LeaveAlternateScreen,
            crossterm::cursor::Show
        );
    }
}

fn run_tui(mut app: App, config: &Config, settings: &Settings) -> Result<Option<Summary>, String> {
    install_panic_hook();
    enable_raw_mode().map_err(|e| format!("cannot enable raw mode: {e}"))?;
    execute!(io::stdout(), EnterAlternateScreen)
        .map_err(|e| format!("cannot enter alternate screen: {e}"))?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal =
        Terminal::new(backend).map_err(|e| format!("cannot open terminal: {e}"))?;

    event_loop(&mut terminal, &mut app, config, settings)
}

fn run_editor(mut state: editor::Editor, config: &Config) -> Result<(), String> {
    install_panic_hook();
    enable_raw_mode().map_err(|e| format!("cannot enable raw mode: {e}"))?;
    execute!(io::stdout(), EnterAlternateScreen)
        .map_err(|e| format!("cannot enter alternate screen: {e}"))?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal =
        Terminal::new(backend).map_err(|e| format!("cannot open terminal: {e}"))?;

    loop {
        terminal
            .draw(|frame| editor_ui::draw(frame, &state))
            .map_err(|e| format!("draw failed: {e}"))?;

        if !event::poll(Duration::from_millis(250))
            .map_err(|e| format!("cannot read input: {e}"))?
        {
            continue;
        }
        let Event::Key(key) = event::read().map_err(|e| format!("cannot read input: {e}"))? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match state.handle_key(key) {
            editor::Action::Continue => {}
            editor::Action::Save => match config::save_students(config, &state.students) {
                Ok(backup) => state.mark_saved(backup.as_deref()),
                Err(error) => state.set_error(error),
            },
            editor::Action::Quit => break,
        }
    }
    Ok(())
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    config: &Config,
    settings: &Settings,
) -> Result<Option<Summary>, String> {
    let mut summary = None;
    loop {
        terminal
            .draw(|frame| ui::draw(frame, app, settings))
            .map_err(|e| format!("draw failed: {e}"))?;

        if !event::poll(Duration::from_millis(250))
            .map_err(|e| format!("cannot read input: {e}"))?
        {
            continue;
        }
        let Event::Key(key) = event::read().map_err(|e| format!("cannot read input: {e}"))? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        match app.handle_key(key) {
            Action::Continue => {}
            Action::Quit => break,
            Action::Save => {
                match generate::generate(config, settings, &app.students, &app.absent) {
                    Ok(done) => {
                        summary = Some(done);
                        break;
                    }
                    Err(error) => {
                        app.message = error;
                        app.message_is_error = true;
                    }
                }
            }
        }
    }
    Ok(summary)
}

fn install_panic_hook() {
    let original = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original(info);
    }));
}

fn print_help() {
    println!(
        "cstar-tracker - mark daily attendance, generate PDFs + absentee list

USAGE
  cstar-tracker [options]              interactive attendance (default)
  cstar-tracker init [options]         create config, seed CSV and templates
  cstar-tracker import FILE            load students from CSV/TSV into the seed
  cstar-tracker edit [--config FILE]    edit the seed in a full-screen editor

  With no options the TUI opens. Everyone starts present; type to
  fuzzy-search, Enter toggles absent, Ctrl+S saves and generates:
    <attendance_dir>/MM-DD-YYYY-<COHORT>.pdf   (one per cohort)
    <attendance_dir>/MM-DD-YYYY-absentees.md

RUN OPTIONS
  --config FILE        config file (default: ~/.config/cstar-tracker/config.toml)
  --date DATE          report date, YYYY-MM-DD (default: today)
  --absent-file FILE   read absentees from a markdown list, no TUI
  --absent \"A,B\"       mark these names absent, no TUI
  --dry-run            resolve the names and print the plan only
  --force              overwrite reports that already exist for that date
                       (non-interactive runs refuse by default)

INIT OPTIONS
  --workspace DIR      directory that will hold the template + outputs
  --from-csv FILE      copy and validate a seed file while initialising
  --config FILE        where to write the config (default: above)
  --college TEXT       header line (default: the built-in college)
  --department TEXT    header line (default: the built-in department)
  --batch TEXT         printed on the form (default: 2026)
  --semester TEXT      printed on the form (default: II)
  --cohort KEY:LABEL:PREFIX
                       one cohort, give it twice (default: mca:MCA:MCA and
                       msc:MSc:MSC)
  --force              overwrite an existing config
  --force-templates    overwrite existing LaTeX templates and build scripts

  With no flags in a terminal, init asks for each value instead (Enter keeps
  the default). Any flag skips the questions.

IMPORT
  FILE                 CSV/TSV with `programme,name` columns; row order per
                       programme sets the roll numbers (MCA001, MCA002, ...)

EDIT
  Opens the configured seed in a full-screen editor:
  / search, up/down move, Enter edit name, Tab change programme, a add,
  d delete, J/K reorder (renumbers rolls), u undo, Ctrl+S save (commits an
  open edit first; keeps a .bak copy), Esc quit.

  -h, --help           this text
  -V, --version        print the version"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_file_reads_bullets_only() {
        let content = "# Absentees\n\n## Group 1\n\n- Siddharth\n- Ann maria\n\nprose\n";
        assert_eq!(
            parse_absent_file(content),
            vec!["Siddharth".to_string(), "Ann maria".to_string()]
        );
    }

    #[test]
    fn dates_accept_both_orders() {
        let iso = parse_date("2026-12-08").unwrap();
        let us = parse_date("12-08-2026").unwrap();
        assert_eq!(iso, us);
        assert!(parse_date("08/12/2026").is_err());
    }

    #[test]
    fn run_args_accept_force() {
        let command = parse_run(["--force", "--dry-run"].into_iter().map(String::from)).unwrap();
        let Command::Run(args) = command else {
            panic!("expected a run command");
        };
        assert!(args.force);
        assert!(args.dry_run);
    }

    #[test]
    fn init_args_parse_profile_flags() {
        let command = parse_init(
            [
                "--college", "Test College", "--semester", "III", "--cohort", "ba:BA:BA",
                "--cohort", "bsc:BSc:B.Sc",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        let Command::Init(args) = command else {
            panic!("expected an init command");
        };
        assert_eq!(args.branding.college, "Test College");
        assert_eq!(args.branding.semester, "III");
        assert_eq!(args.cohorts.unwrap()[1].file_token(), "BSC");
        assert!(args.touched);
    }

    #[test]
    fn init_without_flags_is_untouched() {
        let command = parse_init(std::iter::empty()).unwrap();
        let Command::Init(args) = command else {
            panic!("expected an init command");
        };
        assert!(!args.touched);
        assert!(args.cohorts.is_none());
    }

    #[test]
    fn one_cohort_flag_is_rejected() {
        let error = match parse_init(["--cohort", "mca:MCA:MCA"].into_iter().map(String::from)) {
            Ok(_) => panic!("expected an error"),
            Err(error) => error,
        };
        assert!(error.contains("exactly twice"), "{error}");
    }

    #[test]
    fn init_args_accept_force_templates() {
        let command = parse_init(["--force", "--force-templates"].into_iter().map(String::from))
            .unwrap();
        let Command::Init(args) = command else {
            panic!("expected an init command");
        };
        assert!(args.force);
        assert!(args.force_templates);
    }
}
