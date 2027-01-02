// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brackets, roots, braces, arrows and marks for Zehin's own face. They are drawn to the
//! size a formula needs, so there are no steps between sizes and no pieces to join, and
//! the stroke stays that of the letters. Everything returns None for the KaTeX fonts.

use crate::layout_box::{BoxContent, LayoutBox};
use crate::layout_options::LayoutOptions;
use ratex_font::zehin::{on, strokes};
use ratex_font::{get_char_metrics, FontId};
use ratex_parser::parse_node::{Mode, ParseNode};
use ratex_types::PathCommand;

/// A letter the parser takes apart or sets upright, although Zehin Math has it in one piece:
/// the ş of i_{şəbəkə} leans like the letters around it and keeps its own cedilla.
pub(crate) fn whole_letter(node: &ParseNode) -> Option<(char, Mode)> {
    if !on() {
        return None;
    }
    let single = |text: &str| {
        let mut letters = text.chars();
        letters.next().filter(|_| letters.next().is_none())
    };
    match node {
        ParseNode::TextOrd { text, .. } | ParseNode::MathOrd { text, .. } => {
            let c = single(text)?;
            matches!(c, 'ə' | 'Ə' | 'ı').then_some((c, Mode::Math))
        }
        ParseNode::Accent { label, base, mode, .. } => {
            let (ParseNode::TextOrd { text, .. } | ParseNode::MathOrd { text, .. }) = &**base
            else {
                return None;
            };
            let c = match (label.as_str(), single(text)?) {
                ("\\c", 'c') => 'ç',
                ("\\c", 'C') => 'Ç',
                ("\\c", 's') => 'ş',
                ("\\c", 'S') => 'Ş',
                ("\\breve" | "\\u", 'g') => 'ğ',
                ("\\breve" | "\\u", 'G') => 'Ğ',
                ("\\dot" | "\\.", 'I') => 'İ',
                ("\\ddot" | "\\\"", 'o') => 'ö',
                ("\\ddot" | "\\\"", 'O') => 'Ö',
                ("\\ddot" | "\\\"", 'u') => 'ü',
                ("\\ddot" | "\\\"", 'U') => 'Ü',
                _ => return None,
            };
            Some((c, *mode))
        }
        _ => None,
    }
}

/// An outline in em with y pointing up.
#[derive(Default)]
struct Outline(Vec<PathCommand>);

type Point = (f64, f64);

impl Outline {
    fn to(&mut self, (x, y): Point) -> &mut Self {
        self.0.push(PathCommand::MoveTo { x, y });
        self
    }
    fn line(&mut self, points: &[Point]) -> &mut Self {
        self.0
            .extend(points.iter().map(|&(x, y)| PathCommand::LineTo { x, y }));
        self
    }
    fn curve(&mut self, (x1, y1): Point, (x2, y2): Point, (x, y): Point) -> &mut Self {
        self.0.push(PathCommand::CubicTo { x1, y1, x2, y2, x, y });
        self
    }
    fn close(&mut self) -> &mut Self {
        self.0.push(PathCommand::Close);
        self
    }
    fn shape(&mut self, points: &[Point]) -> &mut Self {
        self.to(points[0]).line(&points[1..]).close()
    }
    fn bar(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> &mut Self {
        self.shape(&[(x0, y0), (x0, y1), (x1, y1), (x1, y0)])
    }
    fn map(self, f: impl Fn(Point) -> Point) -> Vec<PathCommand> {
        use PathCommand::*;
        let two = |x, y| f((x, y));
        self.0
            .into_iter()
            .map(|c| match c {
                MoveTo { x, y } => {
                    let (x, y) = two(x, y);
                    MoveTo { x, y }
                }
                LineTo { x, y } => {
                    let (x, y) = two(x, y);
                    LineTo { x, y }
                }
                QuadTo { x1, y1, x, y } => {
                    let ((x1, y1), (x, y)) = (two(x1, y1), two(x, y));
                    QuadTo { x1, y1, x, y }
                }
                CubicTo { x1, y1, x2, y2, x, y } => {
                    let ((x1, y1), (x2, y2), (x, y)) = (two(x1, y1), two(x2, y2), two(x, y));
                    CubicTo { x1, y1, x2, y2, x, y }
                }
                Close => Close,
            })
            .collect()
    }
}

/// Height of Archivo's own brackets. Up to a little over it they are used as they are.
const NATURAL: f64 = 0.893;

/// A bracket for content of this height, centred on the middle line.
pub(crate) fn delimiter(
    delim: &str,
    wanted: f64,
    exact: bool,
    options: &LayoutOptions,
) -> Option<LayoutBox> {
    if !on() {
        return None;
    }
    let (kind, code) = match delim {
        "(" | "\\lparen" | "\u{27EE}" | "\\lgroup" => ('(', 0x28),
        ")" | "\\rparen" | "\u{27EF}" | "\\rgroup" => (')', 0x29),
        "[" | "\\lbrack" => ('[', 0x5B),
        "]" | "\\rbrack" => (']', 0x5D),
        "\\{" | "\\lbrace" => ('{', 0x7B),
        "\\}" | "\\rbrace" => ('}', 0x7D),
        "<" | "\\lt" | "\\langle" | "\u{27E8}" => ('<', 0x27E8),
        ">" | "\\gt" | "\\rangle" | "\u{27E9}" => ('>', 0x27E9),
        "|" | "\\vert" | "\\lvert" | "\\rvert" => ('|', 0x2223),
        "\\|" | "\\Vert" | "\\lVert" | "\\rVert" | "\u{2016}" => ('D', 0x2225),
        "\\lfloor" | "\u{230A}" => ('l', 0x230A),
        "\\rfloor" | "\u{230B}" => ('r', 0x230B),
        "\\lceil" | "\u{2308}" => ('L', 0x2308),
        "\\rceil" | "\u{2309}" => ('R', 0x2309),
        "/" => ('/', 0x2F),
        "\\\\" | "\\backslash" => ('\\', 0x5C),
        _ => return None,
    };
    let axis = options.metrics().axis_height;
    if !exact && wanted <= NATURAL * 1.14 {
        let m = get_char_metrics(FontId::MainRegular, code)?;
        return Some(LayoutBox {
            width: m.width,
            height: m.height,
            depth: m.depth,
            content: BoxContent::Glyph {
                font_id: FontId::MainRegular,
                char_code: code,
            },
            color: options.color,
        });
    }
    let h = wanted.max(NATURAL);
    let (outline, width) = bracket(kind, h);
    let (top, mirrored) = (axis + h / 2.0, matches!(kind, ')' | ']' | '}' | '>' | 'r' | 'R'));
    let commands = outline.map(|(x, y)| (if mirrored { width - x } else { x }, -(top - h + y)));
    Some(LayoutBox {
        width,
        height: top,
        depth: h - top,
        content: BoxContent::SvgPath {
            commands,
            fill: true,
        },
        color: options.color,
    })
}

/// The left form of a bracket of height h from y = 0 up, and its width.
fn bracket(kind: char, h: f64) -> (Outline, f64) {
    let p = strokes();
    let mut o = Outline::default();
    let more = (h / NATURAL - 1.0).max(0.0);
    // Tall brackets get a slightly stronger stroke, as display letters do.
    let t = p.heavy * (1.0 + 0.09 * more.min(3.0));
    let level = p.level * (1.0 + 0.06 * more.min(3.0));
    let width = match kind {
        '(' | ')' => {
            let side = 0.07;
            let dx = 0.176 + 0.085 * more.min(3.2);
            let end = t * 0.62;
            let (x0, x1, m) = (side, side + dx, h / 2.0);
            let half = |o: &mut Outline, up: f64| {
                let y = |v: f64| m + up * v * m;
                // Outside from the end to the middle; inside back again.
                (
                    o.0.len(),
                    [(x1 - 0.64 * dx, y(0.725)), (x0, y(0.365)), (x0, y(0.0))],
                    {
                        let (a, b) = (x1 + end, x0 + t * 0.95);
                        [(b, y(0.24)), (a - 0.365 * (a - b), y(0.818)), (a, y(1.0))]
                    },
                )
            };
            let (_, top_out, top_in) = half(&mut o, 1.0);
            let (_, low_out, low_in) = half(&mut o, -1.0);
            o.to((x1, h))
                .curve(top_out[0], top_out[1], top_out[2])
                .curve(low_out[1], low_out[0], (x1, 0.0))
                .line(&[low_in[2]])
                .curve(low_in[1], low_in[0], (x0 + t * 0.95, m))
                .curve(top_in[0], top_in[1], top_in[2])
                .close();
            x1 + end + 0.055
        }
        '[' | ']' | 'l' | 'r' | 'L' | 'R' => {
            let (x0, x1) = (0.085, 0.085 + 0.19 + 0.03 * more.min(4.0));
            let arm = level * 0.86;
            o.bar(x0, 0.0, x0 + t * 0.9, h);
            if !matches!(kind, 'L' | 'R') {
                o.bar(x0, 0.0, x1, arm);
            }
            if !matches!(kind, 'l' | 'r') {
                o.bar(x0, h - arm, x1, h);
            }
            x1 + 0.055
        }
        '{' | '}' => {
            brace(&mut o, h);
            0.375 + 0.04 * more.min(4.0)
        }
        '<' | '>' => {
            let (x0, x1, m) = (0.07, 0.07 + 0.19 + 0.08 * more.min(3.2), h / 2.0);
            let k = level * 1.02 * ((x1 - x0).hypot(m) / m);
            o.shape(&[
                (x1, h),
                (x0, m),
                (x1, 0.0),
                (x1 + k, 0.0),
                (x0 + k, m),
                (x1 + k, h),
            ]);
            x1 + k + 0.045
        }
        '|' => {
            o.bar(0.095, 0.0, 0.095 + level, h);
            0.19 + level
        }
        'D' => {
            o.bar(0.08, 0.0, 0.08 + level, h);
            o.bar(0.19 + level, 0.0, 0.19 + 2.0 * level, h);
            0.27 + 2.0 * level
        }
        _ => {
            let (run, k) = (0.30 * h, level * 1.06);
            let mut line = [(0.02, 0.0), (0.02 + run, h), (0.02 + run + k, h), (0.02 + k, 0.0)];
            if kind == '\\' {
                for q in &mut line {
                    q.1 = h - q.1;
                }
            }
            o.shape(&line);
            run + k + 0.04
        }
    };
    (o, width)
}

/// A left brace of height h. Only its straight parts grow.
fn brace(o: &mut Outline, h: f64) {
    let p = strokes();
    let more = (h / NATURAL - 1.0).max(0.0);
    let s = (1.0 + 0.13 * more).min(1.5);
    // Archivo's brace is 0.073 thick at weight 400, where its stem is 0.088.
    let fat = (p.stem - 0.088) * 0.8 + 0.004 * more.min(3.0);
    let reach = h / 2.0;
    let knee = 0.1005 * s;
    let hook = reach - 0.132 * s;
    let (x0, out, inn, end) = (0.045 * s, 0.130 * s, 0.130 * s + 0.077 + fat, 0.300 * s);
    let tip = 0.0425 + fat * 0.45;
    let arm = 0.056 + fat * 0.75;
    let m = h / 2.0;
    let outer = |up: f64| {
        let y = move |v: f64| m + up * v;
        (
            [(x0 + 0.050 * s, y(tip)), (out, y(tip + 0.018 * s)), (out, y(tip + knee * 0.62))],
            (out, y(hook)),
            [(out, y(hook + 0.088 * s)), (out + 0.060 * s, y(reach)), (end, y(reach))],
        )
    };
    let inner = |up: f64| {
        let y = move |v: f64| m + up * v;
        (
            [(inn + 0.055 * s, y(reach - arm)), (inn + 0.004, y(hook + 0.062 * s)), (inn + 0.004, y(hook))],
            (inn - 0.003, y(tip + knee * 0.62)),
            [(inn - 0.005, y(tip * 0.72)), (out + 0.018 * s, y(0.004)), (x0 + 0.057 * s, y(0.004))],
        )
    };
    let (a, b, c) = outer(1.0);
    let (d, e, f) = inner(1.0);
    o.to((x0, m + tip)).curve(a[0], a[1], a[2]).line(&[b]);
    o.curve(c[0], c[1], c[2]).line(&[(end, h - arm)]);
    o.curve(d[0], d[1], d[2]).line(&[e]).curve(f[0], f[1], f[2]);
    let (a, b, c) = outer(-1.0);
    let (d, e, f) = inner(-1.0);
    o.line(&[f[2]]).curve(f[1], f[0], e).line(&[d[2]]);
    o.curve(d[1], d[0], (end, arm)).line(&[(end, 0.0)]);
    o.curve(c[1], c[0], b).line(&[a[2]]).curve(a[1], a[0], (x0, m - tip));
    o.close();
}

/// A root sign stands a little below its content and never gets lower than this.
pub(crate) fn surd_height(wanted: f64) -> f64 {
    (wanted + 0.05).max(0.92)
}

pub(crate) fn surd_width(h: f64) -> f64 {
    0.53 + 0.075 * (h - 0.92).clamp(0.0, 2.4)
}

/// Where the index of a root stands: room before the sign, left edge from the sign, baseline.
pub(crate) fn root_index(width: f64, h: f64, depth: f64) -> Option<(f64, f64, f64)> {
    let over = 0.20;
    let more = (h - 0.92).clamp(0.0, 2.4);
    let knee = (h * 0.56).min(0.56 + 0.22 * more);
    on().then(|| ((width - over).max(0.0), over - width, knee - depth + 0.07))
}

/// The root sign without its bar: y = 0 is the upper edge of the bar, downwards.
pub(crate) fn surd(width: f64, h: f64, rule: f64, scale: f64) -> Option<Vec<PathCommand>> {
    if !on() {
        return None;
    }
    let p = strokes();
    let more = (h - 0.92).clamp(0.0, 2.4);
    // The content starts a little after the corner.
    let top = width - 0.045;
    let mut o = Outline::default();
    let knee = (h * 0.56).min(0.56 + 0.22 * more);
    let down = p.heavy * (1.06 + 0.07 * more);
    let up = rule * 1.12;
    let (left, turn, foot) = (0.035, 0.125, top * 0.50);
    let low = foot + down * 0.62;
    // A short start, the strong stroke down, the light one up to the bar.
    o.shape(&[
        (left, knee - 0.075),
        (turn + down * 0.42, knee),
        (turn + down * 0.42 + 0.01, knee - rule * 1.25),
        (left + 0.022, knee - 0.075 - rule * 1.05),
    ]);
    o.shape(&[
        (turn, knee - 0.018),
        (turn + down * 0.42, knee),
        (turn + down * 0.98, knee),
        (low, 0.0),
        (low - down * 0.98, 0.0),
    ]);
    o.shape(&[
        (low - up * 1.15, 0.0),
        (top - up, h),
        (width + 0.002, h),
        (width + 0.002, h - rule),
        (top, h - rule),
        (low, 0.0),
    ]);
    Some(o.map(|(x, y)| (x * scale, (h - y) * scale)))
}

/// A mark over a letter, drawn in the font where it belongs over an x.
pub(crate) fn accent(
    code: u32,
    body: LayoutBox,
    skew: f64,
    options: &LayoutOptions,
) -> Option<LayoutBox> {
    let m = get_char_metrics(FontId::MainRegular, code)?;
    if !on() || m.height < 0.55 {
        return None;
    }
    let mark = LayoutBox {
        width: m.width,
        height: m.height,
        depth: 0.0,
        content: BoxContent::Glyph {
            font_id: FontId::MainRegular,
            char_code: code,
        },
        color: options.color,
    };
    let raise = (body.height - options.metrics().x_height).max(0.0);
    let skew = match &body.content {
        BoxContent::HBox(parts) if parts.len() > 1 => 0.06,
        BoxContent::Accent { base, skew, .. } if matches!(base.content, BoxContent::Glyph { .. }) => *skew,
        _ => skew,
    };
    // The list maker lowers a mark by what it has above 0.35 em.
    Some(LayoutBox {
        width: body.width,
        height: body.height.max(raise + m.height),
        depth: body.depth,
        content: BoxContent::Accent {
            clearance: raise + m.height - m.height.min(0.35),
            base: Box::new(body),
            accent: Box::new(mark),
            skew,
            is_below: false,
            under_gap_em: 0.0,
        },
        color: options.color,
    })
}

/// Hats and waves as wide as what they cover, from y = 0 down, and the room they take.
pub(crate) fn wide_accent(label: &str, w: f64) -> Option<(Vec<PathCommand>, f64)> {
    if !on() {
        return None;
    }
    let t = strokes().level * 0.84;
    let mut o = Outline::default();
    let (low, high) = (0.06, 0.06 + 0.07 + 0.075 * w.min(3.0) + t);
    match label {
        "\\widehat" | "\\widecheck" => {
            let y = |v: f64| if label == "\\widehat" { v } else { low + high - v };
            o.shape(&[
                (0.0, y(low + t)),
                (w / 2.0, y(high)),
                (w, y(low + t)),
                (w, y(low)),
                (w / 2.0, y(high - t)),
                (0.0, y(low)),
            ]);
        }
        "\\widetilde" | "\\utilde" => {
            let (a, b) = (low, high - t);
            let m = (a + b) / 2.0;
            o.to((0.0, a + t))
                .curve((w * 0.14, b + t), (w * 0.31, b + t), (w * 0.5, m + t))
                .curve((w * 0.69, a + t), (w * 0.86, a + t), (w, b + t))
                .line(&[(w, b)])
                .curve((w * 0.86, a), (w * 0.69, a), (w * 0.5, m))
                .curve((w * 0.31, b), (w * 0.14, b), (0.0, a))
                .close();
        }
        _ => return None,
    }
    let room = high + 0.02;
    Some((o.map(|(x, y)| (x, room - y)), room))
}

/// Arrows, braces and brackets of any width, centred on y = 0, and the room they take.
pub(crate) fn stretchy(label: &str, w: f64) -> Option<(Vec<PathCommand>, f64)> {
    if !on() {
        return None;
    }
    let name = label.trim_start_matches('\\');
    let p = strokes();
    let mut o = Outline::default();
    let room = match name {
        "overbrace" | "underbrace" => {
            brace(&mut o, w);
            let s = (1.0 + 0.13 * (w / NATURAL - 1.0).max(0.0)).min(1.5);
            let (middle, over) = (0.1725 * s, name == "overbrace");
            // The brace lies on its side with the tip away from what it holds.
            let turn = |(x, y): Point| (y, if over { x - middle } else { middle - x });
            return Some((o.map(turn), 0.255 * s + 0.09));
        }
        "overbracket" | "underbracket" => {
            let (t, d) = (p.level * 0.86, 0.09);
            let s = if name == "overbracket" { 1.0 } else { -1.0 };
            o.bar(0.0, s * d, w, s * (d - t));
            o.bar(0.0, s * d, t, -s * d);
            o.bar(w - t, s * d, w, -s * d);
            0.26
        }
        _ => {
            let long = name.starts_with('x');
            let size = if long { 1.0 } else { 0.62 };
            let plain = name.trim_start_matches('x').trim_start_matches("over").trim_start_matches("under");
            let (left, right) = match plain {
                "rightarrow" => (false, true),
                "leftarrow" => (true, false),
                "leftrightarrow" => (true, true),
                _ => return None,
            };
            let [half, back, cut, blunt, notch] = p.head.map(|v| v * size);
            let shaft = p.shaft * if long { 1.0 } else { 0.82 } / 2.0;
            let ends = if long { 0.04 } else { 0.0 };
            let (x0, x1) = (ends, w - ends);
            o.bar(
                if left { x0 + notch - 0.002 } else { x0 },
                -shaft,
                if right { x1 - notch + 0.002 } else { x1 },
                shaft,
            );
            for (x, s) in [(x1, 1.0), (x0, -1.0)] {
                if if s > 0.0 { right } else { left } {
                    o.shape(&[
                        (x, blunt),
                        (x - s * (back - cut), half),
                        (x - s * back, half),
                        (x - s * notch, shaft),
                        (x - s * notch, -shaft),
                        (x - s * back, -half),
                        (x - s * (back - cut), -half),
                        (x, -blunt),
                    ]);
                }
            }
            2.0 * half + if long { 0.04 } else { 0.1 }
        }
    };
    Some((o.map(|(x, y)| (x, -y)), room))
}
