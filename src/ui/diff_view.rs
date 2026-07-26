use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};
use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::highlighting::{ThemeSet, Style as SynStyle};
use crate::app::{App, Pane};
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
    let title = if let Some(file) = selected_file {
        format!(" Diff: {} ", file.path)
    } else {
        " Diff Viewer ".to_string()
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

    let mut lines: Vec<Line> = Vec::new();

    for hunk in &app.diff_hunks {
        // Hunk Header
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
                    span.style = span.style.bg(Color::Rgb(35, 38, 42)); // Subtle grey background
                    line_spans.push(span);
                }
            } else if line.line_type == LineType::Deletion {
                line_spans.push(Span::styled(
                    line.content.clone(),
                    Style::default().fg(Color::Red).bg(Color::Rgb(55, 15, 15)), // Subtle red background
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
