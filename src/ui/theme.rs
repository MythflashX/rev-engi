use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, BorderType, Borders};

// Black & red theme: crimson accent on a solid near-black canvas.
// BG is painted explicitly so the TUI stays readable on transparent terminals.
pub const BG: Color = Color::Rgb(10, 10, 10);
pub const ACCENT: Color = Color::Rgb(210, 55, 55);
pub const FG: Color = Color::Rgb(222, 222, 215);
pub const DIM: Color = Color::Rgb(125, 125, 120);
pub const DIMMER: Color = Color::Rgb(78, 78, 82);
pub const SEL_BG: Color = Color::Rgb(58, 22, 22);

pub const GREEN: Color = Color::Rgb(125, 195, 125);
pub const RED: Color = Color::Rgb(225, 115, 115);
pub const YELLOW: Color = Color::Rgb(222, 185, 105);
pub const BLUE: Color = Color::Rgb(125, 165, 225);
pub const MAGENTA: Color = Color::Rgb(195, 135, 215);

// Diff backgrounds: subtle base tint for the whole line, strong tint for changed words
pub const ADD_BG: Color = Color::Rgb(26, 38, 28);
pub const ADD_BG_STRONG: Color = Color::Rgb(38, 74, 44);
pub const DEL_BG: Color = Color::Rgb(46, 26, 26);
pub const DEL_BG_STRONG: Color = Color::Rgb(96, 38, 38);

pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn accent() -> Style {
    Style::default().fg(ACCENT)
}

pub fn dim() -> Style {
    Style::default().fg(DIM)
}

pub fn key_hint<'a>(key: &'a str, label: &'a str) -> Vec<Span<'a>> {
    vec![
        Span::styled(key, Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
        Span::styled(format!(" {label}"), dim()),
    ]
}

/// Rounded panel block whose border lights up with the accent color when focused.
pub fn panel<'a>(title: String, focused: bool) -> Block<'a> {
    let border_style = if focused {
        Style::default().fg(ACCENT)
    } else {
        Style::default().fg(DIMMER)
    };
    let title_style = if focused {
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(DIM)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .title(Span::styled(title, title_style))
}
