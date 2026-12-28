// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Grooves with round ends that share their ends, as one cut: a drawing, its areas, a prism on each of them, the sum of
//! the prisms, and a block without it. Centre lines that end on each other by numbers with six digits miss each other by
//! some 0.000001 mm, so the round end of one groove goes that deep through the side of another one.

use body::{Body, Shapes};
use geom::Frame;
use num::Vec3;
use sketch::{Curve, CurveKind, Drawing};

const RADIUS: f64 = 0.2;
const DEPTH: f64 = 0.4;

/// The centre lines of the grooves.
fn centres() -> Vec<[Vec3; 2]> {
    let v = |x, y| Vec3::new(x, y, 0.0);
    let lines = [
        [v(0.0, 0.0), v(10.0, 0.0)],
        // From the first one, a little beside its centre line.
        [v(4.0, -1.5e-6), v(6.0, 7.0)],
        [v(7.0, 1.5e-6), v(3.0, -6.0)],
        // On from its end, almost straight on.
        [v(10.0, 0.0), v(17.0, -0.068)],
        [v(10.0, 0.0), v(13.0, 5.0)],
        [v(6.0, 7.0), v(13.0, 5.0)],
    ];
    // Not along the axes.
    let (sin, cos) = f64::sin_cos(0.53);
    lines.map(|line| line.map(|p| v(p.x * cos - p.y * sin, p.x * sin + p.y * cos))).to_vec()
}

fn drawing(centres: &[[Vec3; 2]]) -> Drawing {
    let mut drawing = Drawing::default();
    for &[a, b] in centres {
        let way = (b - a).unit().unwrap();
        let side = Vec3::new(-way.y, way.x, 0.0) * RADIUS;
        let [right_a, right_b, left_b, left_a] = [a - side, b - side, b + side, a + side].map(|p| drawing.point(p));
        let ends = [a, b].map(|p| drawing.point(p));
        let kinds = [
            CurveKind::Line { start: right_a, end: right_b },
            CurveKind::Arc { centre: ends[1], start: right_b, end: left_b },
            CurveKind::Line { start: left_b, end: left_a },
            CurveKind::Arc { centre: ends[0], start: left_a, end: right_a },
        ];
        drawing.curves.extend(kinds.map(|kind| Curve { kind, construction: false, reference: false }));
    }
    drawing
}

/// How far a point is from the nearest centre line.
fn away(p: Vec3, centres: &[[Vec3; 2]]) -> f64 {
    let away = |&[a, b]: &[Vec3; 2]| {
        let t = (p - a).dot(b - a) / (b - a).dot(b - a);
        (p - a - (b - a) * t.clamp(0.0, 1.0)).length()
    };
    centres.iter().map(away).fold(f64::INFINITY, f64::min)
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    assert_eq!(body.mesh.check(), Ok(()));
    body::topology(shapes, body).unwrap();
    body::measure(shapes, body).unwrap().volume
}

/// A prism on each area of the grooves, and its size in cubic millimetres.
fn prisms(shapes: &mut Shapes) -> Vec<(Body, f64)> {
    let centres = centres();
    let areas = sketch::areas(&drawing(&centres)).unwrap();
    // The other areas are the fields between the grooves.
    let areas = areas.into_iter().filter(|area| away(area.centre, &centres) < RADIUS);
    let mut prism = |area: sketch::Area| {
        let (place, borders) = (Frame::WORLD, &area.borders[..]);
        let step = feature::Extrude { place, borders, start: 0.0, end: -DEPTH, taper: [0.0; 2], solid: true };
        (feature::extrude(shapes, &step).unwrap(), area.size * DEPTH)
    };
    areas.map(&mut prism).collect()
}

/// Each prism has the size that its area has, and so have any two of them together, whichever comes first. Two walls that
/// cross in a strip of 0.0000015 mm once gave triangles as long as a groove with the surface of the round end. And one
/// order of a pair left a wall of 4 mm bent by 0.0000019 mm, to a point of an edge that the two have in common.
#[test]
fn any_two_prisms_join() {
    let mut shapes = Shapes::default();
    let prisms = prisms(&mut shapes);
    assert_eq!(prisms.len(), 15);
    // No corner has to move here. One at the end of a long wall that moves by 0.000001 mm, the tolerance of a join, changes
    // the size by 5e-7: by a third of the wall, which has some 1.6 square millimetres.
    let limit = 1e-7;
    for (i, (one, size)) in prisms.iter().enumerate() {
        assert!((volume(&shapes, one) - size).abs() < limit);
        for (k, (other, more)) in prisms.iter().enumerate().skip(i + 1) {
            for pair in [[one, other], [other, one]] {
                let sum = body::join(&shapes, &pair).unwrap();
                let off = volume(&shapes, &sum) - size - more;
                assert!(off.abs() < limit, "{i} and {k}: {off:e}");
            }
        }
    }
}

/// All prisms, joined one after the other and cut out of a block.
#[test]
fn grooves_in_a_block() {
    let mut shapes = Shapes::default();
    let mut prisms = prisms(&mut shapes).into_iter();
    // A join may move a corner by 0.000001 mm, and with it the walls beside it, which have some 40 square millimetres.
    let limit = 1e-5;
    let (mut tool, mut size) = prisms.next().unwrap();
    for (prism, more) in prisms {
        tool = body::join(&shapes, &[&tool, &prism]).unwrap();
        size += more;
        assert!((volume(&shapes, &tool) - size).abs() < limit);
    }
    let middle = Frame { origin: Vec3::new(4.0, 5.0, -1.0), ..Frame::WORLD };
    let block = feature::cuboid(&mut shapes, &middle, Vec3::new(40.0, 40.0, 2.0)).unwrap();
    let cut = body::cut(&shapes, &block, &[&tool]).unwrap();
    assert!((volume(&shapes, &cut) - (3200.0 - size)).abs() < limit);
}
