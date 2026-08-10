use ratatui::{
    layout::{Constraint, Direction, Layout, Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};
use similar::{ChangeTag, TextDiff};
use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::highlighting::{ThemeSet, Style as SynStyle};
use crate::app::{App, Pane, DiffViewMode};
use crate::git::{DiffLine, LineType};
use crate::ui::theme;

pub struct DiffHighlighter {
    ps: SyntaxSet,
    ts: ThemeSet,
}

impl DiffHighlighter {
    pub fn new() -> Self {
        Self {
            ps: SyntaxSet::load_defaults_newlines(),
            ts: ThemeSet::load_defaults(),
        }
    }

    pub fn highlight_line<'a>(&'a self, extension: &str, text: &'a str) -> Vec<Span<'a>> {
        let syntax = self
            .ps
            .find_syntax_by_extension(extension)
            .unwrap_or_else(|| self.ps.find_syntax_plain_text());

        let mut highlighter = HighlightLines::new(syntax, &self.ts.themes["base16-ocean.dark"]);
        if let Ok(ranges) = highlighter.highlight_line(text, &self.ps) {
            ranges
                .into_iter()
                .map(|(style, content)| syntect_style_to_span(style, content))
                .collect()
        } else {
            vec![Span::raw(text)]
        }
    }
}

fn syntect_style_to_span<'a>(style: SynStyle, content: &'a str) -> Span<'a> {
    let fg = ratatui::style::Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
    Span::styled(content, Style::default().fg(fg))
}

// --- Word-level (intraline) diff helpers ---

type WordParts = Vec<(String, bool)>; // sequential (text, is_changed) fragments of one line

/// Splits a paired old/new line into word fragments, marking the words that differ.
fn word_diff(old: &str, new: &str) -> (WordParts, WordParts) {
    let diff = TextDiff::from_words(old, new);
    let mut old_parts = Vec::new();
    let mut new_parts = Vec::new();
    for change in diff.iter_all_changes() {
        let value = change.value().to_string();
        match change.tag() {
            ChangeTag::Equal => {
                old_parts.push((value.clone(), false));
                new_parts.push((value, false));
            }
            ChangeTag::Delete => old_parts.push((value, true)),
            ChangeTag::Insert => new_parts.push((value, true)),
        }
    }
    (old_parts, new_parts)
}

/// Byte ranges of the changed fragments within the reassembled line.
fn changed_ranges(parts: &WordParts) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut pos = 0;
    for (text, changed) in parts {
        let end = pos + text.len();
        if *changed {
            out.push((pos, end));
        }
        pos = end;
    }
    out
}

fn deletion_spans(parts: &WordParts) -> Vec<Span<'static>> {
    parts
        .iter()
        .map(|(text, changed)| {
            let (bg, modifier) = if *changed {
                (theme::DEL_BG_STRONG, Modifier::BOLD)
            } else {
                (theme::DEL_BG, Modifier::empty())
            };
            Span::styled(
                text.clone(),
                Style::default().fg(theme::RED).bg(bg).add_modifier(modifier),
            )
        })
        .collect()
}

/// Re-slices syntax-highlighted spans so changed word ranges get a stronger
/// background while keeping the syntect foreground colors intact.
fn addition_spans(
    highlighter: &DiffHighlighter,
    ext: &str,
    content: &str,
    ranges: &[(usize, usize)],
) -> Vec<Span<'static>> {
    let spans = highlighter.highlight_line(ext, content);
    let mut out = Vec::new();
    let mut pos = 0usize;

    for span in spans {
        let text = span.content.to_string();
        let (start, end) = (pos, pos + text.len());
        let mut cuts = vec![start, end];
        for &(s, e) in ranges {
            if s > start && s < end {
                cuts.push(s);
            }
            if e > start && e < end {
                cuts.push(e);
            }
        }
        cuts.sort_unstable();
        cuts.dedup();

        for pair in cuts.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let Some(fragment) = text.get(a - start..b - start) else {
                continue;
            };
            let in_changed = ranges.iter().any(|&(s, e)| a >= s && b <= e);
            let bg = if in_changed { theme::ADD_BG_STRONG } else { theme::ADD_BG };
            out.push(Span::styled(fragment.to_string(), span.style.bg(bg)));
        }
        pos = end;
    }
    out
}

/// Collects a contiguous run of deletions + additions starting at `start`.
fn collect_block<'a>(lines: &'a [DiffLine], start: usize) -> (Vec<&'a DiffLine>, Vec<&'a DiffLine>, usize) {
    let mut deletions = Vec::new();
    let mut additions = Vec::new();
    let mut idx = start;
    while idx < lines.len() {
        match lines[idx].line_type {
            LineType::Deletion => deletions.push(&lines[idx]),
            LineType::Addition => additions.push(&lines[idx]),
            _ => break,
        }
        idx += 1;
    }
    (deletions, additions, idx)
}

fn lineno(n: Option<u32>) -> String {
    n.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into())
}

fn gutter(old: Option<u32>, new: Option<u32>) -> Span<'static> {
    Span::styled(
        format!("{} {} │ ", lineno(old), lineno(new)),
        Style::default().fg(theme::DIMMER),
    )
}

fn hunk_header_line(header: &str) -> Line<'static> {
    // File banners inside multi-file commit patches get accent styling.
    if let Some(path) = header.strip_prefix("● ") {
        return Line::from(Span::styled(
            format!("▶ {}", path),
            Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(Span::styled(
        format!("╌╌ {} ╌╌", header),
        Style::default().fg(theme::BLUE).add_modifier(Modifier::ITALIC),
    ))
}

fn render_diff_scrollbar(f: &mut Frame, area: Rect, total: usize, position: usize) {
    let inner_height = area.height.saturating_sub(2) as usize;
    if total <= inner_height {
        return;
    }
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

pub fn render_diff_view(f: &mut Frame, app: &App, area: Rect, highlighter: &DiffHighlighter) {
    let is_focused = app.active_pane == Pane::Diff;
    let selected_file = app.selected_file();

    let mut title = if let Some(file) = selected_file {
        format!(" {} ", file.path)
    } else if let Some(commit) = app.current_commit() {
        format!(" {} {} ", commit.short_id, commit.summary)
    } else {
        " Diff ".to_string()
    };
    if app.full_file {
        title.push_str("· FULL ");
    }
    if app.diff_hscroll > 0 {
        title.push_str(&format!("· →{} ", app.diff_hscroll));
    }
    let block = theme::panel(title, is_focused);

    if app.diff_hunks.is_empty() {
        let msg = if let Some(file) = selected_file {
            format!("No diff for {} (binary or empty)", file.path)
        } else if let Some(commit) = app.current_commit() {
            format!("No textual changes in {}", commit.short_id)
        } else {
            "Select a file to view its diff".to_string()
        };
        let empty_msg = Paragraph::new(Span::styled(msg, theme::dim())).block(block);
        f.render_widget(empty_msg, area);
        return;
    }

    let ext = selected_file
        .and_then(|f| f.path.split('.').last())
        .unwrap_or("txt");

    match app.diff_mode {
        DiffViewMode::Unified => {
            render_unified_diff(f, app, area, block, highlighter, ext);
        }
        DiffViewMode::Split => {
            render_split_diff(f, app, area, block, highlighter, ext);
        }
    }
}

fn render_unified_diff(f: &mut Frame, app: &App, area: Rect, block: Block, highlighter: &DiffHighlighter, ext: &str) {
    let mut lines: Vec<Line> = Vec::new();

    for hunk in &app.diff_hunks {
        lines.push(hunk_header_line(&hunk.header));

        let mut idx = 0;
        while idx < hunk.lines.len() {
            let line = &hunk.lines[idx];
            if line.line_type == LineType::Context || line.line_type == LineType::Header {
                let mut spans = vec![gutter(line.old_lineno, line.new_lineno), Span::raw("  ")];
                spans.extend(highlighter.highlight_line(ext, &line.content));
                lines.push(Line::from(spans));
                idx += 1;
                continue;
            }

            let (deletions, additions, next) = collect_block(&hunk.lines, idx);
            idx = next;

            // Pair line i of the deletion block with line i of the addition block
            // and compute word-level differences for each pair.
            let paired: Vec<(WordParts, WordParts)> = (0..deletions.len().min(additions.len()))
                .map(|i| word_diff(&deletions[i].content, &additions[i].content))
                .collect();

            for (i, d) in deletions.iter().enumerate() {
                let parts = paired
                    .get(i)
                    .map(|(old, _)| old.clone())
                    .unwrap_or_else(|| vec![(d.content.clone(), false)]);
                let mut spans = vec![
                    gutter(d.old_lineno, None),
                    Span::styled("− ", Style::default().fg(theme::RED).add_modifier(Modifier::BOLD)),
                ];
                spans.extend(deletion_spans(&parts));
                lines.push(Line::from(spans));
            }

            for (i, a) in additions.iter().enumerate() {
                let ranges = paired
                    .get(i)
                    .map(|(_, new)| changed_ranges(new))
                    .unwrap_or_default();
                let mut spans = vec![
                    gutter(None, a.new_lineno),
                    Span::styled("+ ", Style::default().fg(theme::GREEN).add_modifier(Modifier::BOLD)),
                ];
                spans.extend(addition_spans(highlighter, ext, &a.content, &ranges));
                lines.push(Line::from(spans));
            }
        }
    }

    let total_lines = lines.len();
    let scroll = app.diff_scroll.min(total_lines.saturating_sub(1));

    let paragraph = Paragraph::new(lines)
        .block(block)
        .scroll((scroll as u16, app.diff_hscroll as u16));

    f.render_widget(paragraph, area);
    render_diff_scrollbar(f, area, total_lines, scroll);
}

fn render_split_diff(f: &mut Frame, app: &App, area: Rect, outer_block: Block, highlighter: &DiffHighlighter, ext: &str) {
    let inner_area = outer_block.inner(area);
    f.render_widget(outer_block, area);

    let split_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(inner_area);

    let mut left_lines: Vec<Line> = Vec::new();
    let mut right_lines: Vec<Line> = Vec::new();
    let filler = || Line::from(Span::styled("     │", Style::default().fg(theme::DIMMER)));

    for hunk in &app.diff_hunks {
        left_lines.push(hunk_header_line(&hunk.header));
        right_lines.push(hunk_header_line(&hunk.header));

        let mut idx = 0;
        while idx < hunk.lines.len() {
            let line = &hunk.lines[idx];
            if line.line_type == LineType::Context || line.line_type == LineType::Header {
                for (side, no) in [(&mut left_lines, line.old_lineno), (&mut right_lines, line.new_lineno)] {
                    let num = Span::styled(format!("{} │ ", lineno(no)), Style::default().fg(theme::DIMMER));
                    let mut spans = vec![num, Span::raw("  ")];
                    spans.extend(highlighter.highlight_line(ext, &line.content));
                    side.push(Line::from(spans));
                }
                idx += 1;
                continue;
            }

            let (deletions, additions, next) = collect_block(&hunk.lines, idx);
            idx = next;

            let paired: Vec<(WordParts, WordParts)> = (0..deletions.len().min(additions.len()))
                .map(|i| word_diff(&deletions[i].content, &additions[i].content))
                .collect();

            let max_len = deletions.len().max(additions.len());
            for i in 0..max_len {
                if let Some(d) = deletions.get(i) {
                    let parts = paired
                        .get(i)
                        .map(|(old, _)| old.clone())
                        .unwrap_or_else(|| vec![(d.content.clone(), false)]);
                    let mut spans = vec![
                        Span::styled(format!("{} │ ", lineno(d.old_lineno)), Style::default().fg(theme::DIMMER)),
                        Span::styled("− ", Style::default().fg(theme::RED).add_modifier(Modifier::BOLD)),
                    ];
                    spans.extend(deletion_spans(&parts));
                    left_lines.push(Line::from(spans));
                } else {
                    left_lines.push(filler());
                }

                if let Some(a) = additions.get(i) {
                    let ranges = paired
                        .get(i)
                        .map(|(_, new)| changed_ranges(new))
                        .unwrap_or_default();
                    let mut spans = vec![
                        Span::styled(format!("{} │ ", lineno(a.new_lineno)), Style::default().fg(theme::DIMMER)),
                        Span::styled("+ ", Style::default().fg(theme::GREEN).add_modifier(Modifier::BOLD)),
                    ];
                    spans.extend(addition_spans(highlighter, ext, &a.content, &ranges));
                    right_lines.push(Line::from(spans));
                } else {
                    right_lines.push(filler());
                }
            }
        }
    }

    let total_lines = left_lines.len().max(right_lines.len());
    let scroll = app.diff_scroll.min(total_lines.saturating_sub(1));

    let left_block = Block::default()
        .title(Span::styled(" HEAD ", Style::default().fg(theme::RED).add_modifier(Modifier::BOLD)))
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(theme::DIMMER));
    let right_block = Block::default()
        .title(Span::styled(" Working Tree ", Style::default().fg(theme::GREEN).add_modifier(Modifier::BOLD)));

    let hscroll = app.diff_hscroll as u16;
    let left_p = Paragraph::new(left_lines).block(left_block).scroll((scroll as u16, hscroll));
    let right_p = Paragraph::new(right_lines).block(right_block).scroll((scroll as u16, hscroll));

    f.render_widget(left_p, split_chunks[0]);
    f.render_widget(right_p, split_chunks[1]);
    render_diff_scrollbar(f, area, total_lines, scroll);
}
