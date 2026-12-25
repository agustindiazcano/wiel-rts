//! Widgets of the map editor. The list is written again after every frame: the mouse is checked
//! against the same rectangles that are drawn, so what is seen is what can be pressed.
use std::fmt::Write;

use glam::Vec2;

use super::tools::Tool;
use crate::game::custom::dials::Dial;
use crate::game::custom::Set;
use wiel_engine::font::{draw_text, draw_text_centered, measure_width, StackText};
use wiel_engine::renderer::Renderer;

/// Height of the bar at the top and of the line with help at the bottom.
pub const BAR: f32 = 0.046;
pub const FOOT: f32 = 0.032;
/// Where the panel on the right begins.
pub const PANEL: f32 = 0.775;
pub const ROW: f32 = 0.031;
/// Row of tabs.
pub const TABS_H: f32 = 0.036;
const PAD: f32 = 0.005;
const GAP: f32 = 0.0018;
/// Strip for the scroll bar.
const RAIL: f32 = 0.007;
const LETTER: Vec2 = Vec2::new(0.0049, 0.0135);

pub const AMBER: [f32; 4] = [0.95, 0.68, 0.22, 1.0];
pub const PALE: [f32; 4] = [0.84, 0.86, 0.78, 0.97];
const FAINT: [f32; 4] = [0.46, 0.48, 0.42, 0.85];
const BACK: [f32; 4] = [0.05, 0.06, 0.05, 0.92];

/// What a widget does.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Act {
    None,
    Menu,
    Play,
    New,
    Open,
    Save,
    Export,
    Import,
    Undo,
    Redo,
    Copy,
    Paste,
    Turn,
    Delete,
    Name,
    Tab(usize),
    Group(usize),
    Scroll,
    Search,
    Snap,
    Kit(&'static str),
    Mark(&'static str),
    Tool(Tool),
    /// The texture in hand over the whole map.
    Fill,
    Radius,
    Power,
    Set(Set),
    Dial(Dial),
    Hour(f32),
    /// The waves follow the mix of the map.
    UseMix,
    Preset(usize),
    /// Sky and weather of a new map, or its rules.
    Restore(bool),
    Weight(usize),
    From(usize),
    Boss(usize),
    Brief,
    Grow,
    Shrink,
    Deselect,
    Health,
    Gun,
    Mags,
    Grenades,
    Medkits,
    /// Rows of the lists that take the place of the panel.
    Slot(usize),
    File(usize),
    DraftSlot,
    DraftSize,
    DraftShape,
    DraftGround,
    DraftSeed,
    Create,
    Back,
}

impl Act {
    /// Follows the mouse while the button is down.
    pub fn slides(self) -> bool {
        matches!(self, Self::Scroll | Self::Radius | Self::Power | Self::Dial(_) | Self::Weight(_) | Self::From(_) | Self::Health | Self::Mags | Self::Grenades | Self::Medkits)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Look {
    Button,
    Tab,
    Header,
    Caption,
    /// How full it is, 0 to 1.
    Slider(f32),
    Choice,
    Check,
    Swatch([f32; 3]),
    Field,
    /// Scroll bar: place and length of the thumb, 0 to 1.
    Rail(f32, f32),
}

pub struct Widget {
    pub at: Vec2,
    pub size: Vec2,
    pub look: Look,
    pub act: Act,
    pub label: StackText<48>,
    pub value: StackText<24>,
    pub on: bool,
    /// Why it cannot be used now, or nothing.
    pub why: &'static str,
    pub help: &'static str,
}

impl Widget {
    fn new(at: Vec2, size: Vec2, look: Look, act: Act, text: &str) -> Self {
        let mut label = StackText::new();
        let _ = label.write_str(text);
        Self { at, size, look, act, label, value: StackText::new(), on: false, why: "", help: "" }
    }

    pub fn has(&self, p: Vec2) -> bool {
        p.cmpge(self.at).all() && p.cmplt(self.at + self.size).all()
    }

    pub fn on(&mut self, on: bool) -> &mut Self {
        self.on = on;
        self
    }

    pub fn help(&mut self, help: &'static str) -> &mut Self {
        self.help = help;
        self
    }

    /// Off unless `ok`.
    pub fn needs(&mut self, ok: bool, why: &'static str) -> &mut Self {
        if !ok && self.why.is_empty() {
            self.why = why;
        }
        self
    }

    pub fn show(&mut self, value: std::fmt::Arguments) -> &mut Self {
        let _ = self.value.write_fmt(value);
        self
    }

    /// Where the arrows of a choice begin: before the middle of them, the previous value.
    pub fn is_back(&self, x: f32) -> bool {
        self.look == Look::Choice && x > self.at.x + self.size.x * 0.44 && x < self.at.x + self.size.x * 0.56
    }

    fn render(&self, r: &mut Renderer, hover: bool) {
        let (at, size) = (self.at, self.size);
        let off = !self.why.is_empty();
        let hover = hover && !off && self.act != Act::None;
        let face = |on: bool| if on { [0.42, 0.33, 0.10, 0.97] } else if hover { [0.24, 0.27, 0.20, 0.97] } else { [0.13, 0.15, 0.12, 0.96] };
        let ink = if off { FAINT } else if self.on || hover { [1.0; 4] } else { PALE };
        let y = at.y + (size.y - LETTER.y) * 0.5;
        // Letters that fit in a width
        let cut = |text: &str, w: f32| text.len().min(((w / LETTER.x + 0.2) / (measure_width("AA", 1.0) - 1.0)).max(0.0) as usize);
        let left = |r: &mut Renderer, x: f32, w: f32, text: &str, ink| draw_text(r, &text[..cut(text, w)], x, y, LETTER.x, LETTER.y, ink);
        let right = |r: &mut Renderer, x: f32, text: &str, ink| draw_text(r, text, x - measure_width(text, LETTER.x), y, LETTER.x, LETTER.y, ink);
        let (label, value) = (self.label.as_str(), self.value.as_str());
        match self.look {
            Look::Button | Look::Tab => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, face(self.on));
                if self.look == Look::Tab && self.on {
                    r.submit_hud_rect(at.x, at.y + size.y - 0.003, size.x, 0.003, AMBER);
                }
                draw_text_centered(r, &label[..cut(label, size.x - 0.003)], at.x + size.x * 0.5, y, LETTER.x, LETTER.y, ink);
            }
            Look::Header => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, if hover { [0.22, 0.20, 0.12, 0.97] } else { [0.17, 0.16, 0.10, 0.96] });
                left(r, at.x + 0.004, 0.01, if self.on { "-" } else { "+" }, AMBER);
                left(r, at.x + 0.014, size.x - 0.016, label, AMBER);
            }
            Look::Caption => left(r, at.x + 0.002, size.x, label, [0.68, 0.70, 0.62, 0.95]),
            Look::Slider(k) => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, face(false));
                let fill = if off { [0.16, 0.16, 0.14, 0.9] } else { [0.36, 0.29, 0.11, 0.96] };
                r.submit_hud_rect(at.x, at.y, size.x * k.clamp(0.0, 1.0), size.y, fill);
                r.submit_hud_rect(at.x + (size.x - 0.0016) * k.clamp(0.0, 1.0), at.y, 0.0016, size.y, if off { FAINT } else { AMBER });
                left(r, at.x + 0.004, size.x - 0.008 - measure_width(value, LETTER.x), label, ink);
                right(r, at.x + size.x - 0.004, value, if off { FAINT } else { AMBER });
            }
            Look::Choice => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, face(false));
                left(r, at.x + 0.004, size.x * 0.44, label, ink);
                let (from, to) = (at.x + size.x * 0.48, at.x + size.x - 0.005);
                let arrows = if off { FAINT } else { AMBER };
                left(r, from, 0.01, "<", arrows);
                right(r, to, ">", arrows);
                let value = &value[..cut(value, to - from - 0.020)];
                draw_text_centered(r, value, (from + to) * 0.5, y, LETTER.x, LETTER.y, if off { FAINT } else { [1.0; 4] });
            }
            Look::Check => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, face(false));
                r.submit_hud_rect(at.x + 0.004, at.y + 0.008, 0.0085, size.y - 0.016, [0.03, 0.04, 0.03, 1.0]);
                if self.on {
                    r.submit_hud_rect(at.x + 0.0055, at.y + 0.0107, 0.0055, size.y - 0.0214, if off { FAINT } else { AMBER });
                }
                left(r, at.x + 0.017, size.x - 0.019, label, ink);
            }
            Look::Swatch(c) => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, face(self.on));
                r.submit_hud_rect(at.x + 0.003, at.y + 0.005, 0.014, size.y - 0.010, [c[0], c[1], c[2], 1.0]);
                left(r, at.x + 0.021, size.x - 0.022, label, ink);
            }
            Look::Field => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, if self.on { AMBER } else { [0.30, 0.32, 0.26, 0.95] });
                r.submit_hud_rect(at.x + 0.001, at.y + 0.0018, size.x - 0.002, size.y - 0.0036, [0.02, 0.03, 0.02, 1.0]);
                // The end is what is being written
                let from = label.len() - cut(label, size.x - 0.012);
                left(r, at.x + 0.004, size.x, &label[from..], if self.on { [1.0; 4] } else { PALE });
                if self.on {
                    r.submit_hud_rect(at.x + 0.005 + measure_width(&label[from..], LETTER.x), at.y + 0.007, 0.0012, size.y - 0.014, AMBER);
                }
            }
            Look::Rail(from, long) => {
                r.submit_hud_rect(at.x, at.y, size.x, size.y, [0.09, 0.10, 0.08, 0.95]);
                r.submit_hud_rect(at.x + 0.001, at.y + size.y * from, size.x - 0.002, size.y * long, if hover { AMBER } else { [0.45, 0.40, 0.24, 0.95] });
            }
        }
    }
}

/// Writes the widgets of a frame from top to bottom, and keeps those that are on the screen.
pub struct Sheet {
    pub list: Vec<Widget>,
    /// Of the next row, before scrolling.
    y: f32,
    top: f32,
    pub bottom: f32,
    pub scroll: f32,
    /// Takes the changes of what is off the screen.
    spare: Widget,
}

impl Sheet {
    pub fn new(mut list: Vec<Widget>) -> Self {
        list.clear();
        Self { list, y: 0.0, top: 0.0, bottom: 1.0, scroll: 0.0, spare: Widget::new(Vec2::ZERO, Vec2::ZERO, Look::Caption, Act::None, "") }
    }

    /// A widget wherever it is asked for.
    pub fn put(&mut self, at: Vec2, size: Vec2, look: Look, act: Act, label: &str) -> &mut Widget {
        self.list.push(Widget::new(at, size, look, act, label));
        self.list.last_mut().expect("just added")
    }

    /// Rows go from `top` to `bottom` from now on, moved up by `scroll` rows.
    pub fn begin_rows(&mut self, top: f32, bottom: f32, scroll: f32) {
        (self.top, self.y, self.bottom, self.scroll) = (top, top, bottom, scroll * ROW);
    }

    /// Rows that were written.
    pub fn rows(&self) -> f32 {
        (self.y - self.top) / ROW
    }

    /// Column `k` of `n` in this row.
    pub fn cell(&mut self, k: usize, n: usize, look: Look, act: Act, label: &str) -> &mut Widget {
        self.cell_at(self.y, k, n, look, act, label)
    }

    fn cell_at(&mut self, y: f32, k: usize, n: usize, look: Look, act: Act, label: &str) -> &mut Widget {
        let wide = (1.0 - PANEL - PAD * 2.0 - RAIL + GAP) / n as f32;
        let at = Vec2::new(PANEL + PAD + wide * k as f32, y - self.scroll);
        if at.y < self.top - 1e-4 || at.y + ROW > self.bottom + 1e-4 {
            self.spare = Widget::new(at, Vec2::ZERO, look, act, label);
            return &mut self.spare;
        }
        self.put(at, Vec2::new(wide - GAP, ROW - GAP * 1.6), look, act, label)
    }

    pub fn end_row(&mut self) {
        self.y += ROW;
    }

    pub fn row(&mut self, look: Look, act: Act, label: &str) -> &mut Widget {
        self.y += ROW;
        self.cell_at(self.y - ROW, 0, 1, look, act, label)
    }

    pub fn grid<T>(&mut self, columns: usize, items: impl Iterator<Item = T>, mut f: impl FnMut(&mut Self, usize, T)) {
        let mut n = 0;
        for item in items {
            f(self, n % columns, item);
            n += 1;
            if n % columns == 0 {
                self.end_row();
            }
        }
        if n % columns != 0 {
            self.end_row();
        }
    }

    /// Bar on the right that says how much more there is.
    pub fn rail(&mut self) {
        let (seen, all) = (self.bottom - self.top, self.rows() * ROW);
        if all > seen + 1e-3 {
            let (top, from) = (self.top, self.scroll / all);
            self.put(Vec2::new(1.0 - RAIL, top), Vec2::new(RAIL, seen), Look::Rail(from, seen / all), Act::Scroll, "").help("DRAG, OR TURN THE WHEEL OVER THE PANEL");
        }
    }
}

/// Whether the mouse is over the editor and not over the map.
pub fn covers(mouse: Vec2) -> bool {
    mouse.y < BAR || mouse.x > PANEL || mouse.y > 1.0 - FOOT
}

pub fn render(r: &mut Renderer, list: &[Widget], mouse: Vec2, help: &str, state: &str) {
    r.submit_hud_rect(0.0, 0.0, 1.0, BAR, BACK);
    r.submit_hud_rect(PANEL, BAR, 1.0 - PANEL, 1.0 - BAR, BACK);
    r.submit_hud_rect(0.0, 1.0 - FOOT, PANEL, FOOT, BACK);
    let over = list.iter().position(|w| w.has(mouse));
    for (k, w) in list.iter().enumerate() {
        w.render(r, over == Some(k));
    }
    let told = over.map_or("", |k| if list[k].why.is_empty() { list[k].help } else { list[k].why });
    draw_text(r, if told.is_empty() { help } else { told }, 0.008, 1.0 - FOOT + 0.0095, LETTER.x, LETTER.y, if told.is_empty() { PALE } else { AMBER });
    draw_text(r, state, PANEL - 0.008 - measure_width(state, LETTER.x), 1.0 - FOOT + 0.0095, LETTER.x, LETTER.y, AMBER);
}

/// Lines of `text` with up to `most` letters, cut between words where it can be done.
pub fn wrap(text: &str, most: usize) -> impl Iterator<Item = &str> {
    let mut left = text.trim();
    std::iter::from_fn(move || {
        if left.is_empty() {
            return None;
        }
        let cut = if left.len() <= most { left.len() } else { left[..=most].rfind(' ').filter(|&k| k > 0).unwrap_or(most) };
        let line = left[..cut].trim_end();
        left = left[cut..].trim_start();
        Some(line)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_are_cut_between_words() {
        let lines: Vec<&str> = wrap("HOLD THE BRIDGE UNTIL THE TANKS COME", 12).collect();
        assert_eq!(lines, ["HOLD THE", "BRIDGE UNTIL", "THE TANKS", "COME"]);
        assert_eq!(wrap("AAAAAAAAAA", 4).collect::<Vec<_>>(), ["AAAA", "AAAA", "AA"]);
        assert_eq!(wrap("", 4).count(), 0);
    }
}
