//! Rendering for the student editor. Pure: reads `&Editor`, never mutates.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use crate::editor::{Editor, Mode, TextInput};

const GREEN: Color = Color::Rgb(20, 83, 45);
const PRESENT: Color = Color::Rgb(11, 107, 52);
const RED: Color = Color::Rgb(176, 58, 46);
const MUTED: Color = Color::Rgb(120, 120, 120);
const SELECTED_BG: Color = Color::Rgb(32, 46, 39);

pub fn draw(frame: &mut Frame, editor: &Editor) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(2),
        ])
        .split(frame.area());

    draw_header(frame, editor, chunks[0]);
    draw_list(frame, editor, chunks[1]);
    draw_footer(frame, editor, chunks[2]);
}

fn draw_header(frame: &mut Frame, editor: &Editor, area: Rect) {
    let mut totals = [0usize; 2];
    for student in &editor.students {
        totals[student.programme.slot()] += 1;
    }
    let per_cohort: Vec<String> = editor
        .cohorts
        .iter()
        .enumerate()
        .map(|(slot, cohort)| format!("{} {}", cohort.label, totals[slot]))
        .collect();

    let title = Line::from(vec![
        Span::styled(
            " STUDENT EDITOR ",
            Style::default()
                .fg(Color::White)
                .bg(GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("{} students", editor.students.len()),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        Span::styled(per_cohort.join(" · "), Style::default().fg(MUTED)),
        Span::raw("   "),
        if editor.dirty {
            Span::styled(
                "● unsaved changes",
                Style::default().fg(RED).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("saved", Style::default().fg(PRESENT))
        },
    ]);

    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(GREEN));
    frame.render_widget(Paragraph::new(title).block(block), area);
}

fn draw_list(frame: &mut Frame, editor: &Editor, area: Rect) {
    let mut items: Vec<ListItem> = editor
        .students
        .iter()
        .enumerate()
        .map(|(index, student)| {
            let selected = index == editor.selected;
            let name = if selected {
                match editor.mode() {
                    Mode::EditName(input) => input_line(input),
                    _ => Line::from(Span::raw(student.name.clone())),
                }
            } else {
                Line::from(Span::raw(student.name.clone()))
            };

            let mut spans = vec![
                Span::styled(
                    format!(" {:<7}", student.roll()),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<4}", editor.cohorts[student.programme.slot()].label),
                    Style::default().fg(MUTED),
                ),
                Span::raw(" "),
            ];
            spans.extend(name.spans);
            ListItem::new(Line::from(spans))
        })
        .collect();

    if let Mode::Add { programme, name } = editor.mode() {
        let mut spans = vec![
            Span::styled(
                " +      ",
                Style::default().fg(PRESENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:<4}", editor.cohorts[programme.slot()].label),
                Style::default().fg(MUTED),
            ),
            Span::raw(" "),
        ];
        spans.extend(input_line(name).spans);
        items.push(ListItem::new(Line::from(spans)));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GREEN))
        .title(Span::styled(
            " Seed list · roll numbers follow row order ",
            Style::default().fg(MUTED),
        ));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(SELECTED_BG))
        .highlight_symbol("▸");

    let mut state = ListState::default().with_selected(Some(editor.selected));
    frame.render_stateful_widget(list, area, &mut state);
}

fn input_line(input: &TextInput) -> Line<'static> {
    let cursor_style = Style::default()
        .fg(Color::Black)
        .bg(Color::White)
        .add_modifier(Modifier::BOLD);
    let mut spans = vec![Span::raw(input.before())];
    match input.at() {
        Some(character) => {
            spans.push(Span::styled(character.to_string(), cursor_style));
            spans.push(Span::raw(input.after()));
        }
        None => spans.push(Span::styled(" ", cursor_style)),
    }
    Line::from(spans)
}

fn draw_footer(frame: &mut Frame, editor: &Editor, area: Rect) {
    let hints = match editor.mode() {
        Mode::Browse => Line::from(vec![
            bold(" ↑/↓ "),
            Span::raw("move  "),
            bold("Enter"),
            Span::raw(" edit name  "),
            bold("Tab"),
            Span::raw(" programme  "),
            bold("a"),
            Span::raw(" add  "),
            bold("d"),
            Span::raw(" delete  "),
            bold("J/K"),
            Span::raw(" reorder  "),
            bold("u"),
            Span::raw(" undo  "),
            bold("Ctrl+S"),
            Span::raw(" save  "),
            bold("Esc"),
            Span::raw(" quit"),
        ]),
        Mode::EditName(_) => Line::from(vec![
            bold(" ←/→ "),
            Span::raw("cursor  "),
            bold("Enter"),
            Span::raw(" save name  "),
            bold("Esc"),
            Span::raw(" cancel"),
        ]),
        Mode::Add { .. } => Line::from(vec![
            bold("Tab"),
            Span::raw(" change programme  "),
            bold("Enter"),
            Span::raw(" add  "),
            bold("Esc"),
            Span::raw(" cancel"),
        ]),
        Mode::ConfirmDelete => Line::from(Span::styled(
            "Delete this student?  y delete  n cancel",
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        )),
        Mode::ConfirmQuit => Line::from(Span::styled(
            "Unsaved changes.  y quit anyway  n keep editing",
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        )),
    };

    let message = if editor.message.is_empty() {
        Line::from(Span::styled(
            "roll numbers renumber as you edit · save keeps a .bak",
            Style::default().fg(MUTED),
        ))
    } else if editor.message_is_error {
        Line::from(Span::styled(
            editor.message.clone(),
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(Span::styled(
            editor.message.clone(),
            Style::default().fg(PRESENT),
        ))
    };

    frame.render_widget(Paragraph::new(vec![hints, message]), area);
}

fn bold(text: &'static str) -> Span<'static> {
    Span::styled(text, Style::default().add_modifier(Modifier::BOLD))
}
