// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Zehin's own face for formulas. While a weight is set on a thread, the layout there
//! reads the widths, heights and distances of Zehin Math instead of the KaTeX fonts.
//! A sign the face lacks keeps its KaTeX glyph and metrics.

use crate::metrics::{CharMetrics, MathConstants, MATH_CONSTANTS_BY_SIZE};
use crate::FontId;
use std::cell::Cell;

#[path = "data/zehin_metrics.rs"]
mod data;

/// KaTeX's code, the code in Zehin Math, and depth, height, italic correction, skew and
/// width at 400, 600 and 800, in ten thousandths of an em.
pub struct Letter(u32, u32, [[i16; 5]; 3]);

/// Strokes of Zehin Math in em, for everything that is drawn to measure.
#[derive(Debug, Clone, Copy)]
pub struct Strokes {
    /// Minus sign, upright of a small letter, upright of a capital.
    pub level: f64,
    pub stem: f64,
    pub heavy: f64,
    /// The arrow head: half height, depth, its flat cut, blunt tip, notch.
    pub head: [f64; 5],
    pub shaft: f64,
}

thread_local! { static WEIGHT: Cell<f64> = const { Cell::new(0.0) }; }

/// Chooses Zehin Math at this weight for the current thread, or the KaTeX fonts.
pub fn set(weight: Option<f64>) {
    WEIGHT.set(weight.map_or(0.0, |w| w.clamp(400.0, 800.0)));
}

pub fn on() -> bool {
    WEIGHT.get() > 0.0
}

/// How much heavier \mathbf is than the formula around it.
pub const BOLDER: f64 = 190.0;

fn place(weight: f64) -> (usize, f64) {
    let at = (weight.min(800.0) - 400.0) / 200.0;
    let low = (at as usize).min(1);
    (low, at - low as f64)
}

fn is_bold(font: FontId) -> bool {
    use FontId::*;
    matches!(font, MainBold | MainBoldItalic | MathBoldItalic | SansSerifBold)
}

fn letter(font: FontId, code: u32) -> Option<&'static Letter> {
    use FontId::*;
    let table = match font {
        MainRegular | MainBold | SansSerifRegular | SansSerifBold => data::UPRIGHT,
        MainItalic | MathItalic | MainBoldItalic | MathBoldItalic | SansSerifItalic => data::SLANTED,
        AmsRegular => data::AMS,
        Size1Regular => data::LARGE,
        Size2Regular => data::DISPLAY,
        _ => return None,
    };
    table.binary_search_by_key(&code, |l| l.0).ok().map(|i| &table[i])
}

/// The code of a glyph in Zehin Math and whether it is the bold one.
pub fn glyph(font: FontId, code: u32) -> Option<(u32, bool)> {
    letter(font, code).map(|l| (l.1, is_bold(font)))
}

pub(crate) fn metrics(font: FontId, code: u32) -> Option<CharMetrics> {
    let weight = WEIGHT.get();
    if weight == 0.0 {
        return None;
    }
    let values = &letter(font, code)?.2;
    let (low, part) = place(if is_bold(font) { weight + BOLDER } else { weight });
    let at = |i: usize| {
        let (a, b) = (f64::from(values[low][i]), f64::from(values[low + 1][i]));
        (a + (b - a) * part) / 10_000.0
    };
    Some(CharMetrics {
        depth: at(0),
        height: at(1),
        italic: at(2),
        skew: at(3),
        width: at(4),
    })
}

pub fn strokes() -> Strokes {
    let (low, part) = place(WEIGHT.get().max(400.0));
    let (a, b) = (&data::STROKES[low], &data::STROKES[low + 1]);
    let mix = |a: f64, b: f64| a + (b - a) * part;
    Strokes {
        level: mix(a.level, b.level),
        stem: mix(a.stem, b.stem),
        heavy: mix(a.heavy, b.heavy),
        head: std::array::from_fn(|i| mix(a.head[i], b.head[i])),
        shaft: mix(a.shaft, b.shaft),
    }
}

/// Size of a style against the text: 0 text, 1 script, 2 the script of a script.
/// Archivo's small letters are tall, so the second step can stop earlier than in TeX.
pub fn size(index: usize) -> f64 {
    match (on(), index) {
        (_, 0) => 1.0,
        (true, 1) => 0.72,
        (true, _) => 0.58,
        (false, 1) => 0.7,
        (false, _) => 0.5,
    }
}

// Distances follow an x-height of 0.526, capitals of 0.686 and a middle line at 0.29,
// where Archivo's own brackets have their centre.
const fn constants(size: usize, weight: usize) -> MathConstants {
    let old = MATH_CONSTANTS_BY_SIZE[size];
    let heavier = weight as f64 * 0.0055;
    let rule = match size {
        0 => 0.058 + heavier,
        1 => 0.074 + heavier,
        _ => 0.088 + heavier,
    };
    MathConstants {
        x_height: 0.526,
        quad: [1.0, 1.08, 1.2][size],
        num1: 0.735,
        num2: [0.455, 0.47, 0.48][size],
        num3: 0.48,
        denom1: [0.67, 0.68, 0.70][size],
        denom2: [0.365, 0.39, 0.41][size],
        sup1: 0.435,
        sup2: 0.405,
        sup3: [0.355, 0.35, 0.34][size],
        sub1: 0.165,
        sub2: [0.235, 0.25, 0.26][size],
        sup_drop: [0.42, 0.40, 0.42][size],
        sub_drop: 0.06,
        delim1: 2.2,
        delim2: 1.15,
        axis_height: 0.29,
        default_rule_thickness: rule,
        sqrt_rule_thickness: rule,
        big_op_spacing1: 0.11,
        big_op_spacing2: 0.13,
        big_op_spacing3: 0.2,
        big_op_spacing4: 0.56,
        big_op_spacing5: 0.06,
        array_rule_width: 0.05 + heavier,
        fboxrule: 0.05 + heavier,
        ..old
    }
}

/// One set for every 50 units of weight from 400 on.
static CONSTANTS: [[MathConstants; 3]; 9] = {
    let mut all = [MATH_CONSTANTS_BY_SIZE; 9];
    let mut w = 0;
    while w < 9 {
        all[w] = [constants(0, w), constants(1, w), constants(2, w)];
        w += 1;
    }
    all
};

pub(crate) fn global(size: usize) -> Option<&'static MathConstants> {
    on().then(|| &CONSTANTS[((WEIGHT.get() - 400.0) / 50.0).round() as usize][size])
}
