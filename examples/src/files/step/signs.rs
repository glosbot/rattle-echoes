// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The bearing flange: what was read from its file is painted onto its faces and written beside them in the signs of a
//! drawing.

use crate::draw::{border, circle, level, raise, rod, round_hole, together};
use crate::{Look, Stage};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec2, Vec3,
    curve::Curve,
    drawing::{Ink, font, notes},
    file::{
        exact,
        step::Step,
        step::pmi::*,
        step::{Spot, Thing},
    },
    surface::Surface,
};

/// The circles around a face: their centres and radii, the largest first.
pub(super) fn circles(body: &exact::Body, face: &exact::Face) -> Vec<(Vec3, f64)> {
    let sides = face.loops.iter().flat_map(|border| match border {
        exact::Loop::Edges(sides) => &sides[..],
        _ => &[],
    });
    let mut found: Vec<(Vec3, f64)> = sides
        .filter_map(|side| match &body.edges[side.edge as usize].curve.curve {
            Curve::Circle { frame, radius } => Some((frame.origin, *radius)),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found
}

/// A thin skin of paint on a face that was read, so that one sees which face is meant.
fn paint(shapes: &mut Shapes, body: &exact::Body, spot: &Spot, place: &Matrix) -> Result<Body> {
    let Thing::Face(_, number) = spot.thing else { return Err(Error::argument("not a face")) };
    let face = &body.faces[number as usize];
    let round = circles(body, face);
    let (centre, outer) = *round.first().ok_or_else(|| Error::argument("a face without a circle"))?;
    let skin = if let Surface::Cylinder { radius, .. } = face.surface {
        let low = round.iter().map(|c| c.0.z).fold(f64::MAX, f64::min);
        let high = round.iter().map(|c| c.0.z).fold(f64::MIN, f64::max);
        let (a, b) = if face.flipped { (radius - 0.3, radius) } else { (radius, radius + 0.3) };
        let ring = [circle(Vec3::new(centre.x, centre.y, 0.0), b), round_hole(Vec3::new(centre.x, centre.y, 0.0), a)];
        raise(shapes, &level(low), &ring, high - low)?
    } else {
        let flat = |p: Vec3| Vec3::new(p.x, p.y, 0.0);
        let mut rings = vec![circle(flat(centre), outer)];
        rings.extend(round[1..].iter().map(|&(c, r)| round_hole(flat(c), r)));
        raise(shapes, &level(centre.z), &rings, 0.3)?
    };
    echoes_kernel::moved(shapes, &skin, place)
}

/// The signs of a drawing as thin wires in the upright plane at `y`.
fn mark(stage: &mut Stage, name: &str, ink: &Ink, y: f64) -> Result<()> {
    let turn = Matrix { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, origin: Vec3::Y * y };
    let mut lines: Vec<_> = ink.strokes.iter().map(|stroke| stroke.curve.clone()).collect();
    for words in &ink.words {
        lines.extend(font::strokes(words)?);
    }
    // Round strokes as short straight ones: the signs have arcs that are tighter than the wire is thick.
    let mut rods = Vec::new();
    for curve in &lines {
        let round = !matches!(curve.curve, Curve::Line { .. });
        let pieces = if round { ((curve.end - curve.start).abs() / 0.7).ceil() as u32 } else { 1 };
        let point = |k: u32| {
            let p = curve.curve.point(curve.start + (curve.end - curve.start) * f64::from(k) / f64::from(pieces));
            turn.point(p)
        };
        for k in 0..pieces {
            rods.push(rod(&mut stage.shapes, point(k), point(k + 1), 0.2)?);
        }
    }
    // Arrow heads and datum triangles are black areas on paper: here they are thin plates.
    let plane = Frame { origin: Vec3::Y * (y + 0.2), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    for fill in &ink.fills {
        let borders: Vec<_> = fill.borders.iter().map(|one| border(one.iter().cloned())).collect();
        rods.push(raise(&mut stage.shapes, &plane, &borders, 0.4)?);
    }
    stage.mark(name, together(&rods)?)
}

/// Colours the faces that the file speaks of and writes beside them what it says.
pub(super) fn show(stage: &mut Stage, step: &Step, read: &Pmi, letters: f64) -> Result<()> {
    // Where each product stands, as the file says it.
    let root = &step.model.products[step.model.roots[0]];
    let places_of = |product: usize| root.parts.iter().filter(move |part| part.product == product).map(|p| p.place);
    let place = |product: usize| places_of(product).next().unwrap_or(Matrix::IDENTITY);
    stage.step("Colour the faces", "Datums red, fits blue, positions yellow and the run-out face green.");
    let colours = [
        ("Datum faces A, B, C", Look::Red, read.datums.iter().flat_map(|d| &d.on).collect::<Vec<_>>()),
        ("Dowel holes and pins: a fit", Look::Blue, [1, 5].iter().flat_map(|&i| &read.dimensions[i].from).collect()),
        ("Holes with a position", Look::Yellow, read.tolerances[3].on.iter().collect()),
        ("Face with a run-out", Look::Green, read.tolerances[4].on.iter().collect()),
    ];
    for (name, look, spots) in colours {
        let mut skins = Vec::new();
        for spot in spots {
            let Thing::Face(body, _) = spot.thing else { return Err(Error::argument("not a face")) };
            let body = &step.model.products[spot.product].bodies[body];
            for place in places_of(spot.product) {
                skins.push(paint(&mut stage.shapes, body, spot, &place)?);
            }
        }
        stage.show(name, look, together(&skins)?)?;
    }

    stage.step("Draw what was read", "Each sign stands beside its face and says what the file says.");
    // A point of the highest rim of one of the faces, at this angle: of the face that lies farthest that way.
    let rim = |spots: &[Spot], angle: f64| {
        let way = Vec3::new(angle.to_radians().cos(), angle.to_radians().sin(), 0.0);
        let points = spots.iter().filter_map(|spot| {
            let Thing::Face(body, face) = spot.thing else { return None };
            let body = &step.model.products[spot.product].bodies[body];
            let round = circles(body, &body.faces[face as usize]);
            let high = round.iter().copied().reduce(|best, c| if c.0.z > best.0.z { c } else { best })?;
            Some(place(spot.product).point(high.0 + way * high.1))
        });
        points.fold(Vec3::ZERO - way * 1e3, |best, p| if p.dot(way) > best.dot(way) { p } else { best })
    };
    let style = notes::Style { height: letters, arrow: 4.0, ..Default::default() };
    let text = |i: usize| {
        let d = &read.dimensions[i];
        let value = notes::number(d.value.unwrap_or(0.0), 3, false);
        let times = if d.from.len() > 1 { format!("{}x ", d.from.len()) } else { String::new() };
        let limits = match &d.limits {
            Limits::Fit { letters, grade, .. } => format!(" {letters}{grade}"),
            Limits::Around { above, .. } => format!(" ±{}", notes::number(*above, 3, false)),
            _ => String::new(),
        };
        format!("{times}⌀{value}{limits}")
    };
    let frame = |i: usize| {
        let t = &read.tolerances[i];
        let control = match t.kind {
            ToleranceKind::Flatness => notes::Control::Flatness,
            ToleranceKind::Perpendicularity => notes::Control::Perpendicularity,
            ToleranceKind::TotalRunout => notes::Control::TotalRunout,
            _ => notes::Control::Position,
        };
        let mut feature = notes::Feature::new(control, t.value);
        feature.diameter = t.zone == Zone::Diameter;
        if t.modifiers.contains(&ToleranceModifier::MaximumMaterial) {
            feature.modifiers = "Ⓜ".into();
        }
        feature.datums = t.datums.iter().map(|r| read.datums[r.datums[0]].letter.clone()).collect();
        feature
    };
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let at = Vec2::new;
    let down = at(0.0, -2.5 * style.height);
    let size = |i: usize, angle: f64, elbow: Vec2| -> Result<(Ink, f64)> {
        let tip = rim(&read.dimensions[i].from, angle);
        let head = notes::Head::Filled;
        Ok((notes::leader(flat(tip), elbow, &[&text(i)], head, &style)?, tip.y))
    };
    let below = |ink: &mut Ink, i: usize, spot: Vec2| -> Result<()> {
        ink.add(notes::tolerance_frame(spot + down, &frame(i), &style)?);
        Ok(())
    };
    // The bore, with its squareness and the datum B that it is.
    let (mut bore_signs, y) = size(0, -45.0, at(62.0, 76.0))?;
    below(&mut bore_signs, 1, at(64.0, 76.0))?;
    let (b, reach) = (&read.datums[1].letter, 2.5 * style.height);
    bore_signs.add(notes::datum(at(68.0, 76.0) + down, at(0.0, -1.0), b, reach, &style)?);
    mark(stage, "Bore: size, squareness, datum B", &bore_signs, y)?;
    let (mut dowel_signs, y) = size(1, 180.0, at(-64.0, 66.0))?;
    below(&mut dowel_signs, 2, at(-121.0, 66.0))?;
    mark(stage, "Dowel holes: size and position", &dowel_signs, y)?;
    let (mut hole_signs, y) = size(2, 0.0, at(80.0, 34.0))?;
    below(&mut hole_signs, 3, at(82.0, 34.0))?;
    mark(stage, "Mounting holes: size and position", &hole_signs, y)?;

    let top = rim(&read.tolerances[0].on, 180.0);
    let mut flange = notes::tolerance_leader(flat(top) + at(10.0, 0.0), at(-116.0, 24.0), &frame(0), &style)?;
    flange.add(notes::datum(flat(top) + at(3.0, 0.0), at(0.0, 1.0), &read.datums[0].letter, 24.0, &style)?);
    let under = rim(&read.dimensions[3].from, 180.0);
    let Limits::Around { above, .. } = read.dimensions[3].limits else {
        return Err(Error::argument("the thickness came back without its limits"));
    };
    let label = notes::Label { tolerance: notes::Tolerance::Symmetric(above), ..Default::default() };
    let (across, through) = (notes::Direction::Vertical, flat(top) - at(14.0, 0.0));
    flange.add(notes::linear(flat(under), flat(top), across, through, &label, &style)?);
    mark(stage, "Flange: flatness, datum A, thickness", &flange, top.y)?;

    let (mut shaft, y) = size(4, 0.0, at(34.0, 84.0))?;
    let (journal, letter) = (rim(&read.datums[2].on, 180.0), &read.datums[2].letter);
    shaft.add(notes::datum(flat(journal) - at(0.0, 22.0), at(-1.0, 0.0), letter, 18.0, &style)?);
    let collar = rim(&read.tolerances[4].on, 0.0);
    shaft.add(notes::tolerance_leader(flat(collar) - at(5.0, 0.0), at(34.0, 124.0), &frame(4), &style)?);
    mark(stage, "Shaft: size, datum C, run-out", &shaft, y)?;
    let (pins, y) = size(5, 180.0, at(-56.0, 84.0))?;
    mark(stage, "Gauge pins: size", &pins, y)
}
