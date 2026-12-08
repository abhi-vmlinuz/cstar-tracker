use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::fuzzy;
use crate::model::{Cohort, Student};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Continue,
    Save,
    Quit,
}

#[derive(Debug, Clone)]
pub struct CohortCount {
    pub label: String,
    pub total: usize,
    pub absent: usize,
}

#[derive(Debug)]
pub struct Counts {
    pub total: usize,
    pub cohorts: [CohortCount; 2],
}

impl Counts {
    pub fn absent_total(&self) -> usize {
        self.cohorts.iter().map(|cohort| cohort.absent).sum()
    }

    pub fn present(&self) -> usize {
        self.total - self.absent_total()
    }
}

pub struct App {
    pub students: Vec<Student>,
    pub absent: Vec<bool>,
    pub cohorts: [Cohort; 2],
    pub query: String,
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub message: String,
    pub message_is_error: bool,
}

impl App {
    pub fn new(students: Vec<Student>, cohorts: [Cohort; 2]) -> Self {
        let mut app = Self {
            absent: vec![false; students.len()],
            students,
            cohorts,
            query: String::new(),
            filtered: Vec::new(),
            selected: 0,
            message: String::new(),
            message_is_error: false,
        };
        app.refilter();
        app
    }

    pub fn refilter(&mut self) {
        let query = self.query.trim();
        if query.is_empty() {
            self.filtered = (0..self.students.len()).collect();
        } else {
            let mut scored: Vec<(i64, usize)> = self
                .students
                .iter()
                .enumerate()
                .filter_map(|(index, student)| {
                    fuzzy::filter_score(query, student).map(|score| (score, index))
                })
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            self.filtered = scored.into_iter().map(|(_, index)| index).collect();
        }

        if self.filtered.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len() - 1;
        }
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts {
            total: self.students.len(),
            cohorts: std::array::from_fn(|slot| CohortCount {
                label: self.cohorts[slot].label.clone(),
                total: 0,
                absent: 0,
            }),
        };
        for (index, student) in self.students.iter().enumerate() {
            let slot = student.programme.slot();
            counts.cohorts[slot].total += 1;
            if self.absent[index] {
                counts.cohorts[slot].absent += 1;
            }
        }
        counts
    }

    pub fn current(&self) -> Option<usize> {
        self.filtered.get(self.selected).copied()
    }

    pub fn set_absent(&mut self, index: usize, absent: bool) {
        if let Some(slot) = self.absent.get_mut(index) {
            *slot = absent;
        }
    }

    fn toggle_current(&mut self) {
        let Some(index) = self.current() else {
            return;
        };
        self.absent[index] = !self.absent[index];
        let student = &self.students[index];
        let state = if self.absent[index] { "ABSENT" } else { "present" };
        self.message = format!("{} {} marked {}", student.roll(), student.name, state);
        self.message_is_error = false;
    }

    fn move_by(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            return;
        }
        let last = self.filtered.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize);
        self.selected = next as usize;
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('s') => Action::Save,
                KeyCode::Char('c') => Action::Quit,
                KeyCode::Char('u') => {
                    self.query.clear();
                    self.refilter();
                    Action::Continue
                }
                _ => Action::Continue,
            };
        }

        match key.code {
            KeyCode::Esc => {
                if self.query.is_empty() {
                    return Action::Quit;
                }
                self.query.clear();
                self.refilter();
            }
            KeyCode::Enter => self.toggle_current(),
            KeyCode::Backspace => {
                self.query.pop();
                self.refilter();
            }
            KeyCode::Up => self.move_by(-1),
            KeyCode::Down | KeyCode::Tab => self.move_by(1),
            KeyCode::BackTab => self.move_by(-1),
            KeyCode::PageUp => self.move_by(-10),
            KeyCode::PageDown => self.move_by(10),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.filtered.len().saturating_sub(1),
            KeyCode::Char(c) if !c.is_control() => {
                self.query.push(c);
                self.refilter();
            }
            _ => {}
        }
        Action::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Programme;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn cohorts() -> [Cohort; 2] {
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

    fn student(name: &str, programme: Programme, number: usize, prefix: &str) -> Student {
        Student {
            name: name.into(),
            programme,
            number,
            prefix: prefix.into(),
        }
    }

    fn app() -> App {
        App::new(
            vec![
                student("ATHUL JOHNSON", Programme::First, 18, "MCA"),
                student("ISHIMWE DIEME", Programme::First, 24, "MCA"),
                student("SIDHARTH S", Programme::Second, 27, "MSC"),
            ],
            cohorts(),
        )
    }

    #[test]
    fn starts_with_everyone_present() {
        let app = app();
        assert_eq!(app.counts().absent_total(), 0);
        assert_eq!(app.filtered.len(), 3);
    }

    #[test]
    fn typing_filters_and_enter_toggles() {
        let mut app = app();
        for c in "dieme".chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
        assert_eq!(app.filtered.len(), 1);
        assert_eq!(app.handle_key(key(KeyCode::Enter)), Action::Continue);
        assert!(app.absent[app.current().unwrap()]);
        assert_eq!(app.counts().cohorts[0].absent, 1);
        assert_eq!(app.counts().cohorts[1].absent, 0);
    }

    #[test]
    fn escape_clears_query_before_quitting() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('a')));
        assert_eq!(app.handle_key(key(KeyCode::Esc)), Action::Continue);
        assert!(app.query.is_empty());
        assert_eq!(app.handle_key(key(KeyCode::Esc)), Action::Quit);
    }

    #[test]
    fn ctrl_s_saves() {
        let mut app = app();
        let ctrl_s = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert_eq!(app.handle_key(ctrl_s), Action::Save);
    }
}
