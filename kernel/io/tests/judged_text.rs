// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Texts in real fonts beside OpenCascade and OpenSCAD. The cases come from `cases/judges/ops/text_*.py`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Extrude, extrude};
use geom::{Curve, Frame, Segment, Spline};
use io::font::Face;
use judged::{Case, Ours};
use num::{Error, Result, Vec2, Vec3};
use sketch::letters::bidi::Base;
use sketch::letters::{
    Align, Band, Curves, Fit, Flow, Font, Level, Measures, Outline, Place, Run, Set, Setting, Shaping, Side, Size,
    Style, Text, TextAlong, TextBox, TextPath, TextPoint, Words, draw_in,
};

fn font(case: &Case) -> Result<Face> {
    Face::read(case.file("font"), 0)
}

/// A font with the outlines as its file has them, as the judges draw them. The kernel runs the font's own programs, which
/// move a few points by one or two units; `font.rs` and `font_formats.rs` check those.
struct Plain(Face);

impl Font for Plain {
    fn glyph(&self, character: char) -> Option<u16> {
        self.0.glyph(character)
    }

    fn advance(&self, glyph: u16) -> Result<f64> {
        self.0.advance(glyph)
    }

    fn kerning(&self, left: u16, right: u16) -> f64 {
        self.0.kerning(left, right)
    }

    fn outline(&self, glyph: u16) -> Result<Outline> {
        self.0.plain_outline(glyph)
    }

    fn measures(&self) -> Measures {
        self.0.measures()
    }

    fn em(&self) -> f64 {
        self.0.em()
    }

    fn shaped(&self, run: &Run) -> Result<Vec<Set>> {
        self.0.shaped(run)
    }

    fn bands(&self) -> [Option<Band>; 2] {
        self.0.bands()
    }
}

fn yes(case: &Case, name: &str) -> bool {
    case.number(name) != 0.0
}

fn style(case: &Case) -> Result<Style> {
    let by_font = |flow| Setting::Font { shaping: Shaping::default(), flow };
    Ok(Style {
        size: if case.word("size") == "capitals" { Size::Capitals } else { Size::Em },
        setting: match case.word("setting") {
            "fusion" => Setting::Fusion,
            "mixed" => by_font(Flow::Mixed(Base::Auto)),
            "right" => by_font(Flow::LeftToRight),
            "left" => by_font(Flow::RightToLeft),
            "down" => by_font(Flow::Down),
            "up" => by_font(Flow::Up),
            other => return Err(Error::argument(format!("no setting {other}"))),
        },
        bold: case.number("bold"),
        slant: case.number("slant").to_radians(),
        width: case.number("width"),
        underlined: yes(case, "under"),
        struck: yes(case, "struck"),
        pitch: case.number("pitch"),
        gap: yes(case, "gap"),
        spread: case.number("spread"),
        words: match case.word("words") {
            "run_out" => Words::RunOut,
            "break" => Words::Break,
            _ => Words::Refuse,
        },
        tab: Some(case.number("tab") as u32).filter(|&tab| tab > 0),
        curves: Curves::Font,
    })
}

fn align(word: &str) -> Result<Align> {
    match word {
        "left" | "top" | "start" => Ok(Align::Start),
        "middle" => Ok(Align::Middle),
        "right" | "bottom" | "end" => Ok(Align::End),
        other => Err(Error::argument(format!("no place {other}"))),
    }
}

/// A line, an arc, an ellipse or a cubic curve, by the first number of its row; angles are in degrees.
fn piece(row: &[f64]) -> Result<Segment> {
    let at = |i: usize| Vec3::new(row[i], row[i + 1], 0.0);
    let turned = |angle: f64| {
        let (sin, cos) = angle.to_radians().sin_cos();
        Frame { origin: at(1), x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z }
    };
    Ok(match row[0] as u32 {
        0 => {
            let way = at(3) - at(1);
            let direction = way.unit().ok_or_else(|| Error::argument("a line without a length"))?;
            Segment { curve: Curve::Line { origin: at(1), direction }, start: 0.0, end: way.length() }
        }
        1 => {
            let curve = Curve::Circle { frame: turned(0.0), radius: row[3] };
            Segment { curve, start: row[4].to_radians(), end: row[5].to_radians() }
        }
        2 => {
            let curve = Curve::Ellipse { frame: turned(row[5]), major: row[3], minor: row[4] };
            Segment { curve, start: row[6].to_radians(), end: row[7].to_radians() }
        }
        _ => {
            let knots = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0].to_vec();
            let points = vec![at(1), at(3), at(5), at(7)];
            let curve = Curve::Spline(Spline { degree: 3, knots, points, weights: Vec::new() }.into());
            Segment { curve, start: 0.0, end: 1.0 }
        }
    })
}

fn place(case: &Case) -> Result<Place> {
    let point = |name: &str| {
        let [x, y] = case.two(name);
        Vec2::new(x, y)
    };
    let (mirrored, upside_down) = (yes(case, "mirrored"), yes(case, "upside_down"));
    Ok(match case.word("place") {
        "box" => Place::Box(TextBox {
            low: point("low"),
            high: point("corner"),
            across: align(case.word("across"))?,
            down: align(case.word("down"))?,
            mirrored,
            upside_down,
            angle: case.number("angle").to_radians(),
        }),
        "path" => {
            let path = case.rows("path").iter().map(|row| piece(row)).collect::<Result<_>>()?;
            let on = TextPath { path, above: yes(case, "above"), across: align(case.word("across"))? };
            let fit = match case.word("fit") {
                "refuse" => Fit::Refuse,
                "run_on" => Fit::RunOn,
                "spaces" => Fit::Spaces,
                "letters" => Fit::Letters,
                "size" => Fit::Size,
                other => return Err(Error::argument(format!("no fit {other}"))),
            };
            Place::Along(TextAlong { on, fit, mirrored, upside_down })
        }
        _ => Place::Point(TextPoint {
            at: point("at"),
            across: match case.word("across") {
                "left" => Side::Left,
                "middle" => Side::Middle,
                "right" => Side::Right,
                "drawn_left" => Side::DrawnLeft,
                "drawn_middle" => Side::DrawnMiddle,
                "drawn_right" => Side::DrawnRight,
                other => return Err(Error::argument(format!("no side {other}"))),
            },
            down: match case.word("down") {
                "baseline" => Level::Baseline,
                "last" => Level::LastBaseline,
                "capitals" => Level::Capitals,
                "top" => Level::Top,
                "middle" => Level::Middle,
                "bottom" => Level::Bottom,
                "drawn_top" => Level::DrawnTop,
                "drawn_middle" => Level::DrawnMiddle,
                "drawn_bottom" => Level::DrawnBottom,
                other => return Err(Error::argument(format!("no level {other}"))),
            },
            mirrored,
            upside_down,
            angle: case.number("angle").to_radians(),
        }),
    })
}

/// The text of a case, raised by 1 mm.
fn raised(case: &Case) -> Result<Ours> {
    let text: String = case.list("text").iter().filter_map(|&code| char::from_u32(code as u32)).collect();
    let text = Text { text, height: case.number("height"), spacing: case.number("spacing"), place: place(case)? };
    let areas = draw_in(&text, &style(case)?, &Plain(font(case)?))?.joined()?;
    let mut shapes = Shapes::default();
    let mut letters = Vec::new();
    for area in &areas {
        let step =
            Extrude { place: Frame::WORLD, borders: &area.borders, start: 0.0, end: 1.0, taper: [0.0; 2], solid: true };
        letters.push(extrude(&mut shapes, &step)?);
    }
    let whole = body::join(&shapes, &letters.iter().collect::<Vec<_>>())?;
    ours::body(&shapes, &whole)
}

#[test]
#[ignore = "needs the fonts Liberation and DejaVu"]
fn text_lines() {
    judged::compare("text_lines", raised);
}

#[test]
#[ignore = "needs the fonts Liberation and DejaVu"]
fn text_path() {
    judged::compare("text_path", raised);
}

#[test]
#[ignore = "needs the fonts Liberation and DejaVu"]
fn text_order() {
    judged::compare("text_order", raised);
}

#[test]
#[ignore = "needs the fonts Liberation and DejaVu"]
fn text_styles() {
    judged::compare("text_styles", raised);
}

#[test]
#[ignore = "needs the font IPAGothic"]
fn text_down() {
    judged::compare("text_down", raised);
}

#[test]
#[ignore = "needs many free fonts"]
fn text_fonts() {
    judged::compare("text_fonts", raised);
}
