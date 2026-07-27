use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use crate::app::{App, VimMode};

pub fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(63), // Left banner width (61 chars + 2 border)
            Constraint::Min(30),    // Right metadata area
        ])
        .split(area);

    let ascii_lines = vec![
        Line::from(Span::styled("██████╗ ███████╗██╗   ██╗      ███████╗███╗   ██╗ ██████╗ ██╗", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("██╔══██╗██╔════╝██║   ██║      ██╔════╝████╗  ██║██╔════╝ ██║", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("██████╔╝█████╗  ██║   ██║█████╗█████╗  ██╔██╗ ██║██║  ███╗██║", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("██╔══██╗██╔══╝  ╚██╗ ██╔╝╚════╝██╔══╝  ██║╚██╗██║██║   ██║██║", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("██║  ██║███████╗ ╚████╔╝       ███████╗██║ ╚████║╚██████╔╝██║", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("╚═╝  ╚═╝╚══════╝  ╚═══╝        ╚══════╝╚═╝  ╚═══╝ ╚═════╝ ╚═╝", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
    ];

    let banner_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));

    let banner_p = Paragraph::new(ascii_lines).block(banner_block);
    f.render_widget(banner_p, chunks[0]);

    let repo_name = app
        .git_service
        .repo_path()
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_else(|| "Repository".into());

    let (mode_color, mode_text) = match app.vim_mode {
        VimMode::Normal => (Color::Cyan, app.vim_mode.display_name()),
        VimMode::Search => (Color::Yellow, app.vim_mode.display_name()),
    };

    let total_additions: usize = app.git_files.iter().map(|f| f.additions).sum();
    let total_deletions: usize = app.git_files.iter().map(|f| f.deletions).sum();

    let meta_lines = vec![
        Line::from(vec![
            Span::styled("Repo   : ", Style::default().fg(Color::DarkGray)),
            Span::styled(repo_name.to_string(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::raw("  │  "),
            Span::styled("Branch : ", Style::default().fg(Color::DarkGray)),
            Span::styled(app.branch_name.clone(), Style::default().fg(Color::Green)),
        ]),
        Line::from(vec![
            Span::styled("Changes: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("+{}", total_additions), Style::default().fg(Color::Green)),
            Span::raw(" / "),
            Span::styled(format!("-{}", total_deletions), Style::default().fg(Color::Red)),
            Span::raw("  │  "),
            Span::styled("Mode   : ", Style::default().fg(Color::DarkGray)),
            Span::styled(format!("[ {} ]", mode_text), Style::default().fg(mode_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("Diff   : ", Style::default().fg(Color::DarkGray)),
            Span::styled(app.diff_mode.display_name(), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::raw("  │  "),
            Span::styled("Status : ", Style::default().fg(Color::DarkGray)),
            Span::styled(app.status_msg.clone(), Style::default().fg(Color::Gray)),
        ]),
    ];

    let meta_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));

    let meta_p = Paragraph::new(meta_lines).block(meta_block);
    f.render_widget(meta_p, chunks[1]);
}
