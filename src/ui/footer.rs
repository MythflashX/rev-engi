use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use crate::app::{App, HistoryLevel, ViewMode, VimMode};
use crate::ui::theme;

pub fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // Row 1 — status message (left) + review progress (right)
    let status_style = if app.status_is_fresh() {
        Style::default().fg(theme::ACCENT)
    } else {
        theme::dim()
    };
    let status = Line::from(vec![
        Span::raw(" "),
        Span::styled(app.status_msg.clone(), status_style),
    ]);

    let (total, reviewed, flagged, remaining) = app.review_stats();
    let pct = if total == 0 { 100 } else { (reviewed * 100) / total };
    let bar_width = 14usize;
    let filled = if total == 0 { bar_width } else { (reviewed * bar_width) / total };

    let progress = Line::from(vec![
        Span::styled("✓ ", Style::default().fg(theme::GREEN).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{}", reviewed), Style::default().fg(theme::FG)),
        Span::styled("  ! ", Style::default().fg(theme::YELLOW).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{}", flagged), Style::default().fg(theme::FG)),
        Span::styled("  ○ ", theme::dim()),
        Span::styled(format!("{}", remaining), Style::default().fg(theme::FG)),
        Span::raw("  "),
        Span::styled("━".repeat(filled), theme::accent()),
        Span::styled("━".repeat(bar_width - filled), Style::default().fg(theme::DIMMER)),
        Span::styled(format!(" {:>3}% ", pct), Style::default().fg(theme::FG).add_modifier(Modifier::BOLD)),
    ]);

    f.render_widget(Paragraph::new(status).alignment(Alignment::Left), rows[0]);
    f.render_widget(Paragraph::new(progress).alignment(Alignment::Right), rows[0]);

    // Row 2 — contextual key hints
    let mut hints: Vec<Span> = vec![Span::raw(" ")];
    let sep = || Span::styled("  ·  ", Style::default().fg(theme::DIMMER));

    match app.vim_mode {
        VimMode::Normal => {
            let mut pairs: Vec<(&str, &str)> = match (app.view_mode, app.history_level) {
                (ViewMode::WorkingTree, _) => vec![
                    ("space", "mark"),
                    ("F", "flag"),
                    ("n", "next"),
                    ("g", "history"),
                    ("[ ]", "hunk"),
                    ("</>", "ctx"),
                    ("f", "full"),
                    ("v", "view"),
                    ("tab", "pane"),
                    ("?", "help"),
                    ("q", "quit"),
                ],
                (ViewMode::History, HistoryLevel::Commits) => vec![
                    ("enter", "open"),
                    ("space", "mark"),
                    ("F", "flag"),
                    ("n", "next"),
                    ("g", "worktree"),
                    ("[ ]", "hunk"),
                    ("/", "filter"),
                    ("?", "help"),
                    ("q", "quit"),
                ],
                (ViewMode::History, HistoryLevel::Files) => vec![
                    ("esc", "back"),
                    ("space", "mark"),
                    ("F", "flag"),
                    ("n", "next"),
                    ("g", "worktree"),
                    ("[ ]", "hunk"),
                    ("f", "full"),
                    ("?", "help"),
                    ("q", "quit"),
                ],
            };
            // With the sidebar folded, trade the pane-switch hint for the way back.
            if app.sidebar_collapsed {
                let slot = pairs
                    .iter()
                    .position(|(key, _)| *key == "tab")
                    .unwrap_or_else(|| pairs.iter().position(|(key, _)| *key == "?").unwrap_or(0));
                pairs[slot] = ("^b", "files");
            }

            for (i, (key, label)) in pairs.iter().enumerate() {
                if i > 0 {
                    hints.push(sep());
                }
                hints.extend(theme::key_hint(key, label));
            }
        }
        VimMode::Search => {
            hints.extend(theme::key_hint("type", "to filter files"));
            hints.push(sep());
            hints.extend(theme::key_hint("enter", "confirm"));
            hints.push(sep());
            hints.extend(theme::key_hint("esc", "close"));
        }
    }

    f.render_widget(Paragraph::new(Line::from(hints)), rows[1]);
}
