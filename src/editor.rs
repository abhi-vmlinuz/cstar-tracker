//! Student editor state: browse, inline name editing, add, delete, reorder
//! and undo. Roll numbers are derived, so every mutation renumbers.

use std::path::Path;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::fuzzy;
use crate::model::{Cohort, Programme, Student};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Continue,
    Save,
    Quit,
}

#[derive(Debug)]
pub enum Mode {
    Browse,
    EditName(TextInput),
    Add { programme: Programme, name: TextInput },
    ConfirmDelete,
    ConfirmQuit,
}

/// A single-line text field with a char-index cursor, so multi-byte names
/// edit correctly.
#[derive(Debug, Default, Clone)]
pub struct TextInput {
    chars: Vec<char>,
    cursor: usize,
}

impl TextInput {
    pub fn new(text: &str) -> Self {
        let chars: Vec<char> = text.chars().collect();
        let cursor = chars.len();
        Self { chars, cursor }
    }

    pub fn value(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn before(&self) -> String {
        self.chars[..self.cursor].iter().collect()
    }

    pub fn at(&self) -> Option<char> {
        self.chars.get(self.cursor).copied()
    }

    pub fn after(&self) -> String {
        self.chars[self.cursor..].iter().collect()
    }

    pub fn insert(&mut self, c: char) {
        self.chars.insert(self.cursor, c);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.chars.remove(self.cursor);
        }
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        if self.cursor < self.chars.len() {
            self.cursor += 1;
        }
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.chars.len();
    }
}

pub struct Editor {
    pub students: Vec<Student>,
    pub cohorts: [Cohort; 2],
    /// Index into `filtered`, not into `students`.
    pub selected: usize,
    pub query: String,
    /// Student indices matching `query`, best match first.
    pub filtered: Vec<usize>,
    /// The search bar has the keyboard (entered with `/`).
    pub searching: bool,
    pub dirty: bool,
    pub message: String,
    pub message_is_error: bool,
    mode: Mode,
    undo: Vec<Vec<Student>>,
}

const UNDO_LIMIT: usize = 100;

impl Editor {
    pub fn new(students: Vec<Student>, cohorts: [Cohort; 2]) -> Self {
        let filtered = (0..students.len()).collect();
        Self {
            students,
            cohorts,
            selected: 0,
            query: String::new(),
            filtered,
            searching: false,
            dirty: false,
            message: String::new(),
            message_is_error: false,
            mode: Mode::Browse,
            undo: Vec::new(),
        }
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// The student index under the cursor, through the current filter.
    pub fn current(&self) -> Option<usize> {
        self.filtered.get(self.selected).copied()
    }

    /// Recompute the visible rows for `query`. With an empty query every
    /// student is visible, in seed order.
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
        self.clamp();
    }

    /// Refilter, then keep `index` selected when it is still visible.
    fn refilter_selecting(&mut self, index: Option<usize>) {
        self.refilter();
        if let Some(index) = index {
            if let Some(position) = self.filtered.iter().position(|&row| row == index) {
                self.selected = position;
            }
        }
    }

    pub fn mark_saved(&mut self, backup: Option<&Path>) {
        self.dirty = false;
        self.message_is_error = false;
        self.message = match backup {
            Some(path) => format!("saved · backup at {}", path.display()),
            None => "saved".to_string(),
        };
    }

    pub fn set_error(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.message_is_error = true;
    }

    fn snapshot(&mut self) {
        self.undo.push(self.students.clone());
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.students = previous;
            self.refilter();
            self.dirty = true;
            self.message = "undone".to_string();
            self.message_is_error = false;
        }
    }

    fn clamp(&mut self) {
        if self.filtered.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len() - 1;
        }
    }

    /// Recompute roll numbers in display order: the nth row of a programme is
    /// <prefix>00n. Roll numbers are never stored, so this is the only place
    /// they change.
    pub fn renumber(&mut self) {
        let mut numbers = [0usize; 2];
        for student in &mut self.students {
            let slot = student.programme.slot();
            numbers[slot] += 1;
            student.number = numbers[slot];
            student.prefix = self.cohorts[slot].prefix.clone();
        }
    }

    fn move_by(&mut self, delta: isize) {
        if self.filtered.is_empty() {
            return;
        }
        let last = self.filtered.len() - 1;
        let next = (self.selected as isize + delta).clamp(0, last as isize);
        self.selected = next as usize;
    }

    fn cycle_programme(&mut self, delta: isize) {
        let Some(index) = self.current() else { return };
        let slot = self.students[index].programme.slot();
        let next = (slot as isize + delta).rem_euclid(2) as usize;
        if next == slot {
            return;
        }
        self.snapshot();
        // Append to the target cohort so its existing roll numbers do not shift.
        let mut student = self.students.remove(index);
        student.programme = Programme::from_slot(next);
        let insert = self
            .students
            .iter()
            .rposition(|other| other.programme == student.programme)
            .map(|last| last + 1)
            .unwrap_or(self.students.len());
        self.students.insert(insert, student);
        self.renumber();
        self.refilter_selecting(Some(insert));
        self.dirty = true;
        self.message = format!("moved to {}", self.cohorts[next].label);
        self.message_is_error = false;
    }

    /// Swap the selected row with the next/previous row of the same programme,
    /// which is what changes its roll number without touching other rows.
    fn reorder(&mut self, delta: isize) {
        let Some(from) = self.current() else { return };
        let programme = self.students[from].programme;
        let target = if delta < 0 {
            (0..from).rev().find(|&index| self.students[index].programme == programme)
        } else {
            (from + 1..self.students.len()).find(|&index| self.students[index].programme == programme)
        };
        let Some(to) = target else { return };
        self.snapshot();
        self.students.swap(from, to);
        self.renumber();
        self.refilter_selecting(Some(to));
        self.dirty = true;
        self.message = "reordered".to_string();
        self.message_is_error = false;
    }

    fn duplicate(&self, slot: usize, name: &str, skip: Option<usize>) -> Option<usize> {
        let name = name.trim();
        self.students
            .iter()
            .enumerate()
            .find(|(index, student)| {
                Some(*index) != skip
                    && student.programme.slot() == slot
                    && student.name.eq_ignore_ascii_case(name)
            })
            .map(|(index, _)| index)
    }

    fn commit_name(&mut self, input: &TextInput) {
        let Some(index) = self.current() else { return };
        let name = input.value().trim().to_string();
        let slot = self.students[index].programme.slot();
        if name.is_empty() {
            self.set_error("name cannot be empty");
            return;
        }
        if let Some(first) = self.duplicate(slot, &name, Some(index)) {
            self.set_error(format!(
                "duplicate: {:?} is already {} {}",
                name,
                self.students[first].roll(),
                self.students[first].name
            ));
            return;
        }
        self.snapshot();
        self.students[index].name = name;
        self.dirty = true;
        self.mode = Mode::Browse;
        self.message_is_error = false;
        self.message = "name updated".to_string();
        self.refilter_selecting(Some(index));
    }

    fn commit_add(&mut self, programme: Programme, input: &TextInput) {
        let name = input.value().trim().to_string();
        let slot = programme.slot();
        if name.is_empty() {
            self.set_error("name cannot be empty");
            return;
        }
        if let Some(first) = self.duplicate(slot, &name, None) {
            self.set_error(format!(
                "duplicate: {:?} is already {} {}",
                name,
                self.students[first].roll(),
                self.students[first].name
            ));
            return;
        }
        self.snapshot();
        // Insert after the programme's last row so existing rolls are stable.
        let index = self
            .students
            .iter()
            .rposition(|student| student.programme == programme)
            .map(|last| last + 1)
            .unwrap_or(self.students.len());
        self.students.insert(
            index,
            Student {
                name,
                programme,
                number: 0,
                prefix: self.cohorts[slot].prefix.clone(),
            },
        );
        self.renumber();
        self.dirty = true;
        self.mode = Mode::Browse;
        self.message_is_error = false;
        self.message = "student added".to_string();
        self.query.clear();
        self.refilter_selecting(Some(index));
    }

    fn delete_current(&mut self) {
        let Some(index) = self.current() else {
            self.mode = Mode::Browse;
            return;
        };
        self.snapshot();
        let removed = self.students.remove(index);
        self.renumber();
        self.refilter();
        self.dirty = true;
        self.mode = Mode::Browse;
        self.message_is_error = false;
        self.message = format!("removed {}", removed.name);
    }

    /// Apply a buffer that is still open (name edit or new student), so a
    /// save shortcut never drops what was just typed.
    fn commit_open_editor(&mut self) {
        match &self.mode {
            Mode::EditName(input) => {
                let input = input.clone();
                self.commit_name(&input);
            }
            Mode::Add { programme, name } => {
                let programme = *programme;
                let name = name.clone();
                self.commit_add(programme, &name);
            }
            _ => {}
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('s') => {
                    self.commit_open_editor();
                    if matches!(self.mode, Mode::EditName(_) | Mode::Add { .. }) {
                        // The commit was rejected; keep editing instead of saving.
                        Action::Continue
                    } else {
                        Action::Save
                    }
                }
                KeyCode::Char('c') => Action::Quit,
                _ => Action::Continue,
            };
        }

        match &mut self.mode {
            Mode::Browse => {
                if self.searching {
                    self.handle_search(key)
                } else {
                    self.handle_browse(key)
                }
            }
            Mode::EditName(input) => {
                match key.code {
                    KeyCode::Enter => {
                        let input = input.clone();
                        self.commit_name(&input);
                    }
                    KeyCode::Esc => self.mode = Mode::Browse,
                    other => edit_text(input, other),
                }
                Action::Continue
            }
            Mode::Add { programme, name } => {
                match key.code {
                    KeyCode::Enter => {
                        let programme = *programme;
                        let name = name.clone();
                        self.commit_add(programme, &name);
                    }
                    KeyCode::Esc => self.mode = Mode::Browse,
                    KeyCode::Tab | KeyCode::BackTab => {
                        *programme = Programme::from_slot(1 - programme.slot());
                    }
                    other => edit_text(name, other),
                }
                Action::Continue
            }
            Mode::ConfirmDelete => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => self.delete_current(),
                    KeyCode::Char('n') | KeyCode::Esc => self.mode = Mode::Browse,
                    _ => {}
                }
                Action::Continue
            }
            Mode::ConfirmQuit => {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Enter => return Action::Quit,
                    KeyCode::Char('n') | KeyCode::Esc => self.mode = Mode::Browse,
                    _ => {}
                }
                Action::Continue
            }
        }
    }

    /// Keys while the search bar is active. Letters go to the query, so the
    /// single-letter commands are only bound in browse mode.
    fn handle_search(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => {
                self.query.clear();
                self.refilter();
                self.searching = false;
            }
            KeyCode::Enter => {
                if self.current().is_some() {
                    self.searching = false;
                    self.open_name_editor();
                } else {
                    self.message = "no student matches".to_string();
                    self.message_is_error = true;
                }
            }
            KeyCode::Up => self.move_by(-1),
            KeyCode::Down => self.move_by(1),
            KeyCode::PageUp => self.move_by(-10),
            KeyCode::PageDown => self.move_by(10),
            KeyCode::Backspace => {
                self.query.pop();
                self.refilter();
            }
            KeyCode::Char(c) if !c.is_control() => {
                self.query.push(c);
                self.refilter();
            }
            _ => {}
        }
        Action::Continue
    }

    fn open_name_editor(&mut self) {
        if let Some(index) = self.current() {
            let name = self.students[index].name.clone();
            self.mode = Mode::EditName(TextInput::new(&name));
        }
    }

    fn handle_browse(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.refilter();
                } else if self.dirty {
                    self.mode = Mode::ConfirmQuit;
                } else {
                    return Action::Quit;
                }
            }
            KeyCode::Up => self.move_by(-1),
            KeyCode::Down => self.move_by(1),
            KeyCode::PageUp => self.move_by(-10),
            KeyCode::PageDown => self.move_by(10),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.filtered.len().saturating_sub(1),
            KeyCode::Enter => self.open_name_editor(),
            KeyCode::Char('/') => self.searching = true,
            KeyCode::Tab => self.cycle_programme(1),
            KeyCode::BackTab => self.cycle_programme(-1),
            KeyCode::Backspace if !self.query.is_empty() => {
                self.query.pop();
                self.refilter();
            }
            KeyCode::Char('a') => {
                let programme = self
                    .current()
                    .map(|index| self.students[index].programme)
                    .unwrap_or(Programme::First);
                self.mode = Mode::Add {
                    programme,
                    name: TextInput::default(),
                };
            }
            KeyCode::Char('d') | KeyCode::Delete if self.current().is_some() => {
                self.mode = Mode::ConfirmDelete;
            }
            KeyCode::Char('J') => self.reorder(1),
            KeyCode::Char('K') => self.reorder(-1),
            KeyCode::Char('u') => self.undo(),
            _ => {}
        }
        Action::Continue
    }
}

fn edit_text(input: &mut TextInput, code: KeyCode) {
    match code {
        KeyCode::Backspace => input.backspace(),
        KeyCode::Left => input.left(),
        KeyCode::Right => input.right(),
        KeyCode::Home => input.home(),
        KeyCode::End => input.end(),
        KeyCode::Char(c) if !c.is_control() => input.insert(c),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn cohorts() -> [Cohort; 2] {
        [
            Cohort { key: "mca".into(), label: "MCA".into(), prefix: "MCA".into() },
            Cohort { key: "msc".into(), label: "MSc".into(), prefix: "MSC".into() },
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

    fn editor() -> Editor {
        Editor::new(
            vec![
                student("ANNA K", Programme::First, 1, "MCA"),
                student("BEN M", Programme::First, 2, "MCA"),
                student("CARA P", Programme::Second, 1, "MSC"),
            ],
            cohorts(),
        )
    }

    fn type_text(editor: &mut Editor, text: &str) {
        for c in text.chars() {
            editor.handle_key(key(KeyCode::Char(c)));
        }
    }

    #[test]
    fn text_input_moves_and_deletes_at_the_cursor() {
        let mut input = TextInput::new("abc");
        input.left();
        input.insert('X');
        assert_eq!(input.value(), "abXc");
        input.home();
        input.insert('>');
        input.backspace();
        assert_eq!(input.value(), "abXc");
        assert_eq!(input.at(), Some('a'));
        assert_eq!(input.after(), "abXc");
    }

    #[test]
    fn editing_a_name_keeps_the_roll() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Enter));
        type_text(&mut editor, "EDITED");
        editor.handle_key(key(KeyCode::Enter));
        assert_eq!(editor.students[0].name, "ANNA KEDITED");
        assert_eq!(editor.students[0].roll(), "MCA001");
        assert!(editor.dirty);
    }

    #[test]
    fn empty_name_is_rejected_and_stays_in_edit_mode() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Enter));
        for _ in 0..editor.students[0].name.chars().count() {
            editor.handle_key(key(KeyCode::Backspace));
        }
        editor.handle_key(key(KeyCode::Enter));
        assert!(editor.message_is_error);
        assert!(matches!(editor.mode(), Mode::EditName(_)));
        assert_eq!(editor.students[0].name, "ANNA K");
    }

    #[test]
    fn adding_inserts_after_the_programme_and_renumbers() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('a')));
        type_text(&mut editor, "NEW ONE");
        editor.handle_key(key(KeyCode::Enter));
        assert_eq!(editor.students[2].name, "NEW ONE");
        assert_eq!(editor.students[2].roll(), "MCA003");
        assert_eq!(editor.students[3].roll(), "MSC001");
    }

    #[test]
    fn duplicate_inside_a_programme_is_rejected() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('a')));
        type_text(&mut editor, "anna k");
        editor.handle_key(key(KeyCode::Enter));
        assert!(editor.message_is_error);
        assert!(matches!(editor.mode(), Mode::Add { .. }));
        assert_eq!(editor.students.len(), 3);
    }

    #[test]
    fn deleting_renumbers_the_cohort() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Down));
        editor.handle_key(key(KeyCode::Char('d')));
        editor.handle_key(key(KeyCode::Char('y')));
        assert_eq!(editor.students.len(), 2);
        assert_eq!(editor.students[0].roll(), "MCA001");
        assert!(editor.dirty);
    }

    #[test]
    fn reordering_swaps_rolls_within_the_programme_only() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('J')));
        assert_eq!(editor.students[0].name, "BEN M");
        assert_eq!(editor.students[0].roll(), "MCA001");
        assert_eq!(editor.students[1].name, "ANNA K");
        assert_eq!(editor.students[1].roll(), "MCA002");
        assert_eq!(editor.students[2].roll(), "MSC001");
    }

    #[test]
    fn changing_programme_moves_the_student_to_the_other_cohort() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Tab));
        // Appended after the MSc rows, so existing rolls do not shift.
        assert_eq!(editor.students[2].name, "ANNA K");
        assert_eq!(editor.students[2].programme, Programme::Second);
        assert_eq!(editor.students[2].roll(), "MSC002");
        assert_eq!(editor.students[0].roll(), "MCA001");
        assert_eq!(editor.students[1].roll(), "MSC001");
    }

    #[test]
    fn undo_restores_the_previous_list() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('d')));
        editor.handle_key(key(KeyCode::Char('y')));
        assert_eq!(editor.students.len(), 2);
        editor.handle_key(key(KeyCode::Char('u')));
        assert_eq!(editor.students.len(), 3);
    }

    #[test]
    fn quitting_with_unsaved_changes_asks_first() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('a')));
        type_text(&mut editor, "NEW");
        editor.handle_key(key(KeyCode::Enter));
        assert_eq!(editor.handle_key(key(KeyCode::Esc)), Action::Continue);
        assert!(matches!(editor.mode(), Mode::ConfirmQuit));
        assert_eq!(editor.handle_key(key(KeyCode::Char('y'))), Action::Quit);
    }

    #[test]
    fn ctrl_s_saves() {
        let mut editor = editor();
        let ctrl_s = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert_eq!(editor.handle_key(ctrl_s), Action::Save);
    }

    #[test]
    fn typing_filters_and_enter_edits_the_match() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('/')));
        assert!(editor.searching);
        type_text(&mut editor, "cara");
        assert_eq!(editor.filtered.len(), 1);
        editor.handle_key(key(KeyCode::Enter));
        assert!(matches!(editor.mode(), Mode::EditName(_)));
        type_text(&mut editor, " X");
        editor.handle_key(key(KeyCode::Enter));
        assert_eq!(editor.students[2].name, "CARA P X");
    }

    #[test]
    fn escape_cancels_the_search_before_quitting() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Char('/')));
        type_text(&mut editor, "anna");
        assert_eq!(editor.filtered.len(), 1);
        assert_eq!(editor.handle_key(key(KeyCode::Esc)), Action::Continue);
        assert!(!editor.searching);
        assert!(editor.query.is_empty());
        assert_eq!(editor.filtered.len(), 3);
        assert_eq!(editor.handle_key(key(KeyCode::Esc)), Action::Quit);
    }

    #[test]
    fn ctrl_s_commits_an_open_name_edit_first() {
        let mut editor = editor();
        editor.handle_key(key(KeyCode::Enter));
        type_text(&mut editor, " X");
        let ctrl_s = KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL);
        assert_eq!(editor.handle_key(ctrl_s), Action::Save);
        assert_eq!(editor.students[0].name, "ANNA K X");
    }
}
