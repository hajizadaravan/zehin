// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! All dimensions are in em, measured from the top left. The baseline
//! is at height. The space below it is depth.
pub use ratex_font::{FontId, katex_ttf_glyph_char, zehin};
pub use ratex_layout::FallbackGlyphMetrics;
use ratex_layout::{
    LayoutOptions, layout, layout_with_fallback_metrics, to_display_list, validate_layout,
};
pub use ratex_types::{Color, DisplayItem, DisplayList, MathStyle, PathCommand};
use std::{collections::HashMap, sync::Arc};

/// Chooses the face for one call and goes back to the KaTeX fonts afterwards.
struct Face;

impl Face {
    fn new(weight: Option<f64>) -> Self {
        zehin::set(weight);
        Self
    }
}

impl Drop for Face {
    fn drop(&mut self) {
        zehin::set(None);
    }
}

/// With a weight the formula is set in Zehin Math, without one in the KaTeX fonts.
pub fn formula(
    source: &str,
    display: bool,
    weight: Option<f64>,
    mut measure: impl FnMut(char) -> Option<FallbackGlyphMetrics>,
) -> Result<DisplayList, String> {
    if source.len() > 4096 {
        return Err("Formula too long".into());
    }
    let _face = Face::new(weight);
    let mut ast = ratex_parser::Parser::new(source)
        .parse()
        .map_err(|e| e.to_string())?;
    // A display label stays at text size even after a size declaration.
    if display {
        use ratex_parser::{Mode, ParseNode, parse_node::Measurement};
        let nodes = match ast.as_mut_slice() {
            [ParseNode::Sizing { body, .. }] => body,
            _ => &mut ast,
        };
        if matches!(nodes.last(), Some(ParseNode::Tag { .. }))
            && let Some(tag) = nodes.pop()
        {
            ast.push(ParseNode::Kern {
                mode: Mode::Math,
                dimension: Measurement {
                    number: 1.,
                    unit: "em".into(),
                },
                loc: None,
            });
            ast.push(tag);
        }
    }
    let options = LayoutOptions {
        style: if display {
            MathStyle::Display
        } else {
            MathStyle::Text
        },
        ..Default::default()
    };
    let mut metrics = HashMap::new();
    for c in source.chars().filter(|c| !c.is_ascii()) {
        if let std::collections::hash_map::Entry::Vacant(entry) = metrics.entry(c)
            && let Some(m) = measure(c)
        {
            entry.insert(m);
        }
    }
    let tree = if metrics.is_empty() {
        layout(&ast, &options)
    } else {
        layout_with_fallback_metrics(&ast, &options, Arc::new(metrics))
    };
    validate_layout(&tree)?;
    let list = to_display_list(&tree);
    if list.items.is_empty() {
        return Err("Empty formula".into());
    }
    if list.items.len() > 4096
        || !(0.0..=2048.0).contains(&list.width)
        || !(-128.0..=128.0).contains(&list.height)
        || !(-128.0..=128.0).contains(&list.depth)
        || list.total_height() <= 0.0
    {
        return Err("Invalid or oversized formula".into());
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render(input: &str, display: bool) -> DisplayList {
        let classic = formula(input, display, None, |_| None).unwrap();
        let own = formula(input, display, Some(450.0), |_| None).unwrap();
        assert!(own.width > 0.0 && own.total_height() > 0.0);
        classic
    }
    #[test]
    fn baseline() {
        let display = render(r"\frac{x_1}{y^2}", true);
        let small = render(r"\frac{x_1}{y^2}", false);
        assert!(display.height > small.height && display.depth > small.depth);
        assert!(
            display
                .items
                .iter()
                .any(|i| matches!(i,DisplayItem::Line{y,..} if *y<display.height))
        );
    }
    #[test]
    fn fallback() {
        let mut calls = 0;
        let m = formula(r"\text{əə}", false, None, |_| {
            calls += 1;
            Some(FallbackGlyphMetrics {
                width: 0.61,
                height: 0.68,
                depth: 0.05,
            })
        })
        .unwrap();
        assert_eq!(calls, 1);
        assert!((m.width - 1.22).abs() < 0.001);
        assert!(
            m.items
                .iter()
                .all(|i| matches!(i, DisplayItem::GlyphPath { char_code: 601, .. }))
        );
    }
    #[test]
    fn expressions() {
        for s in [
            r"\sum_{k=0}^m\sqrt{k^2+1}",
            r"\left\{\begin{matrix}r&s\\t&u\end{matrix}\right.",
            r"\text{Ölçü, ə ı ö ğ ş ç}",
            r"\begin{aligned}x&=2\\y&=3\end{aligned}",
            r"\boxed{\vec{y}}",
            r"\overbrace{b+c}^{d}\tag{7}",
        ] {
            let l = render(s, true);
            assert!(l.width > 0. && l.height > 0.);
        }
    }
    #[test]
    fn mistakes() {
        for s in [
            "",
            r"\frac{",
            r"x^2^3",
            r"\badcommand",
            r"\left(",
            r"\rule{1000000em}{1em}",
            &"a".repeat(4097),
            &"\u{7b}".repeat(96),
            &r"\sqrt".repeat(64),
            r"\def\loop{\loop}\loop",
        ] {
            assert!(formula(s, false, None, |_| None).is_err(), "{s}");
            assert!(formula(s, false, Some(450.0), |_| None).is_err(), "{s}");
        }
    }
    fn own(input: &str) -> DisplayList {
        formula(input, true, Some(450.0), |_| None).unwrap()
    }
    #[test]
    fn faces_do_not_mix() {
        let before = render("x+1", false);
        own("x+1");
        let after = render("x+1", false);
        assert_eq!(before.width, after.width);
        assert!((own("x+1").width - before.width).abs() > 0.01);
    }
    #[test]
    fn brackets_fit_their_content() {
        // KaTeX has steps of 0.6 em. These grow with every row.
        let height = |rows: usize| {
            let body = vec!["a"; rows].join(r"\\");
            own(&format!(
                r"\left(\begin{{matrix}}{body}\end{{matrix}}\right)"
            ))
            .total_height()
        };
        let steps: Vec<_> = (2..8).map(|n| height(n + 1) - height(n)).collect();
        assert!(
            steps.iter().all(|s| (s - steps[0]).abs() < 0.12),
            "{steps:?}"
        );
    }
    #[test]
    fn azerbaijani_letters_lean_in_formulas() {
        for c in "əıöğşçüƏİÖĞŞÇÜ".chars() {
            let list = own(&format!("i_{{{c}}}"));
            assert!(
                list.items.iter().any(|i| matches!(i,
                DisplayItem::GlyphPath { char_code, font, .. }
                    if *char_code == c as u32 && font == "Math-Italic")),
                "{c}"
            );
        }
    }
}
