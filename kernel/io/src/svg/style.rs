// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What elements look like: their own values, `style`, and simple rules of `<style>`.

use super::Rule;
use super::tree::{Element, Tree};

/// What an element hands down to those inside it.
#[derive(Clone, Debug)]
pub(super) struct Look {
    pub fill: Option<[u8; 3]>,
    pub stroke: Option<[u8; 3]>,
    pub fill_cover: f64,
    pub stroke_cover: f64,
    /// That of whole groups, multiplied.
    pub cover: f64,
    pub width: String,
    pub rule: Rule,
    pub colour: [u8; 3],
    pub visible: bool,
    /// The element and all in it are not there.
    pub gone: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            fill: Some([0; 3]),
            stroke: None,
            fill_cover: 1.0,
            stroke_cover: 1.0,
            cover: 1.0,
            width: "1".into(),
            rule: Rule::NonZero,
            colour: [0; 3],
            visible: true,
            gone: false,
        }
    }
}

/// How strong a rule is, what it is for, and its values.
type StyleRule = (u8, String, Vec<(String, String)>);

/// The rules of a file: for the name of an element, a class or an id, in the order in which later ones win.
#[derive(Debug, Default)]
pub(super) struct Rules {
    rules: Vec<StyleRule>,
    /// Rules that depend on where an element stands.
    pub unknown: bool,
}

fn values(text: &str) -> Vec<(String, String)> {
    let pairs = text.split(';').filter_map(|pair| pair.split_once(':'));
    let clean = |value: &str| value.trim().trim_end_matches("!important").trim().to_string();
    pairs.map(|(name, value)| (name.trim().to_ascii_lowercase(), clean(value))).collect()
}

impl Rules {
    pub fn of(tree: &Tree) -> Rules {
        let mut rules = Rules::default();
        for element in tree.all.iter().filter(|element| element.name == "style") {
            let mut rest = element.text.as_str();
            let mut text = String::new();
            while let Some(start) = rest.find("/*") {
                text.push_str(&rest[..start]);
                rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
            }
            text.push_str(rest);
            for block in text.split('}') {
                let Some((names, inside)) = block.split_once('{') else { continue };
                for name in names.split(',').map(str::trim) {
                    let simple = |name: &str| name.chars().all(|c| c.is_alphanumeric() || "-_*".contains(c));
                    let (strength, plain) = match name.as_bytes().first() {
                        Some(b'#') => (2, &name[1..]),
                        Some(b'.') => (1, &name[1..]),
                        _ => (0, name),
                    };
                    if plain.is_empty() || !simple(plain) {
                        rules.unknown = true;
                    } else {
                        rules.rules.push((strength, name.to_string(), values(inside)));
                    }
                }
            }
        }
        rules.rules.sort_by_key(|rule| rule.0);
        rules
    }

    /// The look of an element inside one with another look. Unknown colours are black.
    pub fn look(&self, element: &Element, above: &Look) -> Look {
        let mut look = above.clone();
        let own = element.values.iter().map(|(name, value)| (name.as_str(), value.as_str()));
        let classes: Vec<&str> = element.get("class").unwrap_or_default().split_whitespace().collect();
        let fits = |name: &str| match name.as_bytes().first() {
            Some(b'#') => element.get("id") == Some(&name[1..]),
            Some(b'.') => classes.contains(&&name[1..]),
            _ => name == "*" || name == element.name,
        };
        let rules = self.rules.iter().filter(|rule| fits(&rule.1)).flat_map(|rule| &rule.2);
        let style = values(element.get("style").unwrap_or_default());
        let more = rules.chain(&style).map(|(name, value)| (name.as_str(), value.as_str()));
        let all: Vec<(&str, &str)> = own.chain(more).collect();
        // The colour of the words comes first, because others can name it
        for (_, value) in all.iter().filter(|pair| pair.0 == "color") {
            look.colour = colour(value, look.colour).unwrap_or(look.colour);
        }
        let share = |value: &str| {
            let (number, whole) = value.strip_suffix('%').map_or((value, 1.0), |number| (number, 100.0));
            crate::text::number(number.trim().as_bytes()).map_or(1.0, |number| (number / whole).clamp(0.0, 1.0))
        };
        let mut own_cover = 1.0;
        for (name, value) in all {
            if value == "inherit" {
                continue;
            }
            match name {
                "fill" => look.fill = colour(value, look.colour),
                "stroke" => look.stroke = colour(value, look.colour),
                "fill-opacity" => look.fill_cover = share(value),
                "stroke-opacity" => look.stroke_cover = share(value),
                "opacity" => own_cover = share(value),
                "stroke-width" => look.width = value.to_string(),
                "fill-rule" => look.rule = if value == "evenodd" { Rule::EvenOdd } else { Rule::NonZero },
                "visibility" => look.visible = value == "visible",
                "display" => look.gone |= value == "none",
                _ => {}
            }
        }
        look.cover *= own_cover;
        look
    }
}

/// A colour with how much it covers.
pub(super) fn covering(colour: Option<[u8; 3]>, cover: f64) -> Option<[u8; 4]> {
    colour.map(|[r, g, b]| [r, g, b, (cover * 255.0).round() as u8])
}

/// `None` for "none". A pattern or a course of colours counts as the colour behind its name, or as grey.
fn colour(text: &str, own: [u8; 3]) -> Option<[u8; 3]> {
    let text = text.trim();
    if text == "none" || text == "transparent" {
        return None;
    }
    if text.starts_with("url(") {
        let behind = text.split_once(')').map(|pair| pair.1.trim()).filter(|rest| !rest.is_empty());
        return behind.map_or(Some([128; 3]), |behind| colour(behind, own));
    }
    if text.eq_ignore_ascii_case("currentcolor") {
        return Some(own);
    }
    if let Some(digits) = text.strip_prefix('#') {
        let value = u32::from_str_radix(digits, 16).ok().filter(|_| digits.is_ascii());
        let byte = |shift: u32| value.map_or(0, |value| (value >> shift) as u8);
        return Some(match digits.len() {
            3 | 4 => {
                let shift = 4 * (digits.len() as u32 - 3);
                [8, 4, 0].map(|place| (byte(shift + place) & 15) * 17)
            }
            8 => [byte(24), byte(16), byte(8)],
            _ => [byte(16), byte(8), byte(0)],
        });
    }
    if let Some(inside) = text.strip_prefix("rgb").and_then(|rest| rest.split_once('(')).map(|pair| pair.1) {
        let parts = inside.trim_end_matches(')').split([',', ' ', '/']).filter(|part| !part.is_empty());
        let mut bytes = parts.map(|part| {
            let (number, scale) = part.strip_suffix('%').map_or((part, 1.0), |number| (number, 2.55));
            crate::text::number(number.as_bytes()).map_or(0, |number| (number * scale).round().clamp(0.0, 255.0) as u8)
        });
        return Some([(); 3].map(|()| bytes.next().unwrap_or(0)));
    }
    let name = text.to_ascii_lowercase();
    Some(NAMES.iter().find(|known| known.0 == name).map_or([0; 3], |known| known.1))
}

/// The sixteen names of HTML 4 and a few more that are common; every other name is black.
const NAMES: [(&str, [u8; 3]); 22] = [
    ("black", [0, 0, 0]),
    ("silver", [192, 192, 192]),
    ("gray", [128, 128, 128]),
    ("grey", [128, 128, 128]),
    ("white", [255, 255, 255]),
    ("maroon", [128, 0, 0]),
    ("red", [255, 0, 0]),
    ("purple", [128, 0, 128]),
    ("fuchsia", [255, 0, 255]),
    ("magenta", [255, 0, 255]),
    ("green", [0, 128, 0]),
    ("lime", [0, 255, 0]),
    ("olive", [128, 128, 0]),
    ("yellow", [255, 255, 0]),
    ("navy", [0, 0, 128]),
    ("blue", [0, 0, 255]),
    ("teal", [0, 128, 128]),
    ("aqua", [0, 255, 255]),
    ("cyan", [0, 255, 255]),
    ("orange", [255, 165, 0]),
    ("brown", [165, 42, 42]),
    ("pink", [255, 192, 203]),
];
