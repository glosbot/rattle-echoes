// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Goes through the elements and draws the shapes.

use super::path::{self, Outline, Place};
use super::style::{Look, Rules, covering};
use super::tree::{ROOT, Tree};
use super::{Drawn, Svg, Way};
use crate::Error;
use crate::xml::decoded;
use num::Vec2;

/// How deep `<use>` may lead from one element to the next.
const DEEPEST: usize = 1000;
/// The most elements that are drawn, counted each time that one is used.
const MOST: usize = 1_000_000;

/// The shapes of an SVG file, in millimetres with y up.
///
/// The lower left corner of the page comes to the origin; without a page the origin of the file stays where it is. All
/// shapes, transforms and units of the standard are read, groups, `<use>`, and the simple rules of a style sheet. Hidden
/// elements are left out. An error for text that is no SVG, with the line where it goes wrong.
pub fn read(data: &[u8], way: &Way) -> Result<Svg, Error> {
    let [x, y, o] = way.place;
    let last = Place { x, y, o };
    if !(way.dpi > 0.0 && way.dpi.is_finite() && last.is_finite() && last.x.cross(last.y) != 0.0) {
        return Err(Error::new("the way to read", "the dots per inch or the place make nothing of the drawing"));
    }
    let text = decoded(data)?;
    let tree = Tree::read(&text)?;
    let mut svg = Svg::default();
    let rules = Rules::of(&tree);
    if rules.unknown {
        svg.left_out.push("rules of a style sheet that are not simple".into());
    }
    let dot = 25.4 / way.dpi;
    let root = &tree.all[ROOT];
    let title = root.children.iter().map(|&child| &tree.all[child]).find(|child| child.name == "title");
    svg.name = title.map(|title| title.text.trim().to_string()).unwrap_or_default();

    let mut drawer = Drawer { tree: &tree, rules, dot, svg, count: 0, only: way.only.as_deref(), found: false };
    let numbers = root.get("viewBox").map(path::numbers);
    let view = match numbers {
        None => None,
        Some(Some(numbers)) if numbers.len() == 4 && numbers[2] > 0.0 && numbers[3] > 0.0 => Some(numbers),
        Some(_) => return Err(tree.error(ROOT, "viewBox has not four numbers, or no size")),
    };
    // A page without a size of its own has that of the view, one dot for each unit
    let own = |name: &str, along: usize| -> Result<Option<f64>, Error> {
        match root.get(name) {
            Some(text) if !text.trim().ends_with('%') && text.trim() != "auto" => {
                drawer.length(ROOT, text, 0.0).map(Some)
            }
            _ => Ok(view.as_ref().map(|view| view[along])),
        }
    };
    let (wide, high) = (own("width", 2)?, own("height", 3)?);
    let page = wide.zip(high).map(|(wide, high)| Vec2::new(wide, high)).filter(|size| size.x > 0.0 && size.y > 0.0);
    let inner = match (&view, page) {
        (Some(view), Some(page)) => fitted(view, page, root.get("preserveAspectRatio")),
        _ => Place::SAME,
    };
    // Units of the page to millimetres, with y the other way round
    let low = page.map_or(Vec2::ZERO, |page| Vec2::new(0.0, page.y * dot));
    let middle = page.filter(|_| way.centre).map_or(Vec2::ZERO, |page| page * (dot / 2.0));
    let up = Place { x: Vec2::new(dot, 0.0), y: Vec2::new(0.0, -dot), o: low - middle };
    let place = inner.then(&up).then(&last);
    let view = view.map_or(page.unwrap_or(Vec2::new(100.0, 100.0)), |view| Vec2::new(view[2], view[3]));
    drawer.svg.size = page.map(|page| page * dot);
    let look = drawer.rules.look(root, &Look::default());
    let state = State { place, look, view, layer: "", depth: 0, wanted: way.only.is_none() };
    drawer.children(ROOT, &state)?;
    if let Some(only) = way.only.as_ref().filter(|_| !drawer.found) {
        return Err(Error::new("the SVG file", format!("it has no element and no layer \"{only}\"")));
    }
    Ok(drawer.svg)
}

/// How a view fills a page (SVG 1.1, 7.8): as large as fits, in the middle, unless the file says something else.
fn fitted(view: &[f64], page: Vec2, how: Option<&str>) -> Place {
    let how = how.unwrap_or_default();
    let (mut x, mut y) = (page.x / view[2], page.y / view[3]);
    let mut rest = Vec2::ZERO;
    if !how.contains("none") {
        let scale = if how.contains("slice") { x.max(y) } else { x.min(y) };
        (x, y) = (scale, scale);
        let share = |low: &str, high: &str| {
            if how.contains(low) {
                0.0
            } else if how.contains(high) {
                1.0
            } else {
                0.5
            }
        };
        rest.x = (page.x - scale * view[2]) * share("xMin", "xMax");
        rest.y = (page.y - scale * view[3]) * share("YMin", "YMax");
    }
    Place::new([x, 0.0], [0.0, y], [rest.x - x * view[0], rest.y - y * view[1]])
}

/// What an element gets from those around it.
#[derive(Clone)]
struct State<'a> {
    /// From its units to millimetres.
    place: Place,
    look: Look,
    /// The size of the view around it, for lengths in per cent.
    view: Vec2,
    layer: &'a str,
    depth: usize,
    /// Whether it is, or lies in, what the caller asked for.
    wanted: bool,
}

struct Drawer<'a> {
    tree: &'a Tree<'a>,
    rules: Rules,
    /// The length of one dot in millimetres.
    dot: f64,
    svg: Svg,
    count: usize,
    only: Option<&'a str>,
    found: bool,
}

impl<'a> Drawer<'a> {
    fn leave_out(&mut self, what: &str) {
        if !self.svg.left_out.iter().any(|known| known == what) {
            self.svg.left_out.push(what.to_string());
        }
    }

    /// A length in units of the drawing. `whole` is what 100 % are.
    fn length(&self, element: usize, text: &str, whole: f64) -> Result<f64, Error> {
        let text = text.trim();
        let digits = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
        let inch = 25.4 / self.dot;
        let unit = match text[digits.len()..].to_ascii_lowercase().as_str() {
            "" | "px" => Some(1.0),
            "mm" => Some(inch / 25.4),
            "cm" => Some(inch / 2.54),
            "q" => Some(inch / 101.6),
            "in" => Some(inch),
            "pt" => Some(inch / 72.0),
            "pc" => Some(inch / 6.0),
            // The size of the words is not read; it is 16 where nobody says more
            "em" | "rem" => Some(16.0),
            "ex" => Some(8.0),
            "%" => Some(whole / 100.0),
            _ => None,
        };
        let number = crate::text::number(digits.trim().as_bytes());
        let short: String = text.chars().take(30).collect();
        number
            .zip(unit)
            .map(|(number, unit)| number * unit)
            .ok_or_else(|| self.tree.error(element, format!("\"{short}\" is no length")))
    }

    fn own(&self, element: usize, name: &str, whole: f64) -> Result<f64, Error> {
        self.tree.all[element].get(name).map_or(Ok(0.0), |text| self.length(element, text, whole))
    }

    fn children(&mut self, element: usize, state: &State<'a>) -> Result<(), Error> {
        let tree = self.tree;
        for &child in &tree.all[element].children {
            self.element(child, state)?;
        }
        Ok(())
    }

    fn element(&mut self, number: usize, above: &State<'a>) -> Result<(), Error> {
        let tree = self.tree;
        let element = &tree.all[number];
        self.count += 1;
        if self.count > MOST || above.depth > DEEPEST {
            return Err(tree.error(number, "the file draws its elements too often or in circles"));
        }
        let mut state = above.clone();
        state.depth += 1;
        state.look = self.rules.look(element, &above.look);
        if state.look.gone {
            return Ok(());
        }
        let layer = element.get("label").or(element.get("id")).unwrap_or_default();
        if self.only.is_some_and(|only| element.get("id") == Some(only) || element.get("label") == Some(only)) {
            state.wanted = true;
            self.found = true;
        }
        if let Some(text) = element.get("transform") {
            state.place = transform(text).map_err(|what| tree.error(number, what))?.then(&state.place);
        }
        let (wide, high) = (state.view.x, state.view.y);
        let across = ((wide * wide + high * high) / 2.0).sqrt();
        let get = |name: &str, whole: f64| self.own(number, name, whole);
        let outlines: Vec<Outline> = match element.name.as_str() {
            "g" | "a" | "switch" => {
                if !layer.is_empty() {
                    state.layer = layer;
                }
                return self.children(number, &state);
            }
            "svg" => {
                let (x, y) = (get("x", wide)?, get("y", high)?);
                return self.view(number, state, Vec2::new(x, y), None);
            }
            "use" => return self.used(number, state),
            "path" => {
                let text = element.get("d").unwrap_or_default();
                if text.trim() == "none" {
                    Vec::new()
                } else {
                    path::outlines(text).map_err(|e| tree.error(number, e))?
                }
            }
            "rect" => {
                let (at, size) =
                    (Vec2::new(get("x", wide)?, get("y", high)?), [get("width", wide)?, get("height", high)?]);
                // One radius counts for both
                let radius =
                    |name: &str, whole: f64| element.get(name).filter(|r| *r != "auto").map(|_| get(name, whole));
                let (rx, ry) = (radius("rx", wide).transpose()?, radius("ry", high).transpose()?);
                let radii = [rx.or(ry).unwrap_or(0.0), ry.or(rx).unwrap_or(0.0)];
                let is_there = size[0] > 0.0 && size[1] > 0.0;
                is_there.then(|| path::rectangle(at, Vec2::new(size[0], size[1]), radii)).into_iter().collect()
            }
            "circle" | "ellipse" => {
                let centre = Vec2::new(get("cx", wide)?, get("cy", high)?);
                let r = get("r", across)?;
                let (rx, ry) = if element.name == "circle" { (r, r) } else { (get("rx", wide)?, get("ry", high)?) };
                (rx > 0.0 && ry > 0.0).then(|| path::ellipse(centre, rx, ry)).into_iter().collect()
            }
            "line" => {
                let end = path::Piece::Line(Vec2::new(get("x2", wide)?, get("y2", high)?));
                vec![Outline { start: Vec2::new(get("x1", wide)?, get("y1", high)?), pieces: vec![end], closed: false }]
            }
            "polyline" | "polygon" => {
                let closed = element.name == "polygon";
                vec![
                    path::points(element.get("points").unwrap_or_default(), closed)
                        .map_err(|e| tree.error(number, e))?,
                ]
            }
            "text" | "tspan" | "flowRoot" => {
                self.leave_out("words that are not paths");
                return Ok(());
            }
            "image" | "foreignObject" => {
                self.leave_out("pictures and pages inside of the file");
                return Ok(());
            }
            _ => return Ok(()),
        };
        if ["clip-path", "mask"].iter().any(|name| element.get(name).is_some_and(|value| value != "none")) {
            self.leave_out("clipping and masks: the whole shapes are there");
        }
        if !state.look.visible || !state.wanted {
            return Ok(());
        }
        if !state.place.is_finite() {
            return Err(tree.error(number, "its place is not a number"));
        }
        let paths: Vec<_> = outlines.iter().filter_map(|outline| outline.at(&state.place)).collect();
        let Look { fill, stroke, fill_cover, stroke_cover, cover, rule, width, .. } = &state.look;
        if paths.is_empty() {
            return Ok(());
        }
        if paths.iter().flat_map(|path| &path.pieces).any(path::is_far) {
            return Err(tree.error(number, "it lies farther away than ten kilometres"));
        }
        // A line gets the mean scale of its place
        let scale = state.place.x.cross(state.place.y).abs().sqrt();
        let width = self.length(number, width, across)? * scale;
        self.svg.shapes.push(Drawn {
            name: element.get("id").unwrap_or_default().to_string(),
            layer: state.layer.to_string(),
            fill: covering(*fill, fill_cover * cover),
            rule: *rule,
            stroke: covering(*stroke, stroke_cover * cover).filter(|_| width > 0.0),
            width,
            paths,
        });
        Ok(())
    }

    /// An `<svg>` or a `<symbol>` with a view of its own.
    fn view(&mut self, number: usize, mut state: State<'a>, at: Vec2, size: Option<[f64; 2]>) -> Result<(), Error> {
        let element = &self.tree.all[number];
        let own = |name: &str, whole: f64| {
            element.get(name).filter(|text| *text != "auto").map_or(Ok(whole), |text| self.length(number, text, whole))
        };
        let (wide, high) = match size {
            Some([wide, high]) => (wide, high),
            None => (own("width", state.view.x)?, own("height", state.view.y)?),
        };
        if !(wide > 0.0 && high > 0.0) {
            return Ok(());
        }
        let mut place = Place { o: at, ..Place::SAME };
        state.view = Vec2::new(wide, high);
        if let Some(text) = element.get("viewBox") {
            let view = path::numbers(text).filter(|view| view.len() == 4 && view[2] > 0.0 && view[3] > 0.0);
            let view = view.ok_or_else(|| self.tree.error(number, "viewBox has not four numbers, or no size"))?;
            place = fitted(&view, Vec2::new(wide, high), element.get("preserveAspectRatio")).then(&place);
            state.view = Vec2::new(view[2], view[3]);
        }
        state.place = place.then(&state.place);
        self.children(number, &state)
    }

    /// `<use>`: another element once more, at another place.
    fn used(&mut self, number: usize, mut state: State<'a>) -> Result<(), Error> {
        let tree = self.tree;
        let element = &tree.all[number];
        let name = element.get("href").unwrap_or_default();
        let Some(&other) = name.strip_prefix('#').and_then(|name| tree.ids.get(name)) else {
            return Err(tree.error(number, format!("it uses \"{name}\", which is not in the file")));
        };
        let at = Vec2::new(self.own(number, "x", state.view.x)?, self.own(number, "y", state.view.y)?);
        let target = &tree.all[other];
        if target.name == "symbol" || target.name == "svg" {
            let side = |name: &str, whole: f64| -> Result<f64, Error> {
                match (element.get(name), target.get(name)) {
                    (Some(text), _) => self.length(number, text, whole),
                    (None, Some(text)) => self.length(other, text, whole),
                    (None, None) => Ok(whole),
                }
            };
            let size = [side("width", state.view.x)?, side("height", state.view.y)?];
            state.look = self.rules.look(target, &state.look);
            return self.view(other, state, at, Some(size));
        }
        state.place = Place { o: at, ..Place::SAME }.then(&state.place);
        self.element(other, &state)
    }
}

/// "translate(1,2) rotate(30)": the last one is done first.
fn transform(text: &str) -> Result<Place, String> {
    let mut all = Place::SAME;
    let mut rest = text.trim_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    while !rest.is_empty() {
        let short: String = rest.chars().take(40).collect();
        let wrong = || format!("the transform \"{short}\" is not known");
        let (name, after) = rest.split_once('(').ok_or_else(wrong)?;
        let (inside, after) = after.split_once(')').ok_or_else(wrong)?;
        let numbers = path::numbers(inside).ok_or_else(wrong)?;
        let one = match (name.trim(), &numbers[..]) {
            ("matrix", &[a, b, c, d, e, f]) => Place::new([a, b], [c, d], [e, f]),
            ("translate", &[x]) => Place::new([1.0, 0.0], [0.0, 1.0], [x, 0.0]),
            ("translate", &[x, y]) => Place::new([1.0, 0.0], [0.0, 1.0], [x, y]),
            ("scale", &[both]) => Place::new([both, 0.0], [0.0, both], [0.0; 2]),
            ("scale", &[x, y]) => Place::new([x, 0.0], [0.0, y], [0.0; 2]),
            ("rotate", &[angle]) => turned(angle, Vec2::ZERO),
            ("rotate", &[angle, x, y]) => turned(angle, Vec2::new(x, y)),
            ("skewX", &[angle]) => Place::new([1.0, 0.0], [angle.to_radians().tan(), 1.0], [0.0; 2]),
            ("skewY", &[angle]) => Place::new([1.0, angle.to_radians().tan()], [0.0, 1.0], [0.0; 2]),
            _ => return Err(wrong()),
        };
        all = one.then(&all);
        rest = after.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
    }
    Ok(all)
}

fn turned(angle: f64, around: Vec2) -> Place {
    // Quarters are exact, so that a turned rectangle stays level
    let quarter = angle / 90.0;
    let (sin, cos) = if quarter.fract() == 0.0 {
        [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][quarter.rem_euclid(4.0) as usize]
    } else {
        angle.to_radians().sin_cos()
    };
    let turn = Place::new([cos, sin], [-sin, cos], [0.0; 2]);
    Place { o: around - turn.way(around), ..turn }
}
