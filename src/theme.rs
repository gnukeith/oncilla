use super::*;

pub const SKILL: u32 = 0xe492f3;

#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    pub bg: u32,
    pub side: u32,
    pub tile: u32,
    pub line: u32,
    pub text: u32,
    pub soft: u32,
    pub accent: u32,
}
pub const PALETTES: [Palette; 4] = [
    Palette {
        name: "Onyx",
        bg: 0x131314,
        side: 0x0e0e0f,
        tile: 0x202021,
        line: 0x303032,
        text: 0xf0eff0,
        soft: 0xa2a2a8,
        accent: 0x95e4c7,
    },
    Palette {
        name: "Tokyo Night",
        bg: 0x1a1b26,
        side: 0x16161e,
        tile: 0x242638,
        line: 0x343850,
        text: 0xc0caf5,
        soft: 0x959fca,
        accent: 0x7aa2f7,
    },
    Palette {
        name: "Mocha",
        bg: 0x1e1e2e,
        side: 0x181825,
        tile: 0x2a2a3d,
        line: 0x3f4055,
        text: 0xcdd6f4,
        soft: 0xa6adc8,
        accent: 0xcba6f7,
    },
    Palette {
        name: "Nord",
        bg: 0x2e3440,
        side: 0x272d38,
        tile: 0x3b4252,
        line: 0x484f61,
        text: 0xeceff4,
        soft: 0xb0bdcf,
        accent: 0x88c0d0,
    },
];
// GPUI renders and dispatches theme changes on the same UI thread.
thread_local! {static CURRENT: std::cell::Cell<Palette> = const {std::cell::Cell::new(PALETTES[0])};}
pub fn palette() -> Palette {
    CURRENT.get()
}
pub fn apply(index: u32, cx: &mut App) {
    let p = PALETTES.get(index as usize).copied().unwrap_or(PALETTES[0]);
    CURRENT.set(p);
    let theme = Theme::global_mut(cx);
    theme.window_border = transparent_black();
    theme.background = rgb(p.bg).into();
    theme.foreground = rgb(p.text).into();
    theme.muted_foreground = rgb(p.soft).into();
    theme.muted = rgb(p.tile).into();
    theme.input = rgb(p.line).into();
    theme.border = rgb(p.line).into();
    theme.caret = rgb(p.accent).into();
    theme.ring = rgb(p.accent).into();
    theme.primary = rgb(p.accent).into();
    theme.selection = rgba((p.accent << 8) | 0x40).into();
    cx.refresh_windows();
}
