use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::model::Settings;

const GREEN: Color = Color::Rgb(20, 83, 45);
const PRESENT: Color = Color::Rgb(11, 107, 52);
const RED: Color = Color::Rgb(176, 58, 46);
const MUTED: Color = Color::Rgb(120, 120, 120);
const SELECTED_BG: Color = Color::Rgb(32, 46, 39);

pub fn draw(frame: &mut Frame, app: &App, settings: &Settings) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(2),
        ])
        .split(frame.area());

    draw_header(frame, app, settings, chunks[0]);
    draw_search(frame, app, chunks[1]);
    draw_list(frame, app, chunks[2]);
    draw_footer(frame, app, chunks[3]);
}

fn draw_header(frame: &mut Frame, app: &App, settings: &Settings, area: ratatui::layout::Rect) {
    let counts = app.counts();
    let title = Line::from(vec![
        Span::styled(
            " DAILY ATTENDANCE ",
            Style::default()
                .fg(Color::White)
                .bg(GREEN)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            settings.display_date(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw("   "),
        Span::styled(
            format!("Batch {} · Semester {}", settings.batch, settings.semester),
            Style::default().fg(MUTED),
        ),
    ]);

    let per_cohort: Vec<String> = counts
        .cohorts
        .iter()
        .map(|cohort| format!("{} {}", cohort.label, cohort.absent))
        .collect();
    let tally = Line::from(vec![
        Span::styled(
            format!(" Present {}/{}", counts.present(), counts.total),
            Style::default().fg(PRESENT),
        ),
        Span::raw("   "),
        Span::styled(
            format!(
                "Absent {} ({})",
                counts.absent_total(),
                per_cohort.join(" · ")
            ),
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        ),
    ]);

    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(GREEN));
    frame.render_widget(Paragraph::new(vec![title, tally]).block(block), area);
}

fn draw_search(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GREEN))
        .title(Span::styled(
            " Search ",
            Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
        ));

    let hint = if app.query.is_empty() {
        Span::styled(
            "type a name or roll number",
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            format!("{} match{}", app.filtered.len(), if app.filtered.len() == 1 { "" } else { "es" }),
            Style::default().fg(MUTED),
        )
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::raw(app.query.clone()), Span::raw(" "), hint]))
            .block(block),
        area,
    );

    let column = area.x + 1 + app.query.chars().count() as u16;
    frame.set_cursor_position((column, area.y + 1));
}

fn draw_list(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let items: Vec<ListItem> = app
        .filtered
        .iter()
        .map(|&index| {
            let student = &app.students[index];
            let absent = app.absent[index];
            let row_style = if absent {
                Style::default().fg(RED)
            } else {
                Style::default()
            };
            let status = if absent {
                Span::styled(
                    " ABSENT ",
                    Style::default()
                        .fg(Color::White)
                        .bg(RED)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                Span::styled(" present ", Style::default().fg(PRESENT))
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    if absent { " [x] " } else { " [ ] " },
                    Style::default().fg(if absent { RED } else { GREEN }),
                ),
                Span::styled(
                    format!("{:<8}", student.roll()),
                    row_style.add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<34}", truncate(&student.name, 34)),
                    row_style,
                ),
                Span::raw("  "),
                status,
            ]))
        })
        .collect();

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GREEN))
        .title(Span::styled(
            format!(" Students · {} shown ", app.filtered.len()),
            Style::default().fg(MUTED),
        ));

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(SELECTED_BG))
        .highlight_symbol("▸ ");

    let mut state = ListState::default().with_selected(if app.filtered.is_empty() {
        None
    } else {
        Some(app.selected)
    });
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_footer(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {    let hints = Line::from(vec![
        Span::styled(" ↑/↓ ", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("move   "),
        Span::styled("Enter", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" toggle absent   "),
        Span::styled("Ctrl+S", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" save & generate   "),
        Span::styled("Esc", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" quit"),
    ]);

    let message = if app.message.is_empty() {
        Line::from(Span::styled(
            "everyone starts present · mark only the absentees",
            Style::default().fg(MUTED),
        ))
    } else if app.message_is_error {
        Line::from(Span::styled(
            app.message.clone(),
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(Span::styled(
            app.message.clone(),
            Style::default().fg(PRESENT),
        ))
    };

    frame.render_widget(Paragraph::new(vec![hints, message]), area);
}

fn truncate(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('…');
    out
}
