use ratatui::{
    layout::{Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};
use crate::app::{App, Pane, VimMode, ReviewStatus};
use crate::git::FileStatus;
use crate::ui::theme;

pub fn render_file_list(f: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.active_pane == Pane::Files;
    let filtered = app.filtered_files();

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(_, file)| {
            let review_status = app.get_review_status(&file.path);
            let (review_fg, review_char) = match review_status {
                ReviewStatus::Reviewed => (theme::GREEN, "✓"),
                ReviewStatus::Flagged => (theme::YELLOW, "!"),
                ReviewStatus::Unreviewed => (theme::DIMMER, "○"),
            };
            let review_span = Span::styled(
                format!("{} ", review_char),
                Style::default().fg(review_fg).add_modifier(Modifier::BOLD),
            );

            let badge_fg = match file.status {
                FileStatus::Modified => theme::YELLOW,
                FileStatus::Added => theme::GREEN,
                FileStatus::Deleted => theme::RED,
                FileStatus::Renamed => theme::BLUE,
                FileStatus::Untracked => theme::MAGENTA,
            };
            let badge_span = Span::styled(
                format!("{} ", file.status.badge()),
                Style::default().fg(badge_fg).add_modifier(Modifier::BOLD),
            );

            let mut spans = vec![review_span, badge_span];
            spans.extend(path_spans(app, &file.path, review_status));
            spans.push(Span::styled(
                format!(" +{} −{}", file.additions, file.deletions),
                Style::default().fg(theme::DIMMER),
            ));

            ListItem::new(Line::from(spans))
        })
        .collect();

    let title = if app.vim_mode == VimMode::Search {
        format!(" /{}▌ ", app.search_query)
    } else {
        format!(" Files · {} ", filtered.len())
    };
    let list_block = theme::panel(title, is_focused);

    if items.is_empty() {
        let empty_msg = if app.git_files.is_empty() {
            "Working tree clean — nothing to review"
        } else {
            "No files match this filter"
        };
        let paragraph = Paragraph::new(Span::styled(empty_msg, theme::dim())).block(list_block);
        f.render_widget(paragraph, area);
        return;
    }

    let list = List::new(items)
        .block(list_block)
        .highlight_style(
            Style::default()
                .bg(theme::SEL_BG)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("❯ ");

    let mut list_state = app.file_list_state.clone();
    f.render_stateful_widget(list, area, &mut list_state);

    // Scrollbar only when the list overflows its viewport
    let inner_height = area.height.saturating_sub(2) as usize;
    if filtered.len() > inner_height {
        let position = list_state.selected().unwrap_or(0);
        let mut sb_state = ScrollbarState::new(filtered.len()).position(position);
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .track_symbol(Some("│"))
            .thumb_symbol("┃")
            .track_style(Style::default().fg(theme::DIMMER))
            .thumb_style(theme::accent());
        f.render_stateful_widget(
            scrollbar,
            area.inner(Margin { vertical: 1, horizontal: 0 }),
            &mut sb_state,
        );
    }
}

/// Renders a path as a dim directory prefix + bright filename, with the active
/// search query underlined in accent wherever it matches.
fn path_spans<'a>(app: &App, path: &'a str, review: ReviewStatus) -> Vec<Span<'a>> {
    let (dir, name) = match path.rfind('/') {
        Some(pos) => (&path[..=pos], &path[pos + 1..]),
        None => ("", path),
    };

    let name_fg = if review == ReviewStatus::Reviewed { theme::DIM } else { theme::FG };
    let dir_style = Style::default().fg(theme::DIM);
    let name_style = Style::default().fg(name_fg);

    let query = app.search_query.to_lowercase();
    if query.is_empty() {
        let mut spans = Vec::new();
        if !dir.is_empty() {
            spans.push(Span::styled(dir, dir_style));
        }
        spans.push(Span::styled(name, name_style));
        return spans;
    }

    let mut spans = Vec::new();
    for (text, base) in [(dir, dir_style), (name, name_style)] {
        if text.is_empty() {
            continue;
        }
        let lower = text.to_lowercase();
        let mut pos = 0;
        while let Some(hit) = lower[pos..].find(&query) {
            let start = pos + hit;
            let end = start + query.len();
            if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                break;
            }
            if start > pos {
                spans.push(Span::styled(&text[pos..start], base));
            }
            spans.push(Span::styled(
                &text[start..end],
                Style::default()
                    .fg(theme::ACCENT)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            ));
            pos = end;
        }
        if pos < text.len() {
            spans.push(Span::styled(&text[pos..], base));
        }
    }
    spans
}
