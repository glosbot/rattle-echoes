// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Drawing the texts of sketches. `design` has no place for them yet, so `App` keeps them beside the design.

use crate::base::class;
use crate::loft::assume;
use crate::sketch_curve::{check, place_of};
use crate::table::table;
use crate::table::{Class, get};
use crate::{
    Args, BASE, Base, BoundingBox3D, Error, Give, HorizontalAlignments, Item, Object, Point3D, Result, SketchCurve,
    SketchLine, SketchPoint, SketchText, SketchTextInput, SketchTexts, Value, ValueInput, VerticalAlignments,
};
use ::sketch::letters::{Align, Curves, Font, Lettering, Place, Style, Text, TextBox, TextPath, draw_in};
use ::sketch::solver::Entity;
use ::sketch::{Curve, CurveKind, Drawing};
use design::{Session, SketchId};
use geom::Segment;
use num::{Vec2, Vec3};
use std::rc::Rc;

/// `TextStyles` as they are added up in a number.
const BOLD: i64 = 1;
const ITALIC: i64 = 2;

/// How far, in millimetres, a corner of a frame may be from its place in a rectangle.
const STILL: f64 = 1e-9;

/// A direction of length 1 whose x or y is smaller than this has none.
const NO_WAY: f64 = 1e-9;

/// The Fusion whose letters are drawn. The files that it wrote have two kinds of curves in the borders of letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LettersOf {
    /// The present one: letters have the parabolas of their font.
    #[default]
    Today,
    /// That of August 2026, whose files name Autodesk Translation Framework 15.8: a cubic spline stands in the place of each
    /// parabola. Nothing but the borders of letters differs here. For comparing with files of that time.
    August2026,
}

impl LettersOf {
    fn style(self) -> Style {
        let curves = match self {
            LettersOf::Today => Curves::Font,
            LettersOf::August2026 => Curves::Cubic,
        };
        Style { curves, ..Style::default() }
    }

    /// What the report of every build says that does not follow the present Fusion.
    pub(crate) fn rule(self) -> Option<&'static str> {
        match self {
            LettersOf::Today => None,
            LettersOf::August2026 => Some("letters as Fusion drew them in August 2026, not as today: a setting"),
        }
    }
}

/// A text as it was drawn, when it was added to its sketch or when its frame was moved.
pub(crate) struct Letters {
    font: String,
    style: i64,
    text: Text,
    /// The lines around it by their numbers in the sketch, once a design has asked for them.
    frame: Option<[u32; 4]>,
    pub drawn: Lettering,
}

impl Letters {
    fn new(font: String, style: i64, text: Text, face: &impl Font, of: LettersOf) -> Result<Letters> {
        let drawn = draw_in(&text, &of.style(), face)?;
        Ok(Letters { font, style, text, frame: None, drawn })
    }
}

/// The corners of the frame, counter-clockwise from the one at the bottom left.
fn corners(place: &TextBox) -> [Vec2; 4] {
    let (low, high) = (place.low, place.high);
    let (centre, (sin, cos)) = ((low + high) * 0.5, place.angle.sin_cos());
    [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)].map(|corner| {
        let from = corner - centre;
        centre + Vec2::new(from.x * cos - from.y * sin, from.x * sin + from.y * cos)
    })
}

/// The box with these corners, or none when they are no rectangle.
fn framed(old: &TextBox, [a, b, c, d]: [Vec2; 4]) -> Option<TextBox> {
    let (along, up, centre) = (b - a, d - a, (a + c) * 0.5);
    let half = Vec2::new(along.length(), up.length()) * 0.5;
    let place = TextBox { low: centre - half, high: centre + half, angle: along.y.atan2(along.x), ..*old };
    let fits = corners(&place).iter().zip([a, b, c, d]).all(|(own, given)| (*own - given).length() <= STILL);
    (fits && half.x > 0.0 && half.y > 0.0).then_some(place)
}

/// The direction in which a curve runs in its middle, of length 1.
fn way_in_the_middle(path: &Segment) -> Result<Vec3> {
    let [_, slope, _] = path.curve.derivatives((path.start + path.end) / 2.0);
    let way = if path.end < path.start { -slope } else { slope };
    way.unit().ok_or_else(|| Error::refused("a text needs a path with a length"))
}

/// What nobody has seen of a text of Fusion's along this path, if there is something.
fn assumed_way(path: &Segment) -> Result<Option<&'static str>> {
    let way = way_in_the_middle(path)?;
    Ok(match path.curve {
        geom::Curve::Circle { .. } if way.y.abs() > NO_WAY => {
            Some("a text along an arc whose middle is not its highest or lowest point: it reads from left to right")
        }
        geom::Curve::Line { .. } if way.x < NO_WAY => {
            Some("a text along a line that does not lead to the right: it runs the way the line was drawn")
        }
        _ => None,
    })
}

impl SketchTexts {
    /// Draws the text. It keeps its place when the path or the points that it was given move later; in Fusion it
    /// follows them.
    pub fn add(&self, input: &SketchTextInput) -> Result<SketchText> {
        let (app, sketch) = (self.app()?, self.sketch_id()?);
        let letters = input.letters(sketch).map_err(|error| app.note(error))?;
        app.change(|session| {
            session.rely_on_axes(sketch)?;
            session.unit_decides("which rounds the height of a text");
            match &letters.text.place {
                Place::Path(along) => {
                    for path in &along.path {
                        assumed_way(path)?.into_iter().for_each(|rule| assume(session, rule));
                    }
                }
                Place::Box(frame) if frame.down == Align::End => {
                    assume(session, "a text at the lower edge of its frame: its last baseline lies on the edge");
                }
                Place::Box(_) | Place::Along(_) | Place::Point(_) => (),
            }
            Ok(())
        })?;
        let number = app.texts(sketch, |texts| {
            texts.push(Some(Rc::new(letters)));
            texts.len() - 1
        });
        self.other(Item::SketchText(sketch, number as u32))
    }
}

impl SketchTextInput {
    fn letters(&self, sketch: SketchId) -> Result<Letters> {
        let (font, style) = (self.font_name()?, self.text_style()?);
        if style & !(BOLD | ITALIC) != 0 {
            return Err(self.missing("a text that is underlined", "fusion"));
        }
        let app = self.app()?;
        let face = app.font(&font, style & BOLD != 0, style & ITALIC != 0)?;
        let (spacing, place) = self.place(sketch)?;
        let text = Text { text: self.text()?, height: self.height()?, spacing, place };
        Letters::new(font, style, text, &*face, app.letters_of())
    }

    fn text(&self) -> Result<String> {
        if let Some(text) = self.field::<Option<String>>("_text")? {
            return Ok(text);
        }
        let formula: String = self.field("_expression")?;
        let quoted = formula.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\''));
        match quoted.filter(|text| !text.contains(['\'', '\\'])) {
            Some(text) => Ok(text.to_string()),
            None => Err(self.missing("a text from a formula with more than a plain text in quotes", "fusion")),
        }
    }

    /// In millimetres. Fusion rounds it to a thousandth of the design's unit: 3 mm are 0.118 in, which is 2.9972 mm.
    fn height(&self) -> Result<f64> {
        let app = self.app()?;
        let unit = app.read(|session| Ok(session.length_unit.size))?;
        let height = self.field::<ValueInput>("_height")?.length(app)?;
        Ok((height / unit * 1000.0).round() / 1000.0 * unit)
    }

    /// The spacing of the letters in percent, and where they stand.
    fn place(&self, sketch: SketchId) -> Result<(f64, Place)> {
        let Some((function, values)) = self.chosen()? else {
            return Err(Error::refused("a text needs setAsMultiLine or setAsAlongPath before it is added"));
        };
        let values = Args(values.iter().map(Some).collect());
        if function == "setAsAlongPath" {
            let path = SketchCurve::cast(&values.at::<Base>(0)?).filter(|curve| match curve.item() {
                Item::SketchCurve(home, _) => *home == sketch,
                _ => false,
            });
            let path =
                path.ok_or_else(|| self.missing("a text along something else than a curve of its sketch", "fusion"))?;
            let across = values.at::<HorizontalAlignments>(2)?.align();
            let path = TextPath { path: vec![self.as_it_reads(path.segment()?)?], above: values.at(1)?, across };
            return Ok((values.at(3)?, Place::Path(path)));
        }
        let (a, b) = (self.corner(&values.at(0)?)?, self.corner(&values.at(1)?)?);
        let place = TextBox {
            low: Vec2::new(a.x.min(b.x), a.y.min(b.y)),
            high: Vec2::new(a.x.max(b.x), a.y.max(b.y)),
            across: values.at::<HorizontalAlignments>(2)?.align(),
            down: values.at::<VerticalAlignments>(3)?.align(),
            mirrored: false,
            upside_down: false,
            angle: 0.0,
        };
        Ok((values.at(4)?, Place::Box(place)))
    }

    /// The path as the text walks along it. An arc says nothing about how it was drawn: Fusion's definition of
    /// `addByCenterStartSweep` tells that every arc of a sketch runs counter-clockwise, also after a negative angle. Yet
    /// in the STEP files that Fusion wrote of two rings of letters, the text over the top runs clockwise and the one at
    /// the bottom counter-clockwise. Both read from left to right in the axes of the sketch.
    fn as_it_reads(&self, path: Segment) -> Result<Segment> {
        let geom::Curve::Circle { .. } = path.curve else { return Ok(path) };
        match way_in_the_middle(&path)?.x {
            x if x.abs() <= NO_WAY => {
                Err(self
                    .missing("a text along an arc whose middle is its outermost point on the left or right", "fusion"))
            }
            x => Ok(if x < 0.0 { path.reversed() } else { path }),
        }
    }

    /// A corner of the frame, in the axes of the sketch.
    fn corner(&self, point: &Base) -> Result<Vec3> {
        let place = match SketchPoint::cast(point) {
            Some(point) => point.geometry()?.mm()?,
            None => Point3D::of(point).mm()?,
        };
        if place.z != 0.0 {
            return Err(self.missing("a text with a corner outside of the plane of its sketch", "fusion"));
        }
        Ok(place)
    }
}

impl HorizontalAlignments {
    fn align(self) -> Align {
        match self {
            HorizontalAlignments::LeftHorizontalAlignment => Align::Start,
            HorizontalAlignments::CenterHorizontalAlignment => Align::Middle,
            HorizontalAlignments::RightHorizontalAlignment => Align::End,
        }
    }
}

impl VerticalAlignments {
    fn align(self) -> Align {
        match self {
            VerticalAlignments::TopVerticalAlignment => Align::Start,
            VerticalAlignments::MiddleVerticalAlignment => Align::Middle,
            VerticalAlignments::BottomVerticalAlignment => Align::End,
        }
    }
}

impl SketchText {
    fn number(&self) -> Result<(SketchId, usize)> {
        match self.item() {
            Item::SketchText(sketch, number) => Ok((*sketch, *number as usize)),
            _ => Err(self.strange()),
        }
    }

    /// Can be called while the design is being changed. When the lines of its frame have moved, the text is drawn anew
    /// between them.
    pub(crate) fn letters(&self, session: &Session) -> Result<Rc<Letters>> {
        let ((sketch, number), app) = (self.number()?, self.app()?);
        let letters = app.texts(sketch, |texts| texts.get(number).cloned().flatten());
        let letters = letters.ok_or_else(|| Error::refused("the text was deleted"))?;
        let (Some(lines), Place::Box(old)) = (letters.frame, &letters.text.place) else { return Ok(letters) };
        let now = frame_now(&session.sketch(sketch)?.drawing, lines)?;
        if now.is_some_and(|now| corners(old).iter().zip(now).all(|(old, now)| (*old - now).length() <= STILL)) {
            return Ok(letters);
        }
        let place = now.and_then(|now| framed(old, now));
        let place = place.ok_or_else(|| self.missing("a text whose frame is no rectangle any more", "fusion"))?;
        let (font, style) = (letters.font.clone(), letters.style);
        let face = app.font(&font, style & BOLD != 0, style & ITALIC != 0)?;
        let text = Text { place: Place::Box(place), ..letters.text.clone() };
        let new =
            Rc::new(Letters { frame: letters.frame, ..Letters::new(font, style, text, &*face, app.letters_of())? });
        app.texts(sketch, |texts| texts[number] = Some(new.clone()));
        Ok(new)
    }

    fn look_up(&self) -> Result<Rc<Letters>> {
        let (sketch, _) = self.number()?;
        self.app()?.read(|session| {
            session.sketch(sketch)?;
            self.letters(session)
        })
    }

    /// The smallest box around the letters, not the frame that they were written into.
    pub(crate) fn bounds(&self) -> Result<BoundingBox3D> {
        let Some((low, high)) = self.look_up()?.drawn.bounds else {
            return Err(self.missing("the box around a text of spaces", "fusion"));
        };
        let point = |corner: Vec2| Point3D::from_mm(Vec3::new(corner.x, corner.y, 0.0));
        BoundingBox3D::between(&point(low), &point(high))
    }

    pub(crate) fn erase(&self) -> Result<bool> {
        self.look_up()?;
        let (sketch, number) = self.number()?;
        self.app()?.texts(sketch, |texts| texts[number] = None);
        Ok(true)
    }

    /// Of a text in a frame it is a `MultiLineTextDefinition`.
    pub fn definition(&self) -> Result<SketchTextDefinition> {
        match self.look_up()?.text.place {
            Place::Box(_) => Ok(SketchTextDefinition::of(self.same::<MultiLineTextDefinition>()?.base())),
            Place::Path(_) | Place::Along(_) => Err(self.missing("the definition of a text along a path", "fusion")),
            Place::Point(_) => Err(self.missing("the definition of a text beside a point", "fusion")),
        }
    }

    /// The font that was asked for. In Fusion this can be Arial instead, when the font is not installed.
    pub fn font_name(&self) -> Result<String> {
        Ok(self.look_up()?.font.clone())
    }

    /// The sum of its `TextStyles`.
    pub fn text_style(&self) -> Result<i64> {
        Ok(self.look_up()?.style)
    }
}

class!(
    /// How a text is laid out.
    SketchTextDefinition: Base, SKETCH_TEXT_DEFINITION
);

pub static SKETCH_TEXT_DEFINITION: Class = table!(fusion, "SketchTextDefinition", Some(&BASE), &[]);

class!(
    /// A text in a frame.
    MultiLineTextDefinition: SketchTextDefinition, MULTI_LINE_TEXT_DEFINITION
);

pub static MULTI_LINE_TEXT_DEFINITION: Class = table!(
    fusion,
    "MultiLineTextDefinition",
    Some(&SKETCH_TEXT_DEFINITION),
    &[get("rectangleLines", |o| MultiLineTextDefinition::of(o).rectangle_lines().give())]
);

impl MultiLineTextDefinition {
    /// The four lines of the frame; the text follows them. They come into the sketch when they are asked for the first
    /// time, as construction lines, so they border no area. How Fusion has them is not known, and the report says so.
    pub fn rectangle_lines(&self) -> Result<Vec<SketchLine>> {
        let text = SketchText::of(self);
        let ((sketch, number), letters, app) = (text.number()?, text.look_up()?, self.app()?);
        let lines = match (letters.frame, &letters.text.place) {
            (Some(lines), _) => lines,
            (None, Place::Box(place)) if place.angle == 0.0 && !place.mirrored && !place.upside_down => {
                let lines = app.change(|session| {
                    let rule = "the frame of a text: four construction lines without rules, the lowest one first";
                    assume(session, rule);
                    session.draw(sketch, |drawing| add_frame(drawing, corners(place)))
                })?;
                let (font, style, text) = (letters.font.clone(), letters.style, letters.text.clone());
                let new = Letters { font, style, text, frame: Some(lines), drawn: letters.drawn.clone() };
                app.texts(sketch, |texts| texts[number] = Some(Rc::new(new)));
                lines
            }
            _ => return Err(self.missing("the frame of a text that is turned, mirrored or along a path", "fusion")),
        };
        lines.into_iter().map(|line| self.other(Item::SketchCurve(sketch, line))).collect()
    }
}

/// Draws the lines from corner to corner and gives their numbers.
fn add_frame(drawing: &mut Drawing, corners: [Vec2; 4]) -> [u32; 4] {
    let points = corners.map(|corner| drawing.point(Vec3::new(corner.x, corner.y, 0.0)));
    [0, 1, 2, 3].map(|i| {
        let kind = CurveKind::Line { start: points[i], end: points[(i + 1) % 4] };
        drawing.curves.push(Curve { kind, construction: true, reference: false });
        drawing.curves.len() as u32 - 1
    })
}

/// Where the lines of a frame begin now. None when one of them does not go on to the next any more, or is not in the
/// plane of the sketch. Refused when one was deleted.
fn frame_now(drawing: &Drawing, lines: [u32; 4]) -> Result<Option<[Vec2; 4]>> {
    let mut ends = Vec::new();
    for line in lines {
        check(drawing, Entity::Curve(line as usize))?;
        let CurveKind::Line { start, end } = drawing.curves[line as usize].kind else { return Ok(None) };
        ends.push([place_of(drawing, start)?, place_of(drawing, end)?]);
    }
    let goes_on = |i: usize| (ends[i][1] - ends[(i + 1) % 4][0]).length() <= STILL && ends[i][0].z == 0.0;
    Ok((0..4).all(goes_on).then(|| [0, 1, 2, 3].map(|i: usize| Vec2::new(ends[i][0].x, ends[i][0].y))))
}

impl SketchTextInput {
    /// Writes the text along a curve.
    pub fn set_as_along_path(
        &self,
        path: &impl Object,
        is_above_path: bool,
        horizontal_alignment: HorizontalAlignments,
        character_spacing: f64,
    ) -> Result<bool> {
        self.choose(
            "setAsAlongPath",
            vec![
                path.as_value(),
                Value::Bool(is_above_path),
                horizontal_alignment.give()?,
                Value::Number(character_spacing),
            ],
        )
    }
}

impl SketchTexts {
    /// The older way, with a plain text and a height in centimetres.
    pub fn create_input2(&self, formatted_text: &str, height: f64) -> Result<SketchTextInput> {
        let input = self.input(&ValueInput::create_by_real(height)?)?;
        input.set_field("_text", formatted_text)?;
        Ok(input)
    }

    /// The text is a formula: a plain text stands in quotes.
    pub fn create_input3(&self, expression: &str, height: &ValueInput) -> Result<SketchTextInput> {
        let input = self.input(height)?;
        input.set_field("_expression", expression)?;
        Ok(input)
    }

    fn input(&self, height: &ValueInput) -> Result<SketchTextInput> {
        let input: SketchTextInput = self.other(Item::no_fields())?;
        input.set_field("_height", height.clone())?;
        input.set_font_name("Arial")?;
        input.set_text_style(0)?;
        Ok(input)
    }
}
