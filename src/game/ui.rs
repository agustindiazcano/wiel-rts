//! The look of every screen: palette, panels, rows, bars, keys and dialogs. Screens say what they
//! show and where; how it looks is decided here.
use wiel_engine::font;
use wiel_engine::hud::{Color, Icon};
use wiel_engine::renderer::Renderer;

/// Color of a design tool (`0xRRGGBB`) as the linear one of the engine.
pub const fn hex(rgb: u32, a: f32) -> Color {
    const fn linear(byte: u32) -> f32 {
        let c = (byte & 255) as f32 / 255.0;
        c * (c * (c * 0.305_306 + 0.682_171_1) + 0.012_522_9)
    }
    [linear(rgb >> 16), linear(rgb >> 8), linear(rgb), a]
}

pub const INK: Color = hex(0xF6F7F3, 1.0);
pub const DIM: Color = hex(0xC2CFD2, 1.0);
pub const FAINT: Color = hex(0x98AEB4, 1.0);
pub const AMBER: Color = hex(0xD5FF67, 1.0);
pub const CYAN: Color = hex(0x92D7E8, 1.0);
pub const GREEN: Color = hex(0x65F7CB, 1.0);
pub const RED: Color = hex(0xFF817A, 1.0);
pub const DARK: Color = hex(0x080E13, 1.0);
/// Working game title and tagline shown on menus. Replace here when the final brand/logo is chosen.
pub const GAME_TITLE: &str = "WIEL RTS";
pub const GAME_TAGLINE: &str = "ONE SOLDIER, OR THE WHOLE SQUAD";
const LINE: Color = hex(0x809CA4, 0.55);
const GLASS: [Color; 2] = [hex(0x17232B, 0.97), hex(0x0B1117, 0.98)];
/// Roundness of the panels and of what is inside them.
pub const R: f32 = 0.009;
pub const R_SMALL: f32 = 0.004;

pub const fn fade(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}

/// Width of a letter for its height, so that letters keep their shape on any screen.
pub fn letter(r: &Renderer, h: f32) -> f32 {
    h * 0.79 / r.hud_aspect()
}

pub fn width(r: &Renderer, s: &str, h: f32) -> f32 {
    font::measure_width(s, letter(r, h))
}

pub fn text(r: &mut Renderer, s: &str, x: f32, y: f32, h: f32, color: Color) {
    let w = letter(r, h);
    font::draw_text(r, s, x, y, w, h, color);
}

pub fn center(r: &mut Renderer, s: &str, x: f32, y: f32, h: f32, color: Color) {
    let w = width(r, s, h);
    text(r, s, x - w * 0.5, y, h, color);
}

pub fn right(r: &mut Renderer, s: &str, x: f32, y: f32, h: f32, color: Color) {
    let w = width(r, s, h);
    text(r, s, x - w, y, h, color);
}

/// Text that gets smaller when it does not fit in `w`.
pub fn text_in(r: &mut Renderer, s: &str, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let k = (w / width(r, s, h).max(1e-6)).min(1.0);
    let cw = letter(r, h) * k;
    font::draw_text(r, s, x, y, cw, h, color);
}

/// Paragraph cut between words. Returns the height that it took.
pub fn paragraph(r: &mut Renderer, s: &str, x: f32, y: f32, w: f32, h: f32, color: Color) -> f32 {
    let cw = letter(r, h);
    let (mut left, mut at) = (s.trim(), y);
    while !left.is_empty() {
        let fits = font::fit(left, cw, w);
        let cut = if fits == left.len() { fits } else { left[..fits].rfind(' ').filter(|&k| k > 0).unwrap_or(fits.max(1)) };
        font::draw_text(r, left[..cut].trim_end(), x, at, cw, h, color);
        left = left[cut..].trim_start();
        at += h * 1.65;
    }
    at - y
}

/// Darkens the scene behind a window.
pub fn veil(r: &mut Renderer) {
    let (top, bottom) = (hex(0x05080B, 0.72), hex(0x05080B, 0.86));
    r.submit_hud_gradient([0.0, 0.0, 1.0, 1.0], [top, top, bottom, bottom]);
}

/// Darkens the side of the screen where the pages of the menu are.
pub fn curtain(r: &mut Renderer, dark: f32) {
    let (full, half, none) = (hex(0x080E13, 0.97), hex(0x080E13, 0.80 * dark), hex(0x080E13, 0.42 * dark));
    r.submit_hud_gradient([0.0, 0.0, 0.42, 1.0], [full, half, full, half]);
    r.submit_hud_gradient([0.42, 0.0, 0.58, 1.0], [half, none, half, none]);
    let (clear, foot) = (hex(0x080E13, 0.0), hex(0x080E13, 0.75));
    r.submit_hud_gradient([0.0, 0.80, 1.0, 0.20], [clear, clear, foot, foot]);
}

/// Main menu over its live picture: a soft shadow on the left for the words, darker edges, and
/// the rest of the scene left in sight.
pub fn shade(r: &mut Renderer) {
    let ink = |a: f32| hex(0x05080B, a);
    // Left, where the title and the rows are
    r.submit_hud_gradient([0.0, 0.0, 0.30, 1.0], [ink(0.78), ink(0.54), ink(0.82), ink(0.58)]);
    r.submit_hud_gradient([0.30, 0.0, 0.30, 1.0], [ink(0.54), ink(0.0), ink(0.58), ink(0.0)]);
    // Top and bottom edges, like a lens
    r.submit_hud_gradient([0.0, 0.0, 1.0, 0.16], [ink(0.45), ink(0.45), ink(0.0), ink(0.0)]);
    r.submit_hud_gradient([0.0, 0.76, 1.0, 0.24], [ink(0.0), ink(0.0), ink(0.82), ink(0.82)]);
    // And the right one, lightly
    r.submit_hud_gradient([0.86, 0.0, 0.14, 1.0], [ink(0.0), ink(0.32), ink(0.0), ink(0.32)]);
}

/// Window with its shadow.
pub fn panel(r: &mut Renderer, rect: [f32; 4]) {
    r.submit_hud_glow(rect, 0.09, hex(0x000000, 0.60));
    r.submit_hud_round(rect, R, GLASS[0], GLASS[1]);
    let [x, y, w, _] = rect;
    r.submit_hud_rect(x+0.006,y,w-0.012,0.0015,LINE);
}

/// Sunken part of a panel.
pub fn well(r: &mut Renderer, rect: [f32; 4]) {
    r.submit_hud_round(rect, R_SMALL, hex(0x070C10, 0.72), hex(0x10191E, 0.72));
}

/// Dark plate behind what is read during the battle.
pub fn plate(r: &mut Renderer, rect: [f32; 4], a: f32) {
    r.submit_hud_round(rect, R_SMALL, hex(0x131F26, 0.80 * a), hex(0x070E14, 0.88 * a));

}

/// Centered message on its plate.
pub fn notice(r: &mut Renderer, s: &str, y: f32, h: f32, color: Color) {
    let w = width(r, s, h) + 0.030;
    plate(r, [0.5 - w * 0.5, y, w, h * 1.95], color[3]);
    center(r, s, 0.5, y + h * 0.475, h, color);
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Tone {
    Plain,
    /// In use, or bought.
    Active,
    Danger,
}

/// Row of a list or button. Returns the color of its text.
pub fn row(r: &mut Renderer, rect: [f32; 4], tone: Tone, selected: bool) -> Color {
    let [x, y, w, h] = rect;
    let accent = match tone {
        Tone::Plain => AMBER,
        Tone::Active => GREEN,
        Tone::Danger => RED,
    };
    if selected {
        let strong = fade(accent,0.16);
        let soft = fade(accent,0.045);
        r.submit_hud_rect(x,y,w,h,hex(0x101A21,0.97));
        r.submit_hud_gradient(rect,[strong,soft,strong,soft]);
        r.submit_hud_rect(x,y,0.003,h,accent);
        INK
    } else {
        r.submit_hud_rect(x,y+h-0.0014,w,0.0014,fade(LINE,0.42));
        if tone == Tone::Plain { INK } else { accent }
    }
}

/// Button with its text in the middle.
pub fn button(r: &mut Renderer, rect: [f32; 4], s: &str, h: f32, tone: Tone, selected: bool) {
    let color = if selected {
        let accent = match tone { Tone::Danger=>RED, Tone::Active=>GREEN, Tone::Plain=>AMBER };
        r.submit_hud_round(rect,R_SMALL,accent,accent);
        DARK
    } else {
        let fill = hex(0x1E2C35,0.94);
        r.submit_hud_round(rect,R_SMALL,fill,fill);
        match tone {Tone::Plain=>INK, Tone::Danger=>RED, Tone::Active=>GREEN}
    };
    let h = h.min(h*(rect[2]-0.008).max(0.0)/width(r,s,h).max(0.0001));
    center(r, s, rect[0] + rect[2] * 0.5, rect[1] + (rect[3] - h) * 0.5, h, color);
}

/// How full something is, from 0 to 1.
pub fn bar(r: &mut Renderer, [x, y, w, h]: [f32; 4], k: f32, color: Color) {
    r.submit_hud_round([x, y, w, h], h * 0.12, hex(0x05080B, 0.80 * color[3]), hex(0x10171D, 0.80 * color[3]));
    let long = w * k.clamp(0.0, 1.0);
    if long > 1e-4 {
        let deep = [color[0] * 0.55, color[1] * 0.55, color[2] * 0.55, color[3]];
        r.submit_hud_round([x, y, long, h], h * 0.5, color, deep);
    }
}

/// Fixed menu artwork, with the regular label as fallback for variable text.
pub fn heading(r: &mut Renderer, label: &str, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let mut art = &include_bytes!("../../assets/interface/titles.bin")[..];
    while !art.is_empty() {
        let name = art[0] as usize;
        let bytes = u16::from_le_bytes([art[1], art[2]]) as usize * 6;
        let width = u16::from_le_bytes([art[3], art[4]]) as f32;
        let height = art[5] as f32;
        let end = 6 + name + bytes;
        if &art[6..6 + name] == label.as_bytes() {
            let dy = (h / height).min(w * r.hud_aspect() / width);
            let dx = dy / r.hud_aspect();
            for run in art[6 + name..end].chunks_exact(6) {
                let left = u16::from_le_bytes([run[0], run[1]]) as f32;
                let length = u16::from_le_bytes([run[2], run[3]]) as f32;
                r.submit_hud_rect(x + left * dx, y + run[4] as f32 * dy, length * dx, dy, fade(color, run[5] as f32 / 255.0));
            }
            return;
        }
        art = &art[end..];
    }
    text_in(r, label, x, y, w, h, color);
}

/// Main menu brand mark (accent bar, title, tagline) with entrance progress `k` in `0..=1`.
pub fn game_brand(r: &mut Renderer, x: f32, y: f32, k: f32) {
    // A custom wide wordmark built from solid strokes. The W is two joined wedges.
    let a=r.hud_aspect();
    let h=(0.116_f32).min(0.49*a/3.9);
    let u=h/a;
    let ink=fade(INK,k);
    for i in 0..76 {
        let t=i as f32/76.0;
        for p in [0.0,0.61] {
            for d in [p+t*0.30,p+0.61-t*0.30] {
                r.submit_hud_rect(x+u*d,y+t*h,0.264*u,h/76.0+0.00025,ink);
            }
        }
    }
    for (dx,dy,w,t) in [(1.56,0.0,0.26,1.0),(1.94,0.0,0.26,1.0),
        (2.19,0.0,0.57,0.22),(2.19,0.39,0.47,0.21),(2.19,0.78,0.57,0.22),
        (2.88,0.0,0.26,1.0),(3.13,0.78,0.55,0.22)] {
        r.submit_hud_rect(x+dx*u,y+dy*h,w*u,t*h,ink);
    }
    r.submit_hud_round([x+3.79*u,y+0.77*h,0.23*u,0.23*h],0.12*h,fade(AMBER,k),fade(AMBER,k));
    text(r,"R T S   /   0 1",x,y-0.052,0.016,fade(AMBER,k));
    text_in(r,GAME_TAGLINE,x,y+h+0.028,0.39,0.018,fade(DIM,k));
}

/// Centered mission title card with optional callout line (e.g., HOLLOW STATION, THE VAULT).
pub fn mission_title(r: &mut Renderer, title: &str, subtitle: &str, detail: Option<&str>, accent: Color, alpha: f32) {
    if alpha <= 1e-3 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let (clear, bright) = (fade(accent, 0.0), fade(accent, 0.90 * a));
    r.submit_hud_gradient([0.24, 0.362, 0.26, 0.0028], [clear, bright, clear, bright]);
    r.submit_hud_gradient([0.50, 0.362, 0.26, 0.0028], [bright, clear, bright, clear]);
    center(r, title, 0.5, 0.296, 0.054, fade(INK, a));
    center(r, subtitle, 0.5, 0.376, 0.020, fade(accent, a));
    if let Some(note) = detail {
        center(r, note, 0.5, 0.408, 0.0175, fade(RED, a));
    }
}

/// Segmented gauge bar (e.g., exosuit hull and welding gas).
pub fn segments(r: &mut Renderer, [x, y, w, h]: [f32; 4], count: usize, fill: f32, color: Color) {
    r.submit_hud_round([x - 0.002, y - 0.003, w + 0.004, h + 0.006], R_SMALL * 0.6, hex(0x05080B, 0.78), hex(0x131F26, 0.78));
    let n = count.max(1);
    let lit = (fill.clamp(0.0, 1.0) * n as f32).ceil() as usize;
    let step = w / n as f32;
    let seg_w = step * 0.72;
    let deep = [color[0] * 0.65, color[1] * 0.65, color[2] * 0.65, color[3]];
    for k in 0..lit.min(n) {
        r.submit_hud_round([x + step * k as f32, y, seg_w, h], 0.002, color, deep);
    }
}

/// Screen-space objective bracket with distance label.
pub fn waypoint(r: &mut Renderer, p: glam::Vec2, label: &str, color: Color) {
    let aspect = r.hud_aspect();
    let frame = fade(color, 0.85);
    for s in [-1.0f32, 1.0] {
        r.submit_hud_rect(p.x + s * 0.0085 - 0.0008, p.y - 0.010, 0.0016, 0.020, frame);
        r.submit_hud_rect(p.x - 0.0085, p.y + s * 0.010 - 0.0008 * aspect, 0.017, 0.0016 * aspect, frame);
    }
    text(r, label, p.x + 0.012, p.y - 0.0075, 0.0150, fade(color, 0.90));
}

/// Name of a group of rows, with a line up to `x + w`.
pub fn section(r: &mut Renderer, s: &str, x: f32, y: f32, w: f32) {
    text(r, s, x, y, 0.0135, AMBER);
    let from = x + width(r, s, 0.0135) + 0.010;
    line(r, from, y + 0.0062, x + w - from);
}

/// Thin line that fades to the right.
pub fn line(r: &mut Renderer, x: f32, y: f32, w: f32) {
    let (a, b) = (hex(0x8E9FDF, 0.65), hex(0x8E9FDF, 0.0));
    r.submit_hud_gradient([x, y, w, 0.0016], [a, b, a, b]);
}

/// Keys and what they do, one after another from `x`. Returns where they end.
pub fn keys(r: &mut Renderer, list: &[(&str, &str)], x: f32, y: f32, h: f32) -> f32 {
    let mut at = x;
    for &(key, what) in list {
        let w = width(r, key, h) + 0.011;
        let cap = [at, y - h * 0.42, w, h * 1.84];
        r.submit_hud_round(cap, 0.003, fade(INK,0.93), fade(DIM,0.95));
        center(r, key, at + w * 0.5, y, h, DARK);
        at += w + 0.006;
        text(r, what, at, y, h, DIM);
        at += width(r, what, h) + 0.016;
    }
    at - 0.016
}

/// The same during the battle, in the middle of the screen and over a plate.
pub fn keys_over(r: &mut Renderer, list: &[(&str, &str)], x: f32, y: f32, h: f32) {
    let long: f32 = list.iter().map(|&(k, s)| width(r, k, h) + width(r, s, h) + 0.033).sum::<f32>() - 0.016;
    plate(r, [x - long * 0.5 - 0.007, y - h * 0.78, long + 0.014, h * 2.56], 0.85);
    keys(r, list, x - long * 0.5, y, h);
}

/// The same, in the middle of the screen.
pub fn keys_centered(r: &mut Renderer, list: &[(&str, &str)], x: f32, y: f32, h: f32) {
    let long: f32 = list.iter().map(|&(k, s)| width(r, k, h) + width(r, s, h) + 0.033).sum::<f32>() - 0.016;
    keys(r, list, x - long * 0.5, y, h);
}

/// Bands of a cinematic with its caption. `k` is how far they are in.
pub fn letterbox(r: &mut Renderer, k: f32, caption: &str, color: Color) {
    let h = 0.11 * k;
    r.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
    r.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
    center(r, caption, 0.5, 1.0 - h + 0.036, 0.026, fade(color, k));
    if k > 0.6 {
        keys_centered(r, &[("SPACE", "SKIP")], 0.5, 0.047, 0.0140);
    }
}

/// Alert across the screen.
pub fn alert(r: &mut Renderer, title: &str, what: &str, color: Color) {
    let a = color[3];
    let (side, mid) = (fade(color, 0.0), [color[0] * 0.20, color[1] * 0.20, color[2] * 0.20, 0.86 * a]);
    for (x, colors) in [(0.0, [side, mid, side, mid]), (0.5, [mid, side, mid, side])] {
        r.submit_hud_gradient([x, 0.170, 0.5, 0.125], colors);
        for y in [0.170, 0.292] {
            r.submit_hud_gradient([x, y, 0.5, 0.0032], colors.map(|c| [color[0], color[1], color[2], if c[3] > 0.0 { a } else { 0.0 }]));
        }
    }
    center(r, title, 0.5, 0.190, 0.046, color);
    center(r, what, 0.5, 0.252, 0.026, fade(INK, a));
}

/// Where the buttons of a dialog are, the one that backs out first.
pub const ANSWERS: [[f32; 4]; 2] = [[0.345, 0.545, 0.145, 0.052], [0.510, 0.545, 0.145, 0.052]];

pub struct Dialog<'a> {
    pub icon: Icon,
    pub title: &'a str,
    pub text: &'a str,
    /// The one that backs out, and the one that goes ahead.
    pub answers: [&'a str; 2],
    pub danger: bool,
    /// Answer under the cursor.
    pub chosen: usize,
}

impl Dialog<'_> {
    pub fn render(&self, r: &mut Renderer) {
        veil(r);
        panel(r, [0.315, 0.345, 0.370, 0.285]);
        let accent = if self.danger { RED } else { AMBER };
        let tall = 0.046;
        let wide = tall / r.hud_aspect();
        let badge = [0.342, 0.380, wide * 1.55, tall * 1.55];
        r.submit_hud_round(badge, 0.012, fade(accent, 0.24), fade(accent, 0.12));
        r.submit_hud_icon(self.icon, [badge[0] + wide * 0.275, badge[1] + tall * 0.275, wide, tall], accent);
        let x = badge[0] + badge[2] + 0.016;
        text_in(r, self.title, x, 0.386, 0.662 - x, 0.026, INK);
        paragraph(r, self.text, x, 0.428, 0.662 - x, 0.0160, DIM);
        for (k, s) in self.answers.into_iter().enumerate() {
            button(r, ANSWERS[k], s, 0.0185, if k == 1 && self.danger { Tone::Danger } else { Tone::Plain }, self.chosen == k);
        }
    }
}

/// Answer of a dialog under the mouse.
pub fn answer_at(mouse: (f32, f32)) -> Option<usize> {
    ANSWERS.iter().position(|&[x, y, w, h]| (x..x + w).contains(&mouse.0) && (y..y + h).contains(&mouse.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_go_from_the_design_tool_to_linear() {
        assert!(hex(0x000000, 0.5) == [0.0, 0.0, 0.0, 0.5]);
        let white = hex(0xFFFFFF, 1.0);
        assert!(white[..3].iter().all(|c| (c - 1.0).abs() < 1e-3));
        // sRGB 128 is 0.216 in linear
        assert!((hex(0x800000, 1.0)[0] - 0.216).abs() < 0.004);
    }

    #[test]
    fn the_answers_of_a_dialog_do_not_touch() {
        assert_eq!(answer_at((0.40, 0.57)), Some(0));
        assert_eq!(answer_at((0.50, 0.57)), None);
        assert_eq!(answer_at((0.58, 0.57)), Some(1));
    }
}
