use ratatui::{
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};
use crate::app::{App, VimMode};
use crate::ui::theme;

pub fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::DIMMER))
        .title(Span::styled(
            " ◆ Rev-Engi ",
            Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let repo_name = app
        .git_service
        .repo_path()
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "repository".into());

    let total_additions: usize = app.git_files.iter().map(|f| f.additions).sum();
    let total_deletions: usize = app.git_files.iter().map(|f| f.deletions).sum();

    let activity = if app.is_refreshing() {
        let frame = theme::SPINNER_FRAMES[(app.tick / 2) as usize % theme::SPINNER_FRAMES.len()];
        Span::styled(format!("{} syncing", frame), theme::accent())
    } else {
        Span::styled("● watching", Style::default().fg(theme::GREEN))
    };

    let left = Line::from(vec![
        Span::styled(repo_name, Style::default().fg(theme::FG).add_modifier(Modifier::BOLD)),
        Span::styled(" on ", theme::dim()),
        Span::styled("⎇ ", theme::accent()),
        Span::styled(app.branch_name.clone(), Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD)),
        Span::styled("  │  ", Style::default().fg(theme::DIMMER)),
        Span::styled(format!("+{}", total_additions), Style::default().fg(theme::GREEN)),
        Span::raw(" "),
        Span::styled(format!("−{}", total_deletions), Style::default().fg(theme::RED)),
        Span::styled("  │  ", Style::default().fg(theme::DIMMER)),
        activity,
    ]);

    let mode_badge = match app.vim_mode {
        VimMode::Normal => Span::styled(
            " NORMAL ",
            Style::default().fg(theme::DIM).add_modifier(Modifier::BOLD),
        ),
        VimMode::Search => Span::styled(
            " SEARCH ",
            Style::default()
                .fg(theme::FG)
                .bg(theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
    };

    let view_badge = match app.view_mode {
        crate::app::ViewMode::History => Span::styled(
            "HISTORY",
            Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ),
        crate::app::ViewMode::WorkingTree => Span::styled("WORKTREE", Style::default().fg(theme::DIM)),
    };

    let right = Line::from(vec![
        view_badge,
        Span::styled(" │ ", Style::default().fg(theme::DIMMER)),
        Span::styled(app.diff_mode.display_name(), Style::default().fg(theme::BLUE)),
        Span::styled(" │ ", Style::default().fg(theme::DIMMER)),
        mode_badge,
    ]);

    f.render_widget(Paragraph::new(left).alignment(Alignment::Left), inner);
    f.render_widget(Paragraph::new(right).alignment(Alignment::Right), inner);
}
