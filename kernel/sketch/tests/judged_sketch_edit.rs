// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ready shapes and changes of drawings against OpenCascade and OpenSCAD: the cases `sketch-edit-*` of
//! `kernel/cases/judged`. Most drawings are raised to plates of 4 mm, which both judges can build in their own way.
//!
//! The reader finds the cases by CARGO_MANIFEST_DIR. `kernel/build.py` gives that only to tests that name it.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;

use body::Shapes;
use feature::{Extrude, extrude};
use geom::Frame;
use judged::{Case, Ours, compare};
use num::{Matrix, Result, Vec3};
use sketch::edit::{self, Bevel, Row, ends_of_curve};
use sketch::shapes::touch::{self, Demand, LineDemand};
use sketch::shapes::{self, Size};
use sketch::solver::Entity;
use sketch::{Border, Curve, CurveKind, Drawing, areas};
use std::f64::consts::PI;

/// The height of the plates.
const HEIGHT: f64 = 4.0;

fn at(row: &[f64]) -> Vec3 {
    Vec3::new(row[0], row[1], 0.0)
}

fn raised(borders: &[Border], solid: bool) -> Result<Ours> {
    let mut shapes = Shapes::default();
    let step = Extrude { place: Frame::WORLD, borders, start: 0.0, end: HEIGHT, taper: [0.0; 2], solid };
    let body = extrude(&mut shapes, &step)?;
    ours::body(&shapes, &body)
}

/// The areas of a drawing as plates.
fn plate(drawing: &Drawing) -> Result<Ours> {
    let borders: Vec<Border> = areas(drawing)?.into_iter().flat_map(|area| area.borders).collect();
    raised(&borders, true)
}

/// One curve as a wall.
fn wall(drawing: &Drawing, curve: u32) -> Result<Ours> {
    raised(&[vec![(curve, drawing.segment(curve)?)]], false)
}

/// Closes a curve with the straight line between its ends.
fn with_chord(drawing: &mut Drawing, curve: u32) -> Result<Ours> {
    let [start, end] = ends_of_curve(drawing, curve)?.expect("an open curve");
    let kind = sketch::CurveKind::Line { start: end, end: start };
    drawing.curves.push(sketch::Curve { kind, construction: false, reference: false });
    plate(drawing)
}

fn shape(case: &Case) -> Result<Ours> {
    let mut drawing = Drawing::default();
    let d = &mut drawing;
    let points = || -> Vec<Vec3> { case.rows("points").iter().map(|row| at(row)).collect() };
    let number = |name: &str| case.number(name);
    let turned = || {
        let (sin, cos) = number("turn").to_radians().sin_cos();
        Vec3::new(cos, sin, 0.0) * number("a")
    };
    let count = || number("count") as u32;
    match case.word("how") {
        "line_middle" => {
            let p = points();
            let line = shapes::line_by_middle(d, p[0], p[1])?;
            return wall(&drawing, line);
        }
        "rectangle_two" => _ = shapes::rectangle(d, points()[0], points()[1])?,
        "rectangle_three" => _ = shapes::rectangle_turned(d, points()[0], points()[1], points()[2])?,
        "rectangle_middle" => _ = shapes::rectangle_about(d, points()[0], points()[1])?,
        how @ ("polygon_inside" | "polygon_around") => {
            let radius = number("radius");
            let size = if how == "polygon_inside" { Size::Inside(radius) } else { Size::Around(radius) };
            shapes::polygon(d, at(&case.list("centre")), count(), size, number("angle").to_radians())?;
        }
        "polygon_side" => _ = shapes::polygon_on_side(d, points()[0], points()[1], count())?,
        "slot_centres" => _ = shapes::slot(d, points()[0], points()[1], number("width"))?,
        "slot_middle" => _ = shapes::slot_about(d, points()[0], points()[1], number("width"))?,
        "slot_overall" => _ = shapes::slot_overall(d, points()[0], points()[1], number("width"))?,
        "slot_three" => _ = shapes::slot_along(d, points()[0], points()[1], points()[2], number("width"))?,
        "slot_centre" => {
            shapes::slot_bent(d, points()[0], points()[1], number("sweep").to_radians(), number("width"))?;
        }
        "circle_two" => _ = shapes::circle_across(d, points()[0], points()[1])?,
        "circle_three" => _ = shapes::circle_through(d, [points()[0], points()[1], points()[2]])?,
        "arc_three" => {
            let arc = shapes::arc(d, points()[0], points()[1], points()[2])?;
            return with_chord(d, arc);
        }
        "arc_centre" => {
            let arc = shapes::arc_by_centre(d, points()[0], points()[1], points()[2])?;
            return with_chord(d, arc);
        }
        "arc_swept" => {
            let arc = shapes::arc_swept(d, points()[0], points()[1], number("sweep").to_radians())?;
            return with_chord(d, arc);
        }
        "arc_onwards" => {
            let line = shapes::line(d, points()[0], points()[1])?;
            let arc = shapes::arc_onwards(d, line, points()[1], points()[2])?;
            // Only the arc and its chord enclose the plate; the line before it ends in their corner.
            return with_chord(d, arc);
        }
        "ellipse" => _ = shapes::ellipse(d, at(&case.list("centre")), turned(), number("b"))?,
        "ellipse_angles" => {
            let (start, sweep) = (number("first").to_radians(), number("sweep").to_radians());
            let piece = shapes::ellipse_swept(d, at(&case.list("centre")), turned(), number("b"), start, sweep)?;
            return with_chord(d, piece);
        }
        "ellipse_ends" => {
            let ends = [points()[0], points()[1]];
            let piece = shapes::ellipse_between(d, at(&case.list("centre")), turned(), number("b"), ends)?;
            return with_chord(d, piece);
        }
        "conic" => {
            let conic = shapes::conic(d, points()[0], points()[1], points()[2], number("rho"))?;
            return with_chord(d, conic);
        }
        other => panic!("no shape {other}"),
    }
    plate(&drawing)
}

#[test]
fn ready_shapes() {
    compare("sketch-edit-shapes", shape);
}

/// A curve from a row of numbers: `judges/ops/sketch-edit-changes.py` says what they mean.
fn add(drawing: &mut Drawing, row: &[f64]) -> Result<u32> {
    let p = |i: usize| at(&row[i..]);
    let turned = |length: f64, angle: f64| Vec3::new(angle.cos(), angle.sin(), 0.0) * length;
    match row[0] as u32 {
        1 => shapes::line(drawing, p(1), p(3)),
        2 => shapes::arc(drawing, p(1), p(3), p(5)),
        3 => {
            let (major, minor, turn) = (row[3], row[4], row[5].to_radians());
            let place = |t: f64| {
                let (sin, cos) = t.to_radians().sin_cos();
                p(1) + turned(major * cos, turn) + turned(minor * sin, turn + PI / 2.0)
            };
            let ends = [row[6].min(row[7]), row[6].max(row[7])].map(place);
            shapes::ellipse_between(drawing, p(1), turned(major, turn), minor, ends)
        }
        4 => {
            let points = [p(1), p(3), p(5), p(7)].map(|place| drawing.point(place)).to_vec();
            let kind = CurveKind::Control { points, degree: 3, closed: false };
            drawing.curves.push(Curve { kind, construction: false, reference: false });
            Ok(drawing.curves.len() as u32 - 1)
        }
        5 => shapes::circle(drawing, p(1), row[3]),
        6 => shapes::ellipse(drawing, p(1), turned(row[3], row[5].to_radians()), row[4]),
        other => panic!("no curve of the kind {other}"),
    }
}

fn drawn(case: &Case) -> Result<Drawing> {
    let mut drawing = Drawing::default();
    for row in case.rows("curves") {
        add(&mut drawing, &row)?;
    }
    Ok(drawing)
}

/// The curves that are there, not erased ones.
fn left(drawing: &Drawing) -> impl Iterator<Item = u32> {
    (0..drawing.curves.len() as u32).filter(|&curve| drawing.curves[curve as usize].kind != CurveKind::Gone)
}

/// A place where the curve of a row begins or ends, before anything has changed.
fn corner(rows: &[Vec<f64>], curve: usize) -> Result<Vec3> {
    let next = &rows[(curve + 1) % rows.len()];
    let mut alone = [Drawing::default(), Drawing::default()];
    let mut ends = Vec::new();
    for (drawing, row) in alone.iter_mut().zip([&rows[curve], next]) {
        let curve = add(drawing, row)?;
        let segment = drawing.segment(curve)?;
        ends.push([segment.start_point(), segment.end_point()]);
    }
    let mut pairs = ends[0].iter().flat_map(|a| ends[1].iter().map(move |b| (*a, *b)));
    // Two curves may meet at both their ends. The corner is where the first one ends, as its row says.
    let first = &rows[curve];
    let last = match first[0] as u32 {
        3 => {
            let turn = first[5].to_radians();
            let (sin, cos) = first[7].to_radians().sin_cos();
            let (x, y) = (first[3] * cos, first[4] * sin);
            at(&first[1..]) + Vec3::new(x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos(), 0.0)
        }
        _ => at(&first[first.len() - 2..]),
    };
    let found = pairs.find(|(a, b)| (*a - *b).length() < 1e-9 && (*a - last).length() < 1e-9);
    Ok(found.expect("a corner of both curves").0)
}

/// Whether every end meets exactly one other end: nothing is left over, and nothing is open.
fn closes(drawing: &Drawing) -> Result<()> {
    let mut ends = Vec::new();
    for curve in left(drawing) {
        let segment = drawing.segment(curve)?;
        let two = [segment.start_point(), segment.end_point()];
        if (two[0] - two[1]).length() > 1e-6 {
            ends.extend(two);
        }
    }
    for end in &ends {
        let there = ends.iter().filter(|other| (**other - *end).length() < 1e-6).count();
        assert_eq!(there, 2, "{there} curves end in {end:?}");
    }
    Ok(())
}

fn moving(x: f64, y: f64) -> Matrix {
    Matrix { origin: Vec3::new(x, y, 0.0), ..Matrix::IDENTITY }
}

fn change(case: &Case) -> Result<Ours> {
    let how = case.word("how");
    let mut drawing = drawn(case)?;
    let d = &mut drawing;
    let everything: Vec<Entity> = (0..d.curves.len()).map(Entity::Curve).collect();
    match how {
        "round" | "bevel" | "bevel_angle" => {
            let rows = case.rows("curves");
            for row in case.rows("corners") {
                let place = corner(&rows, row[0] as usize)?;
                let (one, two) = (row[0] as u32, (row[0] as usize + 1) as u32 % rows.len() as u32);
                // Towards what stays: into each curve from the corner.
                let near = |d: &Drawing, curve: u32| -> Result<Vec3> {
                    let s = d.segment(curve)?;
                    let middle = s.curve.point((s.start + s.end) / 2.0);
                    Ok(place + (middle - place) * 1e-3)
                };
                let (one, two) = ((one, near(d, one)?), (two, near(d, two)?));
                match how {
                    "round" => sketch::round_corner(d, one, two, row[1])?,
                    "bevel" => edit::bevel_corner(d, one, two, Bevel::Distances(row[1], row[2]))?,
                    _ => {
                        let size = case.two("size");
                        edit::bevel_corner(d, one, two, Bevel::Angle(size[0], size[1].to_radians()))?
                    }
                };
            }
            closes(d)?;
        }
        "steps" => {
            take(case, d)?;
            closes(d)?;
        }
        "pieces" => {
            let after = take(case, d)?;
            let mut lengths = Vec::new();
            for &curve in &after {
                lengths.push(d.segment(curve)?.length());
            }
            let together = lengths.iter().sum();
            let shortest = lengths.iter().copied().fold(f64::INFINITY, f64::min);
            let longest = lengths.iter().copied().fold(0.0, f64::max);
            let mut numbers = vec![("pieces", lengths.len() as f64), ("together", together)];
            if case.rows("steps")[0][0] != 6.0 {
                numbers.extend([("shortest", shortest), ("longest", longest)]);
            }
            return Ok(Ours::numbers(&numbers));
        }
        "copy" => {
            let [x, y] = case.two("by");
            let mut by = edit::turning(Vec3::ZERO, case.number("turn").to_radians());
            by.origin = Vec3::new(x, y, 0.0);
            edit::copy(d, &everything, &by)?;
            return each(d, everything.len());
        }
        "scale" => {
            _ = edit::place(d, &everything, &edit::scaling(at(&case.list("centre")), case.two("scale")))?;
        }
        _ => return linked(case, d, &everything),
    }
    plate(d)
}

/// Every group of curves as a plate of its own: copies may lie closer together than an outline can tell.
fn each(drawing: &Drawing, size: usize) -> Result<Ours> {
    let mut borders = Vec::new();
    let all: Vec<u32> = left(drawing).collect();
    for group in all.chunks(size) {
        let curves = group.iter().map(|&curve| drawing.curves[curve as usize].clone()).collect();
        let alone = Drawing { points: drawing.points.clone(), curves, ..Drawing::default() };
        closes(&alone)?;
        borders.extend(areas(&alone)?.into_iter().flat_map(|area| area.borders));
    }
    raised(&borders, true)
}

/// Does what the rows `steps` say and gives the curves that are there then.
fn take(case: &Case, d: &mut Drawing) -> Result<Vec<u32>> {
    for step in case.rows("steps") {
        let curve = step[1] as u32;
        let place = at(&step[2..]);
        match step[0] as u32 {
            1 => _ = edit::trim(d, curve, place)?,
            2 => _ = edit::extend(d, curve, place)?,
            3 => _ = edit::extend_to(d, curve, place)?,
            4 => _ = edit::break_up(d, curve)?,
            5 => _ = edit::split(d, curve, place)?,
            6 => _ = edit::join(d, curve, step[2] as u32)?,
            other => panic!("no step {other}"),
        }
    }
    Ok(left(d).collect())
}

/// Copies that follow: the original is drawn elsewhere, copied, and then put where the judges have it.
fn linked(case: &Case, d: &mut Drawing, what: &[Entity]) -> Result<Ours> {
    let [x, y] = case.two("start");
    d.shift(what, &moving(x, y))?;
    let gone = || case.rows("gone").into_iter().filter(|row| row[0] < 99.0);
    let link = match case.word("how") {
        "mirror" => {
            let ends = case.rows("line");
            let line = shapes::line(d, at(&ends[0]), at(&ends[1]))?;
            d.curves[line as usize].construction = true;
            edit::mirror(d, what, line)?
        }
        "rows" => {
            let middle = case.two("middle");
            let rows: Vec<Row> = (case.rows("rows").iter().zip(middle))
                .map(|(row, middle)| Row {
                    direction: at(row),
                    count: row[2] as u32,
                    spacing: row[3],
                    symmetric: middle > 0.0,
                })
                .collect();
            let gone: Vec<[i64; 2]> = gone().map(|row| [row[0] as i64, row[1] as i64]).collect();
            edit::pattern_rows(d, what, &rows[0], Some(&rows[1]), &gone)?
        }
        _ => {
            let centre = d.point(at(&case.list("centre")));
            let gone: Vec<i64> = gone().map(|row| row[0] as i64).collect();
            let (count, total) = (case.number("count") as u32, case.number("total").to_radians());
            edit::pattern_around(d, what, centre, count, total, case.number("middle") > 0.0, &gone)?
        }
    };
    d.shift(what, &moving(-x, -y))?;
    link.follow(d)?;
    // The mirror itself is no part of the outline.
    let drawn = d.curves.iter().filter(|curve| !curve.construction).cloned().collect();
    each(&Drawing { curves: drawn, ..d.clone() }, what.len())
}

#[test]
fn changes_of_curves() {
    compare("sketch-edit-changes", change);
}

/// Circles and lines that touch, all of them: their numbers in the order of `judges/ops/sketch-edit-touch.py`.
fn touching(case: &Case) -> Result<Ours> {
    let rows = case.rows("demands");
    // The curves come first, because the demands borrow them.
    let mut curves = Vec::new();
    for row in &rows {
        curves.push(match row[0] as u32 {
            3 | 5 => {
                let mut alone = Drawing::default();
                let curve = add(&mut alone, &row[1..])?;
                Some(alone.segment(curve)?)
            }
            _ => None,
        });
    }
    let lists = |names: [&str; 3], found: Vec<[f64; 3]>| {
        let list = |i: usize| if found.is_empty() { vec![0.0] } else { found.iter().map(|one| one[i]).collect() };
        let mut values = vec![("count".to_string(), vec![found.len() as f64])];
        values.extend((0..3).filter(|&i| !names[i].is_empty()).map(|i| (names[i].to_string(), list(i))));
        Ours { values, ..Ours::default() }
    };
    if case.word("how") == "centres" {
        let demand = |i: usize| match &curves[i] {
            Some(curve) => Demand::Touches(curve),
            None => Demand::Passes(at(&rows[i][1..])),
        };
        // Length and box of each curve, in the order of their lengths.
        let mut all: Vec<[f64; 5]> = Vec::new();
        for piece in touch::centres(&demand(0), &demand(1), case.number("reach"))? {
            let (low, high) = piece.bounds();
            all.push([piece.length(), low.x, low.y, high.x, high.y]);
        }
        let steps = |one: &[f64; 5]| one.map(|x| (x / 2e-3).round_ties_even());
        all.sort_by(|a, b| steps(a).partial_cmp(&steps(b)).expect("numbers"));
        let list = |i: usize| all.iter().map(|one| one[i]).collect::<Vec<f64>>();
        let mut values = vec![("count".to_string(), vec![all.len() as f64])];
        let names = ["lengths", "low_x", "low_y", "high_x", "high_y"];
        values.extend(names.iter().enumerate().map(|(i, name)| (name.to_string(), list(i))));
        return Ok(Ours { values, ..Ours::default() });
    }
    if case.word("how") == "lines" {
        let demands: Vec<LineDemand> = (rows.iter().zip(&curves))
            .map(|(row, curve)| match (row[0] as u32, curve) {
                (1, _) => LineDemand::Passes(at(&row[1..])),
                (6, _) => LineDemand::Along(at(&row[1..])),
                (_, Some(curve)) => LineDemand::Touches(curve),
                _ => panic!("no demand"),
            })
            .collect();
        let mut found = Vec::new();
        for line in touch::lines(&demands)? {
            for place in &line.touches {
                let beside = (place.point - line.point).cross(line.direction).length();
                assert!(beside < 1e-6, "{place:?} lies {beside} mm beside the line");
            }
            // The direction upwards, and the distance to the left of it.
            let way = if line.direction.y < 0.0 { -line.direction } else { line.direction };
            found.push([way.y.atan2(way.x).to_degrees(), way.x * line.point.y - way.y * line.point.x, 0.0]);
        }
        sort(&mut found);
        return Ok(lists(["angles", "offsets", ""], found));
    }
    let demands: Vec<Demand> = (rows.iter().zip(&curves))
        .map(|(row, curve)| match (row[0] as u32, curve) {
            (1, _) => Demand::Passes(at(&row[1..])),
            (2, _) => Demand::Radius(row[1]),
            (4, _) => Demand::Centre(at(&row[1..])),
            (3, Some(curve)) => Demand::Touches(curve),
            (5, Some(curve)) => Demand::CentreOn(curve),
            _ => panic!("no demand"),
        })
        .collect();
    let mut found = Vec::new();
    for round in touch::circles(&demands)? {
        for place in &round.touches {
            let beside = ((place.point - round.centre).length() - round.radius).abs();
            assert!(beside < 1e-6 * round.radius.max(1.0), "{place:?} lies {beside} mm beside the circle");
        }
        found.push([round.radius, round.centre.x, round.centre.y]);
    }
    sort(&mut found);
    Ok(lists(["radii", "x", "y"], found))
}

/// From small to large, where differences below 2e-5 do not count.
fn sort(found: &mut [[f64; 3]]) {
    let steps = |one: &[f64; 3]| one.map(|x| (x / 2e-5).round_ties_even());
    found.sort_by(|a, b| steps(a).partial_cmp(&steps(b)).expect("numbers"));
}

#[test]
fn touching_circles_and_lines() {
    compare("sketch-edit-touch", touching);
}
