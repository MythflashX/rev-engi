use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};
use crate::app::{App, Pane, VimMode, ReviewStatus};
use crate::git::FileStatus;

pub fn render_file_list(f: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.active_pane == Pane::Files;
    let border_color = if is_focused { Color::Cyan } else { Color::DarkGray };

    let filtered = app.filtered_files();

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(idx, file)| {
            let is_selected = *idx == app.selected_file_idx;

            let (badge_fg, badge_bg) = match file.status {
                FileStatus::Modified => (Color::Yellow, Color::Reset),
                FileStatus::Added => (Color::Green, Color::Reset),
                FileStatus::Deleted => (Color::Red, Color::Reset),
                FileStatus::Renamed => (Color::Blue, Color::Reset),
                FileStatus::Untracked => (Color::Magenta, Color::Reset),
            };

            let badge_span = Span::styled(
                format!("[{}] ", file.status.badge()),
                Style::default().fg(badge_fg).bg(badge_bg).add_modifier(Modifier::BOLD),
            );

            let review_status = app.get_review_status(&file.path);
            let (review_fg, review_char) = match review_status {
                ReviewStatus::Reviewed => (Color::Green, "✓"),
                ReviewStatus::Flagged => (Color::Yellow, "!"),
                ReviewStatus::Unreviewed => (Color::DarkGray, "o"),
            };

            let review_span = Span::styled(
                format!("[{}] ", review_char),
                Style::default().fg(review_fg).add_modifier(Modifier::BOLD),
            );

            let stats_span = Span::styled(
                format!(" +{}/-{}", file.additions, file.deletions),
                Style::default().fg(Color::DarkGray),
            );

            let name_style = if is_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else if review_status == ReviewStatus::Reviewed {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default().fg(Color::White)
            };

            let line = Line::from(vec![
                review_span,
                badge_span,
                Span::styled(file.path.clone(), name_style),
                stats_span,
            ]);

            ListItem::new(line)
        })
        .collect();

    let title = if app.vim_mode == VimMode::Search {
        format!(" Files (Search: {}) ", app.search_query)
    } else {
        format!(" Changed Files ({}) ", filtered.len())
    };

    let list_block = Block::default()
        .title(Span::styled(title, Style::default().fg(if is_focused { Color::Cyan } else { Color::Gray }).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    if items.is_empty() {
        let empty_msg = if app.git_files.is_empty() {
            "No changes detected in working tree"
        } else {
            "No files match current search filter"
        };
        let paragraph = Paragraph::new(Span::styled(empty_msg, Style::default().fg(Color::DarkGray)))
            .block(list_block);
        f.render_widget(paragraph, area);
    } else {
        let list = List::new(items).block(list_block);
        let mut list_state = app.file_list_state.clone();
        f.render_stateful_widget(list, area, &mut list_state);
    }
}
