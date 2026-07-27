use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::highlighting::{ThemeSet, Style as SynStyle};
use crate::app::{App, Pane, DiffViewMode};
use crate::git::LineType;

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
    let fg = Color::Rgb(style.foreground.r, style.foreground.g, style.foreground.b);
    Span::styled(content, Style::default().fg(fg))
}

pub fn render_diff_view(f: &mut Frame, app: &App, area: Rect, highlighter: &DiffHighlighter) {
    let is_focused = app.active_pane == Pane::Diff;
    let border_color = if is_focused { Color::Cyan } else { Color::DarkGray };

    let selected_file = app.selected_file();
    let mode_str = match app.diff_mode {
        DiffViewMode::Unified => "UNIFIED",
        DiffViewMode::Split => "SIDE-BY-SIDE SPLIT",
    };

    let title = if let Some(file) = selected_file {
        format!(" Diff [{}] : {} ", mode_str, file.path)
    } else {
        format!(" Diff Viewer [{}] ", mode_str)
    };

    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(if is_focused { Color::Cyan } else { Color::Gray }).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    if app.diff_hunks.is_empty() {
        let msg = if let Some(file) = selected_file {
            format!("No changes to display for {} (file may be binary or empty)", file.path)
        } else {
            "Select a file from the sidebar to view diff".to_string()
        };
        let empty_msg = Paragraph::new(Span::styled(
            msg,
            Style::default().fg(Color::DarkGray),
        ))
        .block(block);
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
        lines.push(Line::from(vec![Span::styled(
            format!("─── {} ───", hunk.header),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )]));

        for line in &hunk.lines {
            let old_str = line.old_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());
            let new_str = line.new_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());

            let line_num_span = Span::styled(
                format!("{} {} │ ", old_str, new_str),
                Style::default().fg(Color::DarkGray),
            );

            let (prefix, prefix_style) = match line.line_type {
                LineType::Addition => ("+ ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                LineType::Deletion => ("- ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                LineType::Context => ("  ", Style::default().fg(Color::DarkGray)),
                LineType::Header => ("@@ ", Style::default().fg(Color::Yellow)),
            };

            let mut line_spans = vec![line_num_span, Span::styled(prefix, prefix_style)];

            if line.line_type == LineType::Addition {
                let code_spans = highlighter.highlight_line(ext, &line.content);
                for mut span in code_spans {
                    span.style = span.style.bg(Color::Rgb(35, 38, 42));
                    line_spans.push(span);
                }
            } else if line.line_type == LineType::Deletion {
                line_spans.push(Span::styled(
                    line.content.clone(),
                    Style::default().fg(Color::Red).bg(Color::Rgb(55, 15, 15)),
                ));
            } else {
                let code_spans = highlighter.highlight_line(ext, &line.content);
                line_spans.extend(code_spans);
            }

            lines.push(Line::from(line_spans));
        }
    }

    let total_lines = lines.len();
    let scroll = app.diff_scroll.min(total_lines.saturating_sub(1)) as u16;

    let paragraph = Paragraph::new(lines)
        .block(block)
        .scroll((scroll, 0));

    f.render_widget(paragraph, area);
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

    for hunk in &app.diff_hunks {
        left_lines.push(Line::from(Span::styled(
            format!("─── OLD: {} ───", hunk.header),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        right_lines.push(Line::from(Span::styled(
            format!("─── NEW: {} ───", hunk.header),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));

        let mut idx = 0;
        while idx < hunk.lines.len() {
            let line = &hunk.lines[idx];
            if line.line_type == LineType::Context || line.line_type == LineType::Header {
                let old_str = line.old_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());
                let new_str = line.new_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());

                let left_num = Span::styled(format!("{} │ ", old_str), Style::default().fg(Color::DarkGray));
                let right_num = Span::styled(format!("{} │ ", new_str), Style::default().fg(Color::DarkGray));

                let left_code = highlighter.highlight_line(ext, &line.content);
                let right_code = highlighter.highlight_line(ext, &line.content);

                let mut left_spans = vec![left_num, Span::raw("  ")];
                left_spans.extend(left_code);
                left_lines.push(Line::from(left_spans));

                let mut right_spans = vec![right_num, Span::raw("  ")];
                right_spans.extend(right_code);
                right_lines.push(Line::from(right_spans));

                idx += 1;
            } else {
                // Collect block of deletions and additions
                let mut deletions = Vec::new();
                let mut additions = Vec::new();

                while idx < hunk.lines.len() {
                    let cur = &hunk.lines[idx];
                    if cur.line_type == LineType::Deletion {
                        deletions.push(cur);
                        idx += 1;
                    } else if cur.line_type == LineType::Addition {
                        additions.push(cur);
                        idx += 1;
                    } else {
                        break;
                    }
                }

                let max_len = deletions.len().max(additions.len());
                for i in 0..max_len {
                    // Left (Old / Deletion)
                    if i < deletions.len() {
                        let d = deletions[i];
                        let num_str = d.old_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());
                        let num_span = Span::styled(format!("{} │ ", num_str), Style::default().fg(Color::DarkGray));
                        let prefix_span = Span::styled("- ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD));
                        let content_span = Span::styled(d.content.clone(), Style::default().fg(Color::Red).bg(Color::Rgb(55, 15, 15)));
                        left_lines.push(Line::from(vec![num_span, prefix_span, content_span]));
                    } else {
                        left_lines.push(Line::from(vec![Span::styled("    │ ", Style::default().fg(Color::DarkGray))]));
                    }

                    // Right (New / Addition)
                    if i < additions.len() {
                        let a = additions[i];
                        let num_str = a.new_lineno.map(|n| format!("{:>4}", n)).unwrap_or_else(|| "    ".into());
                        let num_span = Span::styled(format!("{} │ ", num_str), Style::default().fg(Color::DarkGray));
                        let prefix_span = Span::styled("+ ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD));
                        let code_spans = highlighter.highlight_line(ext, &a.content);
                        let mut right_spans = vec![num_span, prefix_span];
                        for mut span in code_spans {
                            span.style = span.style.bg(Color::Rgb(35, 38, 42));
                            right_spans.push(span);
                        }
                        right_lines.push(Line::from(right_spans));
                    } else {
                        right_lines.push(Line::from(vec![Span::styled("    │ ", Style::default().fg(Color::DarkGray))]));
                    }
                }
            }
        }
    }

    let total_lines = left_lines.len().max(right_lines.len());
    let scroll = app.diff_scroll.min(total_lines.saturating_sub(1)) as u16;

    let left_block = Block::default().title(Span::styled(" HEAD (Old) ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))).borders(Borders::RIGHT).border_style(Style::default().fg(Color::DarkGray));
    let right_block = Block::default().title(Span::styled(" Working Tree (New) ", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));

    let left_p = Paragraph::new(left_lines).block(left_block).scroll((scroll, 0));
    let right_p = Paragraph::new(right_lines).block(right_block).scroll((scroll, 0));

    f.render_widget(left_p, split_chunks[0]);
    f.render_widget(right_p, split_chunks[1]);
}
