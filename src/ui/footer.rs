use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use crate::app::{App, VimMode};

pub fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let (total_files, reviewed, flagged, remaining) = app.review_stats();
    let pct = if total_files == 0 { 100 } else { (reviewed * 100) / total_files };
    let bar_filled = if total_files == 0 { 16 } else { (reviewed * 16) / total_files };
    let bar_str = format!("[{}{}] {}%", "█".repeat(bar_filled), "░".repeat(16 - bar_filled), pct);

    let review_line = Line::from(vec![
        Span::styled(" Review: ", Style::default().fg(Color::DarkGray)),
        Span::styled(format!("{}/{} files ", reviewed, total_files), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
        Span::styled(bar_str, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw("   │   "),
        Span::styled("[✓] ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{} reviewed    ", reviewed), Style::default().fg(Color::White)),
        Span::styled("[!] ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{} flagged    ", flagged), Style::default().fg(Color::White)),
        Span::styled("[o] ", Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD)),
        Span::styled(format!("{} remaining", remaining), Style::default().fg(Color::White)),
    ]);

    let key_hints = match app.vim_mode {
        VimMode::Normal => vec![
            Span::styled(" Space/m", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw(":Mark  "),
            Span::styled("f", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Flag  "),
            Span::styled("n", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw(":Next  "),
            Span::styled("v", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw(":Split/Unified  "),
            Span::styled("j/k", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Nav  "),
            Span::styled("Tab", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Pane  "),
            Span::styled("/", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Search  "),
            Span::styled("r", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Refresh  "),
            Span::styled("?", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Help  "),
            Span::styled("q", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw(":Quit"),
        ],
        VimMode::Search => vec![
            Span::styled(" Type", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Filter files  "),
            Span::styled("Esc/Enter", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Confirm search"),
        ],
    };

    let hints_line = Line::from(key_hints);
    let footer_lines = vec![review_line, hints_line];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let paragraph = Paragraph::new(footer_lines).block(block);
    f.render_widget(paragraph, area);
}
