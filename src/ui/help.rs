use ratatui::{
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph},
    Frame,
};
use crate::ui::theme;

fn section(title: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!("  {}", title),
        Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
    ))
}

fn binding(key: &str, desc: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {:<12}", key), Style::default().fg(theme::FG).add_modifier(Modifier::BOLD)),
        Span::styled(desc.to_string(), theme::dim()),
    ])
}

pub fn render_help_popup(f: &mut Frame, area: Rect, opaque_bg: bool) {
    let popup_area = centered_fixed(58, 36, area);

    f.render_widget(Clear, popup_area);

    let help_text = vec![
        section("Review"),
        binding("space / m", "Mark item reviewed & advance"),
        binding("F", "Flag item for attention"),
        binding("n", "Jump to next unreviewed item"),
        Line::from(""),
        section("History"),
        binding("g / L", "Toggle commit history / working tree"),
        binding("enter", "Open commit's changed files"),
        binding("esc", "Back to the commit list"),
        Line::from(""),
        section("Navigate"),
        binding("j / k", "Move down / up"),
        binding("h / l", "Scroll diff left / right (0 resets)"),
        binding("[ / ]", "Previous / next change hunk"),
        binding("Home / G", "Jump to top / bottom"),
        binding("ctrl+d / u", "Half page down / up"),
        binding("; / tab", "Switch pane focus"),
        binding("ctrl+b", "Fold the file sidebar away / back"),
        binding("mouse", "Wheel scrolls · click focuses"),
        Line::from(""),
        section("View"),
        binding("- / +", "Terminal font size down / up (kitty)"),
        binding("< / >", "Widen / tighten diff context"),
        binding("f", "Toggle full file / changed hunks only"),
        binding("v", "Toggle unified / split diff"),
        binding("t", "Toggle transparent / black background"),
        binding("/", "Filter files"),
        binding("r", "Refresh git status"),
        Line::from(""),
        section("Other"),
        binding("?", "Toggle this help"),
        binding("q / ctrl+c", "Quit"),
    ];

    let block = Block::default()
        .title(Span::styled(
            " ◆ Keybindings ",
            Style::default().fg(theme::ACCENT).add_modifier(Modifier::BOLD),
        ))
        .title_bottom(Line::from(Span::styled(" esc to close ", theme::dim())).alignment(Alignment::Right))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme::accent())
        .padding(Padding::vertical(1));

    let mut paragraph = Paragraph::new(help_text)
        .block(block)
        .alignment(Alignment::Left);
    if opaque_bg {
        paragraph = paragraph.style(Style::default().bg(theme::BG));
    }

    f.render_widget(paragraph, popup_area);
}

fn centered_fixed(width: u16, height: u16, r: Rect) -> Rect {
    let w = width.min(r.width);
    let h = height.min(r.height);
    Rect {
        x: r.x + (r.width - w) / 2,
        y: r.y + (r.height - h) / 2,
        width: w,
        height: h,
    }
}
