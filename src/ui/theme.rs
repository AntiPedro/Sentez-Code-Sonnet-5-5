//! Sentez teması: siyah-beyaz, ferah. Vurgu yalnızca diff/hata gibi anlam taşıyan yerlerde.

use ratatui::style::{Color, Modifier, Style};

pub const MUTED: Color = Color::Indexed(245);
pub const DIM: Color = Color::Indexed(240);
pub const OK: Color = Color::Indexed(114);
pub const ERR: Color = Color::Indexed(203);
pub const WARN: Color = Color::Indexed(179);
pub const CODE_FG: Color = Color::Indexed(251);
pub const CODE_BG: Color = Color::Indexed(237);

pub fn base() -> Style {
    Style::default()
}
pub fn bold() -> Style {
    Style::default().add_modifier(Modifier::BOLD)
}
pub fn muted() -> Style {
    Style::default().fg(MUTED)
}
pub fn dim() -> Style {
    Style::default().fg(DIM)
}
pub fn italic_muted() -> Style {
    Style::default().fg(MUTED).add_modifier(Modifier::ITALIC)
}
pub fn err() -> Style {
    Style::default().fg(ERR)
}
pub fn ok() -> Style {
    Style::default().fg(OK)
}
pub fn warn() -> Style {
    Style::default().fg(WARN)
}
pub fn code() -> Style {
    Style::default().fg(CODE_FG).bg(CODE_BG)
}
