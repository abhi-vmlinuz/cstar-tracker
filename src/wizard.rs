//! Interactive setup: asks for the values `init` would otherwise default,
//! then hands the finished answers to `config::init`.
//!
//! Reads plain stdin lines, so it works in a terminal and with piped input.

use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use crate::config::{self, Branding, InitOptions};
use crate::model::Cohort;

pub struct Answers {
    pub workspace: PathBuf,
    pub branding: Branding,
    pub cohorts: [Cohort; 2],
    pub from_csv: Option<PathBuf>,
}

/// True when `init` was given no flags and can prompt a human.
pub fn should_prompt(interactive: bool, touched: bool) -> bool {
    interactive && !touched
}

pub fn stdin_is_terminal() -> bool {
    io::stdin().is_terminal()
}

/// Ask every question, then initialise.
pub fn run(options: &InitOptions) -> Result<Vec<String>, String> {
    let defaults = config::default_branding();
    let default_cohorts = config::default_cohorts();
    let mut input = Input::new();

    let workspace = input.path("Workspace directory", Some(options.workspace.clone()), true)?;
    let college = input.text("College", &defaults.college)?;
    let department = input.text("Department", &defaults.department)?;
    let batch = input.text("Batch", &defaults.batch)?;
    let semester = input.text("Semester", &defaults.semester)?;

    let mut cohorts = default_cohorts.clone();
    for slot in 0..2 {
        let default = &default_cohorts[slot];
        let key = input.text(&format!("Cohort {} key", slot + 1), &default.key)?;
        let label = input.text(&format!("Cohort {} label", slot + 1), &default.label)?;
        let prefix = input.text(&format!("Cohort {} roll prefix", slot + 1), &default.prefix)?;
        cohorts[slot] = Cohort { key, label, prefix };
    }
    config::validate_cohorts(&cohorts)?;

    let from_csv = input.optional_path("Students CSV/TSV (Enter to skip)")?;

    let answers = Answers {
        workspace,
        branding: Branding {
            batch,
            semester,
            college,
            department,
        },
        cohorts,
        from_csv,
    };
    init(
        &answers,
        &options.config_path,
        options.force,
        options.force_templates,
    )
}

/// Initialise from already-collected answers. The flags path uses this too.
pub fn init(
    answers: &Answers,
    config_path: &Path,
    force: bool,
    force_templates: bool,
) -> Result<Vec<String>, String> {
    config::init(&InitOptions {
        config_path: config_path.to_path_buf(),
        workspace: answers.workspace.clone(),
        from_csv: answers.from_csv.clone(),
        force,
        force_templates,
        branding: Some(answers.branding.clone()),
        cohorts: Some(answers.cohorts.clone()),
    })
}

struct Input {
    stdin: io::Stdin,
}

impl Input {
    fn new() -> Self {
        Input { stdin: io::stdin() }
    }

    fn line(&mut self, prompt: &str, default: &str) -> Result<String, String> {
        prompt_line(&mut self.stdin.lock(), &mut io::stdout(), prompt, default)
    }

    fn text(&mut self, prompt: &str, default: &str) -> Result<String, String> {
        loop {
            let answer = self.line(prompt, default)?;
            if !answer.is_empty() {
                return Ok(answer);
            }
            eprintln!("{prompt} cannot be empty");
        }
    }

    fn path(
        &mut self,
        prompt: &str,
        default: Option<PathBuf>,
        must_exist: bool,
    ) -> Result<PathBuf, String> {
        let fallback = default
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        loop {
            let answer = self.line(prompt, &fallback)?;
            if answer.is_empty() {
                eprintln!("{prompt} is required");
                continue;
            }
            let path = PathBuf::from(answer);
            if must_exist && !path.is_dir() {
                eprintln!("{} is not a directory", path.display());
                continue;
            }
            return Ok(path);
        }
    }

    fn optional_path(&mut self, prompt: &str) -> Result<Option<PathBuf>, String> {
        loop {
            let answer = self.line(prompt, "")?;
            if answer.is_empty() {
                return Ok(None);
            }
            let path = PathBuf::from(answer);
            if !path.is_file() {
                eprintln!("{} is not a file", path.display());
                continue;
            }
            return Ok(Some(path));
        }
    }
}

/// One prompt. Empty input keeps the default; end of input is an error.
fn prompt_line(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    prompt: &str,
    default: &str,
) -> Result<String, String> {
    if default.is_empty() {
        write!(writer, "{prompt}: ").map_err(|e| e.to_string())?;
    } else {
        write!(writer, "{prompt} [{default}]: ").map_err(|e| e.to_string())?;
    }
    writer.flush().map_err(|e| e.to_string())?;

    let mut answer = String::new();
    if reader.read_line(&mut answer).map_err(|e| e.to_string())? == 0 {
        return Err(format!(
            "no more input while asking {prompt:?} (run without flags in a terminal, or pass the flags)"
        ));
    }
    let answer = answer.trim();
    Ok(if answer.is_empty() {
        default.to_string()
    } else {
        answer.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn ask(input: &str, prompt: &str, default: &str) -> Result<String, String> {
        let mut reader = Cursor::new(input.as_bytes().to_vec());
        let mut writer = Vec::new();
        prompt_line(&mut reader, &mut writer, prompt, default)
    }

    #[test]
    fn empty_input_keeps_the_default() {
        assert_eq!(ask("\n", "Semester", "II").unwrap(), "II");
    }

    #[test]
    fn typed_input_wins_and_is_trimmed() {
        assert_eq!(ask("  III  \n", "Semester", "II").unwrap(), "III");
    }

    #[test]
    fn end_of_input_is_a_clear_error() {
        let error = ask("", "College", "Rajagiri").unwrap_err();
        assert!(error.contains("no more input"), "{error}");
        assert!(error.contains("College"), "{error}");
    }

    #[test]
    fn wizard_only_prompts_on_a_fresh_interactive_init() {
        assert!(should_prompt(true, false));
        assert!(!should_prompt(false, false));
        assert!(!should_prompt(true, true));
    }
}
