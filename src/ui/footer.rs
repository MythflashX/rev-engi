use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use crate::app::{App, VimMode};

pub fn render_footer(f: &mut Frame, app: &App, area: Rect) {
    let key_hints = match app.vim_mode {
        VimMode::Normal => vec![
            Span::styled(" j/k", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Nav  "),
            Span::styled("h/l/Tab", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Pane  "),
            Span::styled("g/G", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Top/Bot  "),
            Span::styled("C-d/C-u", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw(":Page  "),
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

    let line = Line::from(key_hints);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let paragraph = Paragraph::new(line).block(block);
    f.render_widget(paragraph, area);
}
