use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

pub fn render_help_popup(f: &mut Frame, area: Rect) {
    let popup_area = centered_rect(70, 70, area);

    f.render_widget(Clear, popup_area);

    let help_text = vec![
        Line::from(Span::styled("REV-ENGI CODE REVIEW & VIM KEYBINDINGS", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Space / m   ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
            Span::raw("Mark active file as reviewed & advance"),
        ]),
        Line::from(vec![
            Span::styled("  f           ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Flag file for further review / attention"),
        ]),
        Line::from(vec![
            Span::styled("  n           ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw("Jump to next unreviewed file"),
        ]),
        Line::from(vec![
            Span::styled("  v           ", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD)),
            Span::raw("Toggle between Unified and Side-by-Side Split Diff"),
        ]),
        Line::from(vec![
            Span::styled("  j / k       ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Move selection down / up"),
        ]),
        Line::from(vec![
            Span::styled("  h / l / Tab ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Switch focus between File List & Diff Viewer"),
        ]),
        Line::from(vec![
            Span::styled("  g / G       ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Jump to top / bottom of active view"),
        ]),
        Line::from(vec![
            Span::styled("  Ctrl+d / u  ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Half page scroll down / up"),
        ]),
        Line::from(vec![
            Span::styled("  /           ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Search / filter changed files"),
        ]),
        Line::from(vec![
            Span::styled("  r           ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Force refresh git diff status"),
        ]),
        Line::from(vec![
            Span::styled("  ?           ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("Toggle this help popup"),
        ]),
        Line::from(vec![
            Span::styled("  q / Esc     ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::raw("Quit application or close dialog"),
        ]),
        Line::from(""),
        Line::from(Span::styled("Press '?' or Esc to close help", Style::default().fg(Color::DarkGray))),
    ];

    let block = Block::default()
        .title(Span::styled(" Keyboard Shortcuts ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let paragraph = Paragraph::new(help_text)
        .block(block)
        .alignment(Alignment::Left);

    f.render_widget(paragraph, popup_area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
