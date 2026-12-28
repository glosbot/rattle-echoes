// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Texts in every form: `cargo run --release -p show --example text FOLDER`.
//!
//! The letters are those of DejaVu Sans, Liberation Sans or Arial, whichever this computer has first.

use body::{Body, Shapes};
use feature::{End, Ends, Extrude, Relief, Seat, extrude, letters_straight, letters_wrapped};
use geom::{Curve, Frame, Segment, Spline, Surface};
use io::font::{Face, Library};
use num::{Vec2, Vec3};
use show::Show;
use sketch::letters::bidi::Base;
use sketch::letters::{
    Align, Fit, Flow, Level, Place, Setting, Shaping, Side, Style, Text, TextAlong, TextBox, TextPath, TextPoint,
    Words, draw_in,
};
use std::error::Error;
use std::f64::consts::PI;
use std::path::PathBuf;

type Done<T> = Result<T, Box<dyn Error>>;

/// The fonts of this computer.
fn library() -> Done<Library> {
    let mut folders = vec![PathBuf::from("/usr/share/fonts"), PathBuf::from("/Library/Fonts")];
    // A library looks into one folder, not into those inside of it.
    let mut at = 0;
    while at < folders.len() {
        if let Ok(inside) = std::fs::read_dir(&folders[at]) {
            folders.extend(inside.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()));
        }
        at += 1;
    }
    folders.extend(std::env::var("WINDIR").map(|windows| PathBuf::from(windows).join("Fonts")));
    Ok(Library::read(&folders)?)
}

/// One that has Latin, Arabic and Hebrew letters or at least the first.
fn font(library: &Library) -> Done<Face> {
    let known = ["DejaVu Sans", "Liberation Sans", "Arial"];
    let found = known.iter().find_map(|name| library.face(name, false, false).ok());
    found.ok_or_else(|| format!("this computer has none of these fonts: {known:?}").into())
}

/// Raises areas to plates.
fn plates(shapes: &mut Shapes, areas: &[sketch::Area], start: f64, end: f64) -> Done<Vec<Body>> {
    let mut out = Vec::new();
    for area in areas {
        let step = Extrude { place: Frame::WORLD, borders: &area.borders, start, end, taper: [0.0; 2], solid: true };
        out.push(extrude(shapes, &step)?);
    }
    Ok(out)
}

/// A text as raised letters, whatever overlaps joined.
fn raised(shapes: &mut Shapes, text: &str, height: f64, place: Place, style: &Style, font: &Face) -> Done<Vec<Body>> {
    let text = Text { text: text.to_string(), height, spacing: 0.0, place };
    plates(shapes, &draw_in(&text, style, font)?.joined()?, 0.0, 2.0)
}

/// A path as a row of small balls below the letters.
fn beads(shapes: &mut Shapes, path: &[Segment]) -> Done<Vec<Body>> {
    let mut out = Vec::new();
    for segment in path {
        let count = (segment.length() / 8.0).ceil() as u32;
        for i in 0..=count {
            let t = segment.start + (segment.end - segment.start) * f64::from(i) / f64::from(count);
            out.push(feature::sphere(shapes, segment.curve.point(t) - Vec3::new(0.0, 0.0, 1.0), 0.5)?);
        }
    }
    Ok(out)
}

fn main() -> Done<()> {
    let mut show = Show::new()?;
    let library = library()?;
    let font = font(&library)?;
    let shapes = &mut Shapes::default();
    let by_font = |flow| Style { setting: Setting::Font { shaping: Shaping::default(), flow }, ..Style::default() };
    let mixed = by_font(Flow::Mixed(Base::Auto));
    let above = Vec3::new(0.0, -0.5, 1.0);
    let v = |x: f64, y: f64| Vec3::new(x, y, 0.0);

    let ellipse = Curve::Ellipse { frame: Frame::WORLD, major: 60.0, minor: 30.0 };
    let points = vec![v(-60.0, -60.0), v(-20.0, -10.0), v(20.0, -110.0), v(60.0, -60.0)];
    let wave = Spline { degree: 3, knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    let over = Segment { curve: ellipse, start: PI, end: 0.0 };
    let wave = Segment { curve: Curve::Spline(wave.into()), start: 0.0, end: 1.0 };
    let mut all = Vec::new();
    for (words, path) in [("along an ellipse", &over), ("and along a spline", &wave)] {
        let path = vec![path.clone()];
        let place = TextPath { path: path.clone(), above: true, across: Align::Middle };
        all.extend(raised(shapes, words, 8.0, Place::Path(place), &mixed, &font)?);
        all.extend(beads(shapes, &path)?);
    }
    show.from(above).add("text", "along a spline or an ellipse", shapes, &all.iter().collect::<Vec<_>>())?;

    let line = |y: f64| {
        let curve = Curve::Line { origin: v(0.0, y), direction: v(1.0, 0.0) };
        vec![Segment { curve, start: 0.0, end: 110.0 }]
    };
    let along = |path: Vec<Segment>, fit, mirrored| {
        let on = TextPath { path, above: true, across: Align::Start };
        Place::Along(TextAlong { on, fit, mirrored, upside_down: false })
    };
    let under = Style { underlined: true, ..mixed.clone() };
    let circle = Curve::Circle { frame: Frame { origin: v(55.0, -75.0), ..Frame::WORLD }, radius: 30.0 };
    let ring = vec![Segment { curve: circle, start: PI, end: -PI }];
    let mut all = Vec::new();
    for (words, path, fit, mirrored, style) in [
        ("under a line", line(0.0), Fit::Refuse, false, &under),
        ("more room", line(-15.0), Fit::Spaces, false, &mixed),
        ("wide letters", line(-30.0), Fit::Letters, false, &mixed),
        ("mirrored", line(12.0), Fit::Refuse, true, &mixed),
        ("all around a ring * ", ring, Fit::Spaces, false, &under),
    ] {
        all.extend(beads(shapes, &path)?);
        all.extend(raised(shapes, words, 8.0, along(path, fit, mirrored), style, &font)?);
    }
    let name = "underlined, stretched to the length of the path, mirrored along a path";
    show.from(above).add("text", name, shapes, &all.iter().collect::<Vec<_>>())?;

    let point = |x: f64, y: f64| TextPoint {
        at: Vec2::new(x, y),
        across: Side::Left,
        down: Level::Baseline,
        mirrored: false,
        upside_down: false,
        angle: 0.0,
    };
    let point = |x, y| Place::Point(point(x, y));
    let mut all = raised(shapes, "السلام 2026 عليكم", 14.0, point(0.0, 0.0), &mixed, &font)?;
    all.extend(raised(shapes, "שלום (abc) עולם", 14.0, point(0.0, -24.0), &mixed, &font)?);
    show.from(above).add("text", "right to left and joined scripts", shapes, &all.iter().collect::<Vec<_>>())?;

    let mut all = Vec::new();
    for (y, words, style) in [
        (0.0, "plain", mixed.clone()),
        (-14.0, "bold", Style { bold: 1.0 / 12.0, ..mixed.clone() }),
        (-28.0, "leaning", Style { slant: 0.21, ..mixed.clone() }),
        (-42.0, "narrow", Style { width: 0.6, ..mixed.clone() }),
        (-56.0, "struck", Style { struck: true, ..mixed.clone() }),
    ] {
        all.extend(raised(shapes, words, 8.0, point(0.0, y), &style, &font)?);
    }
    show.from(above).add("text", "bold, slanted and narrow by computation", shapes, &all.iter().collect::<Vec<_>>())?;

    let mut all = Vec::new();
    for (x, across, down) in
        [(0.0, Align::Start, Align::Start), (45.0, Align::Middle, Align::Middle), (90.0, Align::End, Align::End)]
    {
        let (low, high) = (Vec2::new(x, 0.0), Vec2::new(x + 40.0, 50.0));
        let frame = TextBox { low, high, across, down, mirrored: false, upside_down: false, angle: 0.0 };
        let style = Style { words: Words::Break, ..mixed.clone() };
        let words = "A long and extraordinary word";
        all.extend(raised(shapes, words, 6.0, Place::Box(frame), &style, &font)?);
        let place = Frame { origin: Vec3::new(x + 20.0, 25.0, -2.0), ..Frame::WORLD };
        all.push(feature::cuboid(shapes, &place, Vec3::new(40.0, 50.0, 1.0))?);
    }
    show.from(above).add("text", "in a frame, aligned, long words broken", shapes, &all.iter().collect::<Vec<_>>())?;

    // Around corners.
    let at = |a: Vec3, b: Vec3| {
        let curve = Curve::Line { origin: a, direction: (b - a) / (b - a).length() };
        Segment { curve, start: 0.0, end: (b - a).length() }
    };
    let corners = [v(0.0, 0.0), v(35.0, 30.0), v(70.0, 0.0), v(110.0, 0.0)];
    let path: Vec<Segment> = corners.windows(2).map(|p| at(p[0], p[1])).collect();
    let mut all = beads(shapes, &path)?;
    all.extend(raised(shapes, "over the roof and on", 8.0, along(path, Fit::Refuse, false), &under, &font)?);
    show.from(above).add("text", "along lines and around corners", shapes, &all.iter().collect::<Vec<_>>())?;

    // Below: the same letters without the rules of the font.
    let without = Shaping { kerning: false, ligatures: false, ..Shaping::default() };
    let apart = Setting::Font { shaping: without, flow: Flow::Mixed(Base::Auto) };
    let apart = Style { setting: apart, ..Style::default() };
    let words = "AVATAR fi ffl e\u{301}a\u{308}";
    let mut all = raised(shapes, words, 12.0, point(0.0, 0.0), &mixed, &font)?;
    all.extend(raised(shapes, words, 12.0, point(0.0, -20.0), &apart, &font)?);
    show.from(above).add("text", "ligatures, pairs and accents", shapes, &all.iter().collect::<Vec<_>>())?;

    // A ball marks each point.
    let mut all = Vec::new();
    for (x, across, down) in
        [(0.0, Side::Left, Level::Baseline), (90.0, Side::Middle, Level::Middle), (170.0, Side::Right, Level::Top)]
    {
        let at = TextPoint { at: Vec2::new(x, 0.0), across, down, mirrored: false, upside_down: false, angle: 0.0 };
        let style = Style { tab: Some(4), ..mixed.clone() };
        all.extend(raised(shapes, "two lines\na\ttab", 8.0, Place::Point(at), &style, &font)?);
        all.push(feature::sphere(shapes, v(x, 0.0), 1.5)?);
    }
    show.from(above).add("text", "beside a point, several lines, tabs", shapes, &all.iter().collect::<Vec<_>>())?;

    let mut all = raised(shapes, "underlined", 10.0, point(0.0, 0.0), &under, &font)?;
    let struck = Style { struck: true, ..mixed.clone() };
    all.extend(raised(shapes, "struck", 10.0, point(0.0, -20.0), &struck, &font)?);
    show.from(above).add("text", "lines under and through", shapes, &all.iter().collect::<Vec<_>>())?;

    let mut all = Vec::new();
    for (x, words, flow) in [(0.0, "DOWN", Flow::Down), (25.0, "UP", Flow::Up)] {
        all.extend(raised(shapes, words, 10.0, point(x, 0.0), &by_font(flow), &font)?);
        all.push(feature::sphere(shapes, v(x + 5.0, 3.0), 1.0)?);
    }
    show.from(above).add("text", "letters below each other", shapes, &all.iter().collect::<Vec<_>>())?;

    // Curves of both kinds, bold and italic files, and a variable font where there is one.
    let mut all = Vec::new();
    let mut y = 0.0;
    for (family, bold, italic) in [
        ("DejaVu Sans", false, false),
        ("Liberation Serif", true, true),
        ("Times New Roman", true, true),
        ("Inter", false, false),
        ("Inter Variable", false, false),
        ("Bahnschrift", false, false),
        ("Cantarell", true, false),
    ] {
        if let Ok(face) = library.face(family, bold, italic) {
            all.extend(raised(shapes, family, 8.0, point(0.0, y), &mixed, &face)?);
            y -= 15.0;
        }
    }
    show.from(above).add("text", "fonts of every kind", shapes, &all.iter().collect::<Vec<_>>())?;

    // Straight onto a block, into it, and onto a ball.
    let areas = |words: &str, height: f64| -> Done<Vec<sketch::Area>> {
        let at = TextPoint {
            at: Vec2::ZERO,
            across: Side::DrawnMiddle,
            down: Level::DrawnMiddle,
            mirrored: false,
            upside_down: false,
            angle: 0.0,
        };
        let text = Text { text: words.to_string(), height, spacing: 0.0, place: Place::Point(at) };
        Ok(draw_in(&text, &mixed, &font)?.joined()?)
    };
    let mut all = Vec::new();
    for (x, words, relief) in [(0.0, "up", Relief::Raised), (45.0, "in", Relief::Cut)] {
        let block = Frame { origin: v(x, 0.0), ..Frame::WORLD };
        let block = feature::cuboid(shapes, &block, Vec3::new(38.0, 30.0, 12.0))?;
        let top = Frame { origin: Vec3::new(x, 0.0, 6.0), ..Frame::WORLD };
        all.push(letters_straight(shapes, &block, &areas(words, 18.0)?, &top, 5.0, relief, Ends::Flat)?);
    }
    for (x, words, relief) in [(0.0, "on", Relief::Raised), (45.0, "in", Relief::Cut)] {
        let ball = feature::sphere(shapes, v(x, -50.0), 20.0)?;
        let over = Frame { origin: Vec3::new(x, -50.0, 30.0), ..Frame::WORLD };
        all.push(letters_straight(shapes, &ball, &areas(words, 14.0)?, &over, 4.0, relief, Ends::Along)?);
    }
    let name = "raised from flat and round faces or cut into them";
    show.from(Vec3::new(0.35, -0.75, 1.0)).add("text", name, shapes, &all.iter().collect::<Vec<_>>())?;

    let mut all = Vec::new();
    for (x, low, high, words, relief) in [
        (0.0, 20.0, 20.0, "rod", Relief::Raised),
        (55.0, 20.0, 20.0, "rod", Relief::Cut),
        (110.0, 22.0, 12.0, "cone", Relief::Raised),
    ] {
        let end = |z: f64, radius: f64| End { centre: Vec3::new(x, 0.0, z), radius };
        let rod = feature::cone(shapes, end(0.0, low), end(35.0, high))?;
        let found = body::topology(shapes, &rod)?;
        let wall = found
            .faces
            .iter()
            .position(|face| !matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. }));
        let wall = wall.ok_or("a rod without a wall")? as u32;
        let seat = Seat { point: Vec3::new(x, -(low + high) / 2.0, 17.5), direction: v(1.0, 0.0) };
        all.push(letters_wrapped(shapes, &rod, wall, &areas(words, 13.0)?, &seat, 4.0, relief)?);
    }
    let front = Vec3::new(0.2, -1.0, 0.5);
    show.from(front).add("text", "bent around a cylinder or cone", shapes, &all.iter().collect::<Vec<_>>())?;
    Ok(())
}
