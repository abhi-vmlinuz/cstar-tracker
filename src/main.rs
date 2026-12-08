mod app;
mod config;
mod fuzzy;
mod generate;
mod model;
mod ui;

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
use model::Settings;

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
}

struct RunArgs {
    config: PathBuf,
    date: NaiveDate,
    absent: Vec<String>,
    absent_file: Option<PathBuf>,
    dry_run: bool,
}

struct InitArgs {
    config: PathBuf,
    workspace: Option<PathBuf>,
    from_csv: Option<PathBuf>,
    force: bool,
}

struct ImportArgs {
    config: PathBuf,
    source: PathBuf,
}

fn run() -> Result<(), String> {
    let Some(command) = parse_args()? else {
        return Ok(());
    };

    match command {
        Command::Init(args) => {
            let workspace = match args.workspace {
                Some(path) => path,
                None => std::env::current_dir()
                    .map_err(|e| format!("cannot read current directory: {e}"))?,
            };
            let messages = config::init(&InitOptions {
                config_path: args.config,
                workspace,
                from_csv: args.from_csv,
                force: args.force,
            })?;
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
    let mut args = std::env::args().skip(1);
    let Some(first) = args.next() else {
        return Ok(Some(Command::Run(default_run_args())));
    };

    match first.as_str() {
        "-h" | "--help" | "help" => {
            print_help();
            Ok(None)
        }
        "init" => parse_init(args).map(Some),
        "import" => parse_import(args).map(Some),
        _ => parse_run(std::iter::once(first).chain(args)).map(Some),
    }
}

fn default_run_args() -> RunArgs {
    RunArgs {
        config: config::default_config_path(),
        date: Local::now().date_naive(),
        absent: Vec::new(),
        absent_file: None,
        dry_run: false,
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
    let mut iter = iter;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => config = PathBuf::from(iter.next().ok_or("--config needs a value")?),
            "--workspace" => {
                workspace = Some(PathBuf::from(
                    iter.next().ok_or("--workspace needs a value")?,
                ))
            }
            "--from-csv" | "--from-tsv" => {
                from_csv = Some(PathBuf::from(
                    iter.next().ok_or("--from-csv needs a value")?,
                ))
            }
            "--force" => force = true,
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    Ok(Command::Init(InitArgs {
        config,
        workspace,
        from_csv,
        force,
    }))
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

fn run_tui(app: App, config: &Config, settings: &Settings) -> Result<Option<Summary>, String> {
    install_panic_hook();
    enable_raw_mode().map_err(|e| format!("cannot enable raw mode: {e}"))?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)
        .map_err(|e| format!("cannot enter alternate screen: {e}"))?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal =
        Terminal::new(backend).map_err(|e| format!("cannot open terminal: {e}"))?;

    let mut app = app;
    let result = event_loop(&mut terminal, &mut app, config, settings);

    let _ = disable_raw_mode();
    let _ = execute!(terminal.backend_mut(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();
    result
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

INIT OPTIONS
  --workspace DIR      directory that will hold the template + outputs
  --from-csv FILE      copy and validate a seed file while initialising
  --config FILE        where to write the config (default: above)
  --force              overwrite an existing config

IMPORT
  FILE                 CSV/TSV with `programme,name` columns; row order per
                       programme sets the roll numbers (MCA001, MCA002, ...)

  -h, --help           this text"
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
}
