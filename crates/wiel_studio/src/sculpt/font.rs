//! Letters made of straight strokes, like those that are painted on vehicles. They are drawn on a sheet
//! one unit high; their middle is at the origin.

use glam::Vec2;

/// How thick a stroke is, for letters one unit high.
pub const WEIGHT: f32 = 0.17;
const WIDE: f32 = 0.60;
const GAP: f32 = 0.24;

/// Points of a grid 0-4 x 0-6 (from the bottom), as pairs of digits; a space lifts the pen.
fn glyph(c: char) -> &'static str {
    match c {
        'C' => "4536160501103041",
        'F' => "460600 0333",
        'H' => "0006 4046 0343",
        'I' => "2026",
        'J' => "4641301001",
        'K' => "0006 4602 1340",
        'L' => "060040",
        'M' => "0006224640",
        'O' => "160501103041453616",
        'P' => "00063645443303",
        'Q' => "160501103041453616 2240",
        'R' => "00063645443303 2340",
        'T' => "0646 2026",
        'U' => "060110304146",
        'V' => "062046",
        'W' => "0610243046",
        'X' => "0046 0640",
        'Y' => "062346 2320",
        'Z' => "06460040",
        '0' => "160501103041453616",
        '1' => "152620",
        '7' => "064610",
        '-' => "1333",
        '.' => "2020",
        '/' => "0046",
        '+' => "1333 2224",
        _ => "",
    }
}

/// The letters that pass twice through a place or go below the line are written point by point.
fn strokes_of(c: char) -> Vec<Vec<(f32, f32)>> {
    let list: &[&[(i8, i8)]] = match c {
        'A' => &[&[(0, 0), (2, 6), (4, 0)], &[(1, 2), (3, 2)]],
        'B' => &[&[(0, 0), (0, 6), (3, 6), (4, 5), (4, 4), (3, 3), (0, 3)], &[(3, 3), (4, 2), (4, 1), (3, 0), (0, 0)]],
        'D' => &[&[(0, 0), (0, 6), (2, 6), (4, 4), (4, 2), (2, 0), (0, 0)]],
        'E' => &[&[(4, 6), (0, 6), (0, 0), (4, 0)], &[(0, 3), (3, 3)]],
        'G' => &[&[(4, 5), (3, 6), (1, 6), (0, 5), (0, 1), (1, 0), (3, 0), (4, 1), (4, 3), (2, 3)]],
        'S' | '$' => &[&[(4, 5), (3, 6), (1, 6), (0, 5), (0, 4), (1, 3), (3, 3), (4, 2), (4, 1), (3, 0), (1, 0), (0, 1)]],
        'N' => &[&[(0, 0), (0, 6), (4, 0), (4, 6)]],
        '2' => &[&[(0, 5), (1, 6), (3, 6), (4, 5), (4, 4), (0, 0), (4, 0)]],
        '3' => &[&[(0, 5), (1, 6), (3, 6), (4, 5), (4, 4), (3, 3), (4, 2), (4, 1), (3, 0), (1, 0), (0, 1)], &[(1, 3), (3, 3)]],
        '4' => &[&[(3, 0), (3, 6), (0, 2), (4, 2)]],
        '5' => &[&[(4, 6), (0, 6), (0, 3), (3, 3), (4, 2), (4, 1), (3, 0), (1, 0), (0, 1)]],
        '6' => &[&[(4, 5), (3, 6), (1, 6), (0, 5), (0, 1), (1, 0), (3, 0), (4, 1), (4, 2), (3, 3), (0, 3)]],
        '8' => &[&[(1, 3), (0, 4), (0, 5), (1, 6), (3, 6), (4, 5), (4, 4), (3, 3), (1, 3), (0, 2), (0, 1), (1, 0), (3, 0), (4, 1), (4, 2), (3, 3)]],
        '9' => &[&[(0, 1), (1, 0), (3, 0), (4, 1), (4, 5), (3, 6), (1, 6), (0, 5), (0, 4), (1, 3), (4, 3)]],
        '\'' => &[&[(2, 6), (2, 5)]],
        ',' => &[&[(2, 0), (1, -1)]],
        _ => {
            return glyph(c)
                .split(' ')
                .filter(|s| !s.is_empty())
                .map(|s| s.as_bytes().chunks_exact(2).map(|p| ((p[0] - b'0') as f32, (p[1] - b'0') as f32)).collect())
                .collect()
        }
    };
    let mut out: Vec<Vec<(f32, f32)>> = list.iter().map(|l| l.iter().map(|p| (p.0 as f32, p.1 as f32)).collect()).collect();
    if c == '$' {
        out.push(vec![(2.0, 7.0), (2.0, -1.0)]);
    }
    out
}

fn wide(c: char) -> f32 {
    match c {
        ' ' => 0.35,
        'I' | '.' | '\'' | ',' => WEIGHT,
        '1' => 0.32,
        'M' | 'W' => 0.74,
        _ => WIDE,
    }
}

/// How long a text is, when it is one unit high.
pub fn length(text: &str) -> f32 {
    text.chars().map(|c| wide(c) + GAP).sum::<f32>() - GAP
}

/// The strokes of a text one unit high, centered.
pub fn strokes(text: &str) -> Vec<[Vec2; 2]> {
    let mut at = -length(text) * 0.5;
    let mut out = Vec::new();
    for c in text.chars() {
        let w = wide(c);
        let narrow = matches!(c, 'I' | '.' | '\'' | ',');
        let place = |p: (f32, f32)| {
            let u = if narrow { w * 0.5 + (p.0 - 2.0) * 0.1 } else if c == '1' { WEIGHT * 0.5 + (p.0 - 1.0) * (w - WEIGHT) } else { WEIGHT * 0.5 + p.0 / 4.0 * (w - WEIGHT) };
            Vec2::new(at + u, -0.5 + WEIGHT * 0.5 + p.1 / 6.0 * (1.0 - WEIGHT))
        };
        for line in strokes_of(c) {
            for k in line.windows(2) {
                out.push([place(k[0]), place(k[1])]);
            }
        }
        at += w + GAP;
    }
    out
}

/// The outlines of the strokes, with their joints filled: they may lie over each other.
pub fn outlines(text: &str, tall: f32) -> Vec<Vec<Vec2>> {
    let h = WEIGHT * 0.5;
    strokes(text)
        .into_iter()
        .map(|[a, b]| {
            let d = (b - a).normalize_or(Vec2::Y);
            let (s, t) = (d.perp() * h, d * h * 0.42);
            // Ends cut at the corners: the strokes join without steps
            [a - t - s, b + t - s, b + t * 2.2 - s * 0.45, b + t * 2.2 + s * 0.45, b + t + s, a - t + s, a - t * 2.2 + s * 0.45, a - t * 2.2 - s * 0.45]
                .into_iter()
                .map(|p| p * tall)
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_strokes_inside_its_place() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-./$+".chars() {
            let s = strokes(&c.to_string());
            assert!(!s.is_empty(), "{c}");
            let half = length(&c.to_string()) * 0.5 + 0.01;
            assert!(s.iter().flatten().all(|p| p.x.abs() < half && p.y.abs() < 0.65), "{c}: {s:?}");
        }
    }
}
