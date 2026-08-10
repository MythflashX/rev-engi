use ratatui::{
    layout::{Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};
use crate::app::{App, HistoryLevel, Pane, ReviewStatus, ViewMode, VimMode};
use crate::git::{FileStatus, GitFile};
use crate::ui::theme;

pub fn render_file_list(f: &mut Frame, app: &App, area: Rect) {
    let is_focused = app.active_pane == Pane::Files;

    match (app.view_mode, app.history_level) {
        (ViewMode::WorkingTree, _) => render_worktree(f, app, area, is_focused),
        (ViewMode::History, HistoryLevel::Commits) => render_commits(f, app, area, is_focused),
        (ViewMode::History, HistoryLevel::Files) => render_commit_files(f, app, area, is_focused),
    }
}

fn review_glyph(status: ReviewStatus) -> Span<'static> {
    let (fg, ch) = match status {
        ReviewStatus::Reviewed => (theme::GREEN, "✓"),
        ReviewStatus::Flagged => (theme::YELLOW, "!"),
        ReviewStatus::Unreviewed => (theme::DIMMER, "○"),
    };
    Span::styled(format!("{} ", ch), Style::default().fg(fg).add_modifier(Modifier::BOLD))
}

fn file_item<'a>(app: &App, file: &'a GitFile, review: ReviewStatus) -> ListItem<'a> {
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

    let mut spans = vec![review_glyph(review), badge_span];
    spans.extend(path_spans(app, &file.path, review));
    spans.push(Span::styled(
        format!(" +{} −{}", file.additions, file.deletions),
        Style::default().fg(theme::DIMMER),
    ));
    ListItem::new(Line::from(spans))
}

fn render_worktree(f: &mut Frame, app: &App, area: Rect, is_focused: bool) {
    let filtered = app.filtered_files();
    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(_, file)| file_item(app, file, app.get_review_status(&file.path)))
        .collect();

    let title = sidebar_title(app, format!(" Files · {} ", filtered.len()));
    let empty_msg = if app.git_files.is_empty() {
        "Working tree clean — nothing to review"
    } else {
        "No files match this filter"
    };
    render_list(f, app, area, is_focused, items, title, empty_msg, &app.file_list_state, filtered.len());
}

fn render_commits(f: &mut Frame, app: &App, area: Rect, is_focused: bool) {
    let filtered = app.filtered_commits();
    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(_, commit)| {
            let review = app.commit_review_status(commit);
            let summary_style = if review == ReviewStatus::Reviewed {
                Style::default().fg(theme::DIM)
            } else {
                Style::default().fg(theme::FG)
            };
            let spans = vec![
                review_glyph(review),
                Span::styled(format!("{} ", commit.short_id), theme::accent()),
                Span::styled(commit.summary.clone(), summary_style),
                Span::styled(
                    format!("  {} · {}", commit.author, commit.age),
                    Style::default().fg(theme::DIMMER),
                ),
            ];
            ListItem::new(Line::from(spans))
        })
        .collect();

    let suffix = if app.commits_exhausted { "" } else { "+" };
    let title = sidebar_title(app, format!(" History · {}{} ", filtered.len(), suffix));
    render_list(
        f, app, area, is_focused, items, title,
        "No commits match this filter",
        &app.commit_list_state,
        filtered.len(),
    );
}

fn render_commit_files(f: &mut Frame, app: &App, area: Rect, is_focused: bool) {
    let filtered = app.filtered_commit_files();
    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(_, file)| file_item(app, file, app.commit_file_review_status(file)))
        .collect();

    let short = app.current_commit().map(|c| c.short_id.clone()).unwrap_or_default();
    let title = sidebar_title(app, format!(" {} · {} files · esc back ", short, filtered.len()));
    render_list(
        f, app, area, is_focused, items, title,
        "No files match this filter",
        &app.commit_file_state,
        filtered.len(),
    );
}

fn sidebar_title(app: &App, normal: String) -> String {
    if app.vim_mode == VimMode::Search {
        format!(" /{}▌ ", app.search_query)
    } else {
        normal
    }
}

#[allow(clippy::too_many_arguments)]
fn render_list(
    f: &mut Frame,
    app: &App,
    area: Rect,
    is_focused: bool,
    items: Vec<ListItem>,
    title: String,
    empty_msg: &str,
    state: &ListState,
    total: usize,
) {
    let _ = app;
    let list_block = theme::panel(title, is_focused);

    if items.is_empty() {
        let paragraph = Paragraph::new(Span::styled(empty_msg.to_string(), theme::dim())).block(list_block);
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

    let mut list_state = state.clone();
    f.render_stateful_widget(list, area, &mut list_state);

    // Scrollbar only when the list overflows its viewport
    let inner_height = area.height.saturating_sub(2) as usize;
    if total > inner_height {
        let position = list_state.selected().unwrap_or(0);
        let mut sb_state = ScrollbarState::new(total).position(position);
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
