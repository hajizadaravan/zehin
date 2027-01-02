// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::{ffi::c_void, slice, str};
use zehin_math::{Color, DisplayItem, FallbackGlyphMetrics, PathCommand, formula};

#[repr(C)]
#[derive(Default)]
pub struct Size {
    width: f64,
    above: f64,
    below: f64,
}

// Only glyphs borrow a font name. Path segments precede the path that consumes them.
#[repr(C)]
#[derive(Default)]
pub struct Op {
    kind: u32,
    code: u32,
    font: *const u8,
    length: usize,
    values: [f64; 6],
    rgba: [f32; 4],
}

type Measure = extern "C" fn(*mut c_void, u32, &mut Size) -> bool;
type Paint = extern "C" fn(*mut c_void, &Op) -> bool;

impl Op {
    fn new(kind: u32, code: u32, color: Color, values: [f64; 6]) -> Self {
        Self {
            kind,
            code,
            rgba: [color.r, color.g, color.b, color.a],
            values,
            ..Self::default()
        }
    }
    fn segment(item: &PathCommand) -> Self {
        use PathCommand::*;
        let (kind, values) = match *item {
            MoveTo { x, y } => (4, [x, y, 0., 0., 0., 0.]),
            LineTo { x, y } => (5, [x, y, 0., 0., 0., 0.]),
            QuadTo { x1, y1, x, y } => (6, [x1, y1, x, y, 0., 0.]),
            CubicTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => (7, [x1, y1, x2, y2, x, y]),
            Close => (8, [0.; 6]),
        };
        Self {
            kind,
            values,
            ..Self::default()
        }
    }
}

/// # Safety
/// The caller owns the input and context throughout the call. Callback
/// arguments are borrowed until the callback returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn z_formula(
    text: *const u8,
    len: usize,
    display: bool,
    weight: f64,
    ctx: *mut c_void,
    measure: Measure,
    paint: Paint,
    size: &mut Size,
) -> bool {
    if len == 0 || len > 4096 || text.is_null() {
        return false;
    }
    let Ok(source) = str::from_utf8(unsafe { slice::from_raw_parts(text, len) }) else {
        return false;
    };
    // Zero chooses the KaTeX fonts.
    let weight = (weight > 0.0).then_some(weight);
    let Ok(list) = formula(source, display, weight, |c| {
        let mut m = Size::default();
        measure(ctx, c as u32, &mut m).then_some(FallbackGlyphMetrics {
            width: m.width,
            height: m.above,
            depth: m.below,
        })
    }) else {
        return false;
    };
    let mut budget = 16384usize;
    let mut send = |op: Op| {
        if budget == 0 || !op.values.iter().all(|v| v.abs() <= 4096.0) {
            return false;
        }
        budget -= 1;
        paint(ctx, &op)
    };
    for item in &list.items {
        use DisplayItem::*;
        let op = match *item {
            GlyphPath {
                x,
                y,
                scale,
                ref font,
                char_code,
                color,
            } => {
                let id = zehin_math::FontId::parse(font);
                let code = id.map_or(char_code, |f| {
                    zehin_math::katex_ttf_glyph_char(f, char_code) as u32
                });
                let own = id
                    .filter(|_| weight.is_some())
                    .and_then(|f| zehin_math::zehin::glyph(f, code));
                let (font, code) = match own {
                    Some((code, false)) => ("Zehin", code),
                    Some((code, true)) => ("Zehin-Bold", code),
                    None => (font.as_str(), code),
                };
                Op {
                    font: font.as_ptr(),
                    length: font.len(),
                    ..Op::new(0, code, color, [x, y, scale, 0., 0., 0.])
                }
            }
            Line {
                x,
                y,
                width,
                thickness,
                color,
                dashed,
            } => Op::new(1, dashed.into(), color, [x, y, width, thickness, 0., 0.]),
            Rect {
                x,
                y,
                width,
                height,
                color,
            } => Op::new(2, 0, color, [x, y, width, height, 0., 0.]),
            Path {
                x,
                y,
                ref commands,
                fill,
                color,
            } => {
                for cmd in commands {
                    if !send(Op::segment(cmd)) {
                        return false;
                    }
                }
                Op::new(3, fill.into(), color, [x, y, 0., 0., 0., 0.])
            }
        };
        if !send(op) {
            return false;
        }
    }
    *size = Size {
        width: list.width,
        above: list.height,
        below: list.depth,
    };
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn z_math_ranges(
    text: super::ZText,
    ctx: *mut c_void,
    add: extern "C" fn(*mut c_void, u32, u32),
) {
    let s = text.text();
    let mut column = 0;
    let mut offset = 0;
    for range in zehin_core::markdown::math_ranges(s) {
        column += zehin_core::utf16_len(&s[offset..range.start]);
        let end = column + zehin_core::utf16_len(&s[range.clone()]);
        add(ctx, column as u32, end as u32);
        column = end;
        offset = range.end;
    }
}

// Parse an excerpt without opening another note, journal or file watcher.
// All pointers in a row are borrowed until the callback returns.
#[unsafe(no_mangle)]
pub extern "C" fn z_excerpt(
    text: super::ZText,
    heading: super::ZText,
    ctx: *mut c_void,
    add: extern "C" fn(*mut c_void, super::ZText, super::ZSpans),
) {
    use super::{ZSpan, ZSpans, ZText};
    use zehin_core::{Document, Kind, style, utf16_len};
    let Ok(doc) = Document::from_bytes(text.text().as_bytes()) else {
        return;
    };
    let mut seek = !heading.text().is_empty();
    let mut i = 0;
    let mut used = 0;
    let mut rows = 0;
    while i < doc.line_count() && rows < 24 && used < 8192 {
        let block = doc.block(i);
        let mut line = doc.line(i).to_owned();
        if seek {
            seek = !(block.kind == Kind::Heading
                && line.trim_start_matches('#').trim() == heading.text());
        }
        if seek || block.kind == Kind::Meta {
            i += 1;
            continue;
        }
        let group = doc.display_math(i);
        let spans: Vec<ZSpan> = if group.is_empty() {
            let spans = doc
                .spans(i)
                .into_iter()
                .map(|s| ZSpan {
                    from: s.from,
                    to: s.to,
                    style: s.style,
                })
                .collect();
            i += 1;
            spans
        } else {
            line = group
                .clone()
                .map(|n| {
                    let s = doc.line(n);
                    if block.quote {
                        s.trim_start().strip_prefix('>').unwrap_or(s).trim_start()
                    } else {
                        s.trim()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            i = group.end;
            vec![ZSpan {
                from: 0,
                to: utf16_len(&line) as u32,
                style: style::DISPLAY,
            }]
        };
        if line.len() > 8192 {
            break;
        }
        used += line.len();
        rows += 1;
        add(
            ctx,
            ZText::new(&line),
            ZSpans {
                ptr: spans.as_ptr(),
                len: spans.len(),
            },
        );
    }
}
