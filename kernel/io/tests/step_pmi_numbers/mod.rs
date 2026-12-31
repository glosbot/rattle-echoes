// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Our dimensions, tolerances and datums as the numbers that `cases/judges/ops/step_pmi.py` makes of OpenCascade's.

use body::exact::{Body, Loop};
use geom::{Curve, Surface};
use io::step::pmi::{AngleSide, Limits, SizeModifier, TargetShape, ToleranceKind, ToleranceModifier};
use io::step::pmi::{DatumModifier, DimensionKind, Zone};
use io::step::{Spot, Step, Thing};
use num::Vec3;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

type Found = BTreeMap<String, f64>;

/// Area of a flat face with straight sides, or of a disc, or length of an edge, and its centre.
fn size_of(body: &Body, thing: Thing) -> (f64, Vec3) {
    let ends = |edge: u32| {
        let edge = &body.edges[edge as usize];
        (edge.curve.start_point(), edge.curve.end_point())
    };
    match thing {
        Thing::Edge(_, edge) => {
            let (from, to) = ends(edge);
            ((to - from).length(), (from + to) * 0.5)
        }
        Thing::Face(_, face) => {
            let face = &body.faces[face as usize];
            let Loop::Edges(sides) = &face.loops[0] else { panic!("a face with a border of one point") };
            if let (Surface::Plane { .. }, [one]) = (&face.surface, &sides[..])
                && let Curve::Circle { frame, radius } = &body.edges[one.edge as usize].curve.curve
            {
                return (PI * radius * radius, frame.origin);
            }
            if let Surface::Cylinder { radius, .. } = face.surface {
                let centres: Vec<Vec3> = face
                    .loops
                    .iter()
                    .flat_map(|border| if let Loop::Edges(sides) = border { &sides[..] } else { &[] })
                    .filter_map(|side| match &body.edges[side.edge as usize].curve.curve {
                        Curve::Circle { frame, .. } => Some(frame.origin),
                        _ => None,
                    })
                    .collect();
                let (a, b) = (centres[0], centres[centres.len() - 1]);
                return (TAU * radius * (b - a).length(), (a + b) * 0.5);
            }
            let points: Vec<Vec3> = sides
                .iter()
                .map(|side| {
                    let (from, to) = ends(side.edge);
                    if side.forward { from } else { to }
                })
                .collect();
            let (mut area, mut centre) = (0.0, Vec3::ZERO);
            for pair in points[1..].windows(2) {
                let part = (pair[0] - points[0]).cross(pair[1] - points[0]).length() / 2.0;
                area += part;
                centre = centre + (points[0] + pair[0] + pair[1]) * (part / 3.0);
            }
            (area, centre / area)
        }
        _ => (0.0, Vec3::ZERO),
    }
}

/// The size and centre of what some spots name together.
fn place(step: &Step, spots: &[Spot], offset: Vec3, name: &str, into: &mut Found) {
    let (mut area, mut centre) = (0.0, Vec3::ZERO);
    for spot in spots {
        let body = match spot.thing {
            Thing::Face(body, _) | Thing::Edge(body, _) => body,
            _ => continue,
        };
        let (size, c) = size_of(&step.model.products[spot.product].bodies[body], spot.thing);
        area += size;
        centre = centre + (c - offset) * size;
    }
    if area > 0.0 {
        let centre = centre / area;
        into.insert(format!("{name}_size"), area);
        for (axis, x) in [("x", centre.x), ("y", centre.y), ("z", centre.z)] {
            into.insert(format!("{name}_{axis}"), x);
        }
    }
}

/// The length of the lines of the notes that belong to these spots, when there are any.
fn drawn(step: &Step, spots: &[Spot], into: &mut Found) {
    let notes = step.extra.pmi.notes.iter().filter(|note| note.on == spots);
    let lengths = notes.flat_map(|note| &note.lines).map(|line| (line.end_point() - line.start_point()).length());
    let length: f64 = lengths.sum();
    if length > 0.0 {
        into.insert("drawn".into(), length);
    }
}

/// Letters as one number.
fn code(letters: &str) -> f64 {
    letters.bytes().fold(0.0, |code, letter| code * 27.0 + f64::from(letter.to_ascii_uppercase() - b'A' + 1))
}

fn position<T: PartialEq>(all: &[T], one: &T) -> f64 {
    all.iter().position(|x| x == one).expect("it is in the list") as f64
}

fn dimensions(step: &Step, offset: Vec3) -> Vec<Found> {
    let mut all = Vec::new();
    for dimension in &step.extra.pmi.dimensions {
        let mut found = Found::new();
        let mut put = |name: &str, x: f64| _ = found.insert(name.to_string(), x);
        put("kind", position(DimensionKind::ALL, &dimension.kind));
        if let Some(value) = dimension.value {
            put("value", value);
        }
        match &dimension.limits {
            Limits::Around { below, above } => {
                put("below", *below);
                put("above", *above);
            }
            Limits::Between { low, high } => {
                put("low", *low);
                put("high", *high);
            }
            Limits::Fit { letters, grade, .. } => {
                put("letters", code(letters));
                put("grade", grade.parse().expect("a grade is a number"));
            }
            Limits::Least => put("meant", 1.0),
            Limits::Most => put("meant", 2.0),
            _ => {}
        }
        for modifier in &dimension.modifiers {
            put(&format!("modifier{}", position(SizeModifier::ALL, modifier)), 1.0);
        }
        if dimension.kind.is_angle() {
            put("side", position(&[AngleSide::Equal, AngleSide::Small, AngleSide::Large], &dimension.angle));
        }
        if let Some((before, behind)) = dimension.digits {
            put("digits", f64::from(before) * 100.0 + f64::from(behind));
        }
        place(step, &dimension.from, offset, "from", &mut found);
        place(step, &dimension.to, offset, "to", &mut found);
        drawn(step, &dimension.from, &mut found);
        all.push(found);
    }
    all
}

fn tolerances(step: &Step, offset: Vec3) -> Vec<Found> {
    let pmi = &step.extra.pmi;
    let mut all = Vec::new();
    for tolerance in &pmi.tolerances {
        let mut found = Found::new();
        let mut put = |name: String, x: f64| _ = found.insert(name, x);
        put("kind".into(), position(ToleranceKind::ALL, &tolerance.kind));
        put("value".into(), tolerance.value);
        put("zone".into(), position(&[Zone::Width, Zone::Diameter, Zone::Sphere], &tolerance.zone));
        for modifier in &tolerance.modifiers {
            put(format!("modifier{}", position(ToleranceModifier::ALL, modifier)), 1.0);
        }
        if let Some(most) = tolerance.most {
            put("most".into(), most);
        }
        put("datums".into(), tolerance.datums.len() as f64);
        for (place, reference) in tolerance.datums.iter().enumerate() {
            let mut letters: Vec<&str> = reference.datums.iter().map(|&i| pmi.datums[i].letter.as_str()).collect();
            letters.sort_unstable();
            put(format!("datum{place}"), code(&letters.concat()));
            for modifier in &reference.modifiers {
                put(format!("datum{place}_modifier{}", position(DatumModifier::ALL, modifier)), 1.0);
            }
        }
        place(step, &tolerance.on, offset, "on", &mut found);
        drawn(step, &tolerance.on, &mut found);
        all.push(found);
    }
    all
}

/// The datums by their letters, and the targets of all of them.
fn datums(step: &Step, offset: Vec3) -> (Vec<Found>, Vec<Found>) {
    let (mut datums, mut targets) = (Vec::new(), Vec::new());
    for datum in &step.extra.pmi.datums {
        let mut found = Found::new();
        found.insert("letter".into(), code(&datum.letter));
        place(step, &datum.on, offset, "on", &mut found);
        // A datum that has targets alone has no faces
        if datum.targets.is_empty() || !datum.on.is_empty() {
            datums.push(found);
        } else {
            datums.push(Found::from([("letter".into(), code(&datum.letter))]));
        }
        for target in &datum.targets {
            let mut found = Found::new();
            let mut put = |name: &str, x: f64| _ = found.insert(name.to_string(), x);
            put("letter", code(&datum.letter));
            let (shape, length, width) = match target.shape {
                TargetShape::Point => (0.0, None, None),
                TargetShape::Line(x) => (1.0, Some(x), None),
                TargetShape::Rectangle(x, y) => (2.0, Some(x), Some(y)),
                TargetShape::Circle(x) => (3.0, Some(x), None),
                TargetShape::Area => (4.0, None, None),
            };
            put("shape", shape);
            put("number", f64::from(target.number));
            if let Some(length) = length {
                put("length", length);
            }
            if let Some(width) = width {
                put("width", width);
            }
            if target.shape != TargetShape::Area {
                let (at, along) = (target.frame.origin - offset, target.frame.x);
                for (name, x) in [("x", at.x), ("y", at.y), ("z", at.z)] {
                    put(name, x);
                }
                for (name, x) in [("along_x", along.x), ("along_y", along.y), ("along_z", along.z)] {
                    put(name, x);
                }
            }
            targets.push(found);
        }
    }
    (datums, targets)
}

/// The same order on both sides, whatever the order in the file.
fn order(found: &Found) -> [f64; 14] {
    let names = [
        "letter",
        "number",
        "kind",
        "value",
        "from_x",
        "from_y",
        "from_z",
        "from_size",
        "on_x",
        "on_y",
        "on_z",
        "to_x",
        "to_y",
        "to_z",
    ];
    names.map(|name| (found.get(name).copied().unwrap_or(0.0) * 1e6).round())
}

/// All numbers of a file, under the names that the cases use.
pub fn numbers(step: &Step, offset: [f64; 3]) -> Vec<(String, f64)> {
    let offset = Vec3::new(offset[0], offset[1], offset[2]);
    let (datums, targets) = datums(step, offset);
    let (dimensions, tolerances) = (dimensions(step, offset), tolerances(step, offset));
    let counts = [("dimensions", &dimensions), ("tolerances", &tolerances), ("datums", &datums), ("targets", &targets)];
    let mut result: Vec<(String, f64)> =
        counts.iter().map(|(name, all)| (name.to_string(), all.len() as f64)).collect();
    for (prefix, mut all) in [("d", dimensions), ("t", tolerances), ("a", datums), ("g", targets)] {
        all.sort_by(|a, b| order(a).partial_cmp(&order(b)).expect("numbers"));
        for (i, found) in all.into_iter().enumerate() {
            result.extend(found.into_iter().map(|(name, x)| (format!("{prefix}{i}_{name}"), x)));
        }
    }
    result
}
