pub mod theme;
pub mod header;
pub mod file_list;
pub mod diff_view;
pub mod footer;
pub mod help;

use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::Style,
    widgets::Block,
    Frame,
};
use crate::app::App;
use header::render_header;
use file_list::render_file_list;
use diff_view::{render_diff_view, DiffHighlighter};
use footer::render_footer;
use help::render_help_popup;

pub fn render(f: &mut Frame, app: &App, highlighter: &DiffHighlighter) {
    // Optional opaque base layer ('t' toggles) so the UI stays legible on
    // transparent terminals; otherwise the terminal's own background shows through.
    if app.opaque_bg {
        f.render_widget(
            Block::default().style(Style::default().bg(theme::BG)),
            f.area(),
        );
    }

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Compact header bar
            Constraint::Min(5),    // Main content (Files + Diff)
            Constraint::Length(2), // Borderless status + hints footer
        ])
        .split(f.area());

    render_header(f, app, main_chunks[0]);

    if app.sidebar_collapsed {
        // Folded sidebar (ctrl+b): the diff takes the whole content row.
        render_diff_view(f, app, main_chunks[1], highlighter);
    } else {
        let content_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30), // Left File list (30%)
                Constraint::Percentage(70), // Right Diff view (70%)
            ])
            .split(main_chunks[1]);

        render_file_list(f, app, content_chunks[0]);
        render_diff_view(f, app, content_chunks[1], highlighter);
    }

    render_footer(f, app, main_chunks[2]);

    if app.show_help {
        render_help_popup(f, f.area(), app.opaque_bg);
    }
}
