// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sheets that other work on the kernel could not make thick, each as small as it was found.

use body::faces::Piece;
use body::{Body, Shapes, topology};
use feature::surface::{Cutter, Keep, stitch_pieces, trim};
use feature::{Axis, Beyond, Extrude, Revolve, extend, extrude, offset, revolve};
use geom::patches::{Inside, Limits, Side, Smooth, filled};
use geom::{Curve, Ends, Frame, Segment, Spline, SplineSurface, Surface, Way};
use num::Vec3;
use std::f64::consts::{PI, TAU};

pub fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn line(a: Vec3, b: Vec3) -> Segment {
    let direction = (b - a).unit().expect("two points");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

/// A sheet with the table of its surfaces.
pub type Sheet = (Shapes, Body);

pub fn sewn(pieces: &[Piece]) -> Sheet {
    let mut shapes = Shapes::default();
    let mut made = stitch_pieces(&mut shapes, pieces, 1e-6, false).expect("a sheet").bodies;
    assert_eq!(made.len(), 1);
    (shapes, made.swap_remove(0))
}

/// All of a spline surface.
pub fn whole(net: &SplineSurface) -> Sheet {
    sewn(&[Piece::whole(net.clone()).expect("a piece")])
}

/// A flat face with straight borders. Its front is where the corners go around counter-clockwise.
pub fn flat(corners: &[Vec3]) -> Piece {
    let origin = corners[0];
    let x = corners[1] - origin;
    let normal = (0..corners.len())
        .fold(Vec3::ZERO, |sum, i| sum + (corners[i] - origin).cross(corners[(i + 1) % corners.len()] - origin));
    let frame = Frame::new(origin, normal, x).expect("a frame");
    let place = |p: Vec3| {
        let p = frame.local(p);
        at(p.x, p.y, 0.0)
    };
    let sides: Vec<Segment> =
        (0..corners.len()).map(|i| line(place(corners[i]), place(corners[(i + 1) % corners.len()]))).collect();
    Piece::outlined(Surface::Plane { frame }, &sides, &[]).expect("a flat face")
}

fn clamped(inner: &[f64]) -> Vec<f64> {
    [&[0.0; 4], inner, &[1.0; 4]].concat()
}

/// `size` half as wide as its square outline, `height` lower at the middles of its sides than in the middle.
pub fn bowl(size: f64, height: f64) -> SplineSurface {
    SplineSurface::near_function((-1.0, 1.0), (-1.0, 1.0), [1, 1], |u, v| {
        at(size * u, size * v, -height * (u * u + v * v))
    })
    .expect("a bowl")
}

pub fn saddle() -> SplineSurface {
    let points = [-130.0, 0.0, 130.0].into_iter().flat_map(|x| {
        let low = if x == 0.0 { 200.0 } else { 256.0 };
        [at(x, -100.0, low), at(x, 0.0, low + 64.0), at(x, 100.0, low)]
    });
    let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    SplineSurface {
        degree_u: 2,
        degree_v: 2,
        knots_u: knots.clone(),
        knots_v: knots,
        points: points.collect(),
        weights: Vec::new(),
    }
}

/// A narrow strip across a sail.
pub fn sail() -> SplineSurface {
    let height = [66.0, 150.0, 236.0, 318.0];
    let leech = [-116.0, -112.0, -74.0, 6.0];
    let (full, out) = ([0.0, 1.0, 0.8, 0.2], [0.0, 1.0, 0.75, 0.0]);
    let point = |i: usize, j: usize| at(26.2 + (leech[j] - 26.2) * i as f64 / 3.0, 24.0 * full[j] * out[i], height[j]);
    let points = (0..4).flat_map(|i| (0..4).map(move |j| point(i, j))).collect();
    let net = SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: clamped(&[]),
        knots_v: clamped(&[]),
        points,
        weights: Vec::new(),
    };
    net.piece((0.0, 1.0), (0.192, 0.208))
}

/// A bonnet with a dip between two ridges.
pub fn bonnet() -> SplineSurface {
    let shares = [-1.0, -0.62, 0.0, 0.62, 1.0];
    let rows = [
        (0.0, 46.0, 14.0, 10.0),
        (22.0, 58.0, 24.0, 12.0),
        (55.0, 64.0, 29.0, 14.0),
        (90.0, 68.0, 33.0, 17.0),
        (122.0, 72.0, 38.0, 20.0),
    ];
    let lift = [0.0, 3.0, -5.0, 3.0, 0.0];
    let point = |i: usize, j: usize| {
        let (y, half, middle, lower) = rows[j];
        let share = shares[i];
        at(share * half, y, middle - lower * share * share + lift[i])
    };
    SplineSurface {
        degree_u: 3,
        degree_v: 3,
        knots_u: clamped(&[0.5]),
        knots_v: clamped(&[0.5]),
        points: (0..5).flat_map(|i| (0..5).map(move |j| point(i, j))).collect(),
        weights: Vec::new(),
    }
}

/// The deck of a skateboard through 13 x 5 points.
pub fn deck() -> SplineSurface {
    let along = [-100.0, -93.0, -82.0, -68.0, -50.0, -26.0, 0.0, 26.0, 50.0, 68.0, 82.0, 93.0, 100.0];
    let across = [-1.0, -0.6, 0.0, 0.6, 1.0];
    let point = |x: f64, share: f64| {
        let end = ((x.abs() - 62.0) / 38.0).max(0.0);
        let narrow = (1.0 - 0.75 * end * end).sqrt();
        let rise = if x > 0.0 { 14.0 } else { 10.0 };
        at(x, share * 28.0 * narrow, rise * end * end + 3.5 * share * share)
    };
    let points: Vec<Vec3> = along.iter().flat_map(|&x| across.iter().map(move |&share| point(x, share))).collect();
    let way = |places: &[f64]| Way { places: places.to_vec(), ends: Ends::Open };
    SplineSurface::through_grid(&points, &way(&along), &way(&across)).expect("a deck")
}

/// A bottle with five ribs, closed around, from ten rings of twenty points.
pub fn bottle() -> SplineSurface {
    let rings = [
        (0.0, 27.0, 0.4),
        (10.0, 31.0, 0.9),
        (32.0, 30.0, 1.0),
        (56.0, 29.0, 1.0),
        (80.0, 30.0, 1.0),
        (100.0, 30.0, 0.8),
        (117.0, 24.0, 0.3),
        (131.0, 15.0, 0.0),
        (141.0, 11.5, 0.0),
        (152.0, 11.5, 0.0),
    ];
    let point = |(z, radius, share): (f64, f64, f64), i: usize| {
        let angle = TAU * i as f64 / 20.0;
        let r: f64 = radius * (1.0 + 0.06 * share * (5.0 * (angle - 0.5 * z / 120.0)).cos());
        at(r * angle.cos(), r * angle.sin(), z)
    };
    let points: Vec<Vec3> = rings.iter().flat_map(|&ring| (0..20).map(move |i| point(ring, i))).collect();
    let up = Way { places: rings.iter().map(|ring| ring.0).collect(), ends: Ends::Open };
    SplineSurface::through_grid(&points, &up, &Way::even(20, 0.0, 100.0, Ends::Ring)).expect("a bottle")
}

/// One wave of a corrugated roof. `simpler(0.05)` of the approximated curve comes to about this.
pub fn corrugated() -> SplineSurface {
    let points: Vec<Vec3> = (0..=24)
        .map(|i| {
            let s = f64::from(i) / 24.0;
            at(30.0 * s - 90.0, 0.0, 120.0 + 6.0 * (TAU * s).cos())
        })
        .collect();
    let curve = Spline::through(&points, Some(Vec3::X), Some(Vec3::X)).expect("a wave");
    SplineSurface::extruded(&curve, at(0.0, 70.0, 0.0))
}

/// Four walls leaning outwards around a floor.
pub fn tray() -> Sheet {
    let low = [at(0.0, -80.0, 150.0), at(260.0, -80.0, 150.0), at(260.0, 80.0, 150.0), at(0.0, 80.0, 150.0)];
    let high = [at(-36.0, -140.0, 270.0), at(338.0, -140.0, 270.0), at(338.0, 140.0, 270.0), at(-36.0, 140.0, 270.0)];
    let mut pieces = vec![flat(&low)];
    pieces.extend((0..4).map(|i| flat(&[low[(i + 1) % 4], low[i], high[i], high[(i + 1) % 4]])));
    sewn(&pieces)
}

/// The faces of a truncated icosahedron around the origin, its corners counter-clockwise as seen from outside.
pub fn football(side: f64) -> Vec<Vec<Vec3>> {
    let golden = (1.0 + 5f64.sqrt()) / 2.0;
    let mut corners: Vec<Vec3> = Vec::new();
    for (a, b, c) in [(0.0, 1.0, 3.0 * golden), (1.0, 2.0 + golden, 2.0 * golden), (golden, 2.0, 2.0 * golden + 1.0)] {
        for signs in 0..8 {
            let sign = |bit: i32| if signs >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let (a, b, c) = (a * sign(0), b * sign(1), c * sign(2));
            corners.extend([at(a, b, c), at(b, c, a), at(c, a, b)]);
        }
    }
    let mut own: Vec<Vec3> = Vec::new();
    for corner in corners {
        if own.iter().all(|other| (*other - corner).length() > 1e-6) {
            own.push(corner);
        }
    }
    assert_eq!(own.len(), 60);
    // The middles of the faces: 12 with five corners, 20 with six
    let mut ways = Vec::new();
    for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        ways.extend([at(0.0, a, b * golden), at(a, b * golden, 0.0), at(b * golden, 0.0, a)]);
        ways.extend([
            at(0.0, a * golden, b / golden),
            at(a * golden, b / golden, 0.0),
            at(b / golden, 0.0, a * golden),
        ]);
    }
    ways.extend((0..8).map(|signs| {
        let sign = |bit: i32| if signs >> bit & 1 == 0 { 1.0 } else { -1.0 };
        at(sign(0), sign(1), sign(2))
    }));
    let mut faces = Vec::new();
    for way in ways {
        let way = way.unit().expect("a direction");
        let top = own.iter().map(|p| p.dot(way)).fold(0.0, f64::max);
        let mut face: Vec<Vec3> = own.iter().copied().filter(|p| p.dot(way) > top - 1e-6).collect();
        let frame = Frame::around(Vec3::ZERO, way).expect("a frame");
        let angle = |p: &Vec3| p.dot(frame.y).atan2(p.dot(frame.x));
        face.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        if face.len() >= 5 {
            faces.push(face.into_iter().map(|p| p * (side / 2.0)).collect());
        }
    }
    assert_eq!(faces.len(), 32);
    faces
}

/// The football without some of its faces.
pub fn open_football(without: &[usize]) -> Sheet {
    let faces = football(40.0);
    let rest = faces.iter().enumerate().filter(|(i, _)| !without.contains(i));
    sewn(&rest.map(|(_, corners)| flat(corners)).collect::<Vec<_>>())
}

/// Six by three parallelograms of a Miura fold, one end cut at a slant to the creases.
pub fn miura(slant: f64) -> Sheet {
    let (a, b, angle, fold) = (26.0, 44.0, 76f64.to_radians(), 40f64.to_radians());
    // The cell of a Miura fold: height, half width, length and shift of the zigzag
    let h = a * fold.sin() * angle.sin();
    let root = (1.0 + fold.cos().powi(2) * angle.tan().powi(2)).sqrt();
    let s = b * fold.cos() * angle.tan() / root;
    let l = a * (1.0 - (fold.sin() * angle.sin()).powi(2)).sqrt();
    let shift = b / root;
    let (l, s, a_along) = (l, s, shift);
    let corner = |i: usize, j: usize| {
        at(l * i as f64, s * j as f64 + 0.0, if i % 2 == 0 { 0.0 } else { h })
            + at(if j % 2 == 0 { 0.0 } else { a_along }, 0.0, 0.0)
    };
    let mut pieces = Vec::new();
    for i in 0..6 {
        for j in 0..3 {
            pieces.push(flat(&[corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)]));
        }
    }
    let (mut shapes, sheet) = sewn(&pieces);
    // Upright, through a place in the last row of cells
    let normal = at(slant.sin(), slant.cos(), 0.0);
    let place = Frame::around(at(3.0 * l, 2.5 * s, 0.0), normal).expect("a plane");
    let kept = trim(&mut shapes, &sheet, &[Cutter::Plane(&place)], &Keep::Back).expect("a cut sheet");
    (shapes, kept)
}

/// Two walls like a roof, whose ends are cut at a slant: the smallest sheet with a sharp edge and a slanted border.
pub fn roof(slant: f64) -> Sheet {
    let ridge = [at(slant, 0.0, 10.0), at(40.0, 0.0, 10.0)];
    let (left, right) = ([at(0.0, 15.0, 0.0), at(40.0, 15.0, 0.0)], [at(0.0, -15.0, 0.0), at(40.0, -15.0, 0.0)]);
    sewn(&[flat(&[ridge[0], ridge[1], left[1], left[0]]), flat(&[ridge[1], ridge[0], right[0], right[1]])])
}

/// The quarter of a cone with its tip that `ruled` leaves at a corner of a strip leaning by 60 degrees.
pub fn sector() -> Sheet {
    let lean = PI / 3.0;
    let (r, h) = (36.0 * lean.cos(), 36.0 * lean.sin());
    let half_angle = r.atan2(h);
    let frame = Frame { origin: at(0.0, 0.0, h), ..Frame::WORLD };
    let rim = Segment { curve: Curve::Circle { frame, radius: r }, start: 0.0, end: PI / 2.0 };
    // Seen from outside the face lies on the left of its border
    let sides = vec![line(Vec3::ZERO, at(0.0, r, h)), rim.reversed(), line(at(r, 0.0, h), Vec3::ZERO)];
    sewn(&[Piece { surface: Surface::Cone { frame, radius: r, half_angle }, borders: vec![sides] }])
}

/// A lamp shade: a zone of a ball, a part of which goes on downwards.
pub fn shade() -> Sheet {
    let mut shapes = Shapes::default();
    let arc = Curve::Circle { frame: Frame::WORLD, radius: 100.0 };
    let (from, to) = (PI / 2.0 - 48f64.to_radians(), PI / 2.0 - 10f64.to_radians());
    let border = vec![(0, Segment { curve: arc, start: from, end: to })];
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Y };
    let step = Revolve { place: Frame::WORLD, borders: &[border], axis, start: 0.0, end: TAU, solid: false };
    let zone = revolve(&mut shapes, &step).expect("a zone");
    let parts = topology(&shapes, &zone).expect("faces");
    let low = |edge: &body::Edge| edge.curve.start_point().y;
    let lowest = (0..parts.edges.len()).min_by(|a, b| low(&parts.edges[*a]).total_cmp(&low(&parts.edges[*b])));
    let lowest = lowest.expect("an edge") as u32;
    let longer = extend(&mut shapes, &zone, &parts, &[lowest], 55.0, Beyond::Surface).expect("a longer shade");
    (shapes, longer)
}

/// A bent panel with an oval hole, and the smooth patch that closes the hole.
pub fn mirror(length: f64) -> Sheet {
    let bulge = |x: f64, z: f64| {
        let (across, up) = ((x - 110.0) / 160.0, (z - 88.0) / 115.0);
        34.0 * (up * up).min(4.0) * 0.9 + 14.0 * across * across - 40.0
    };
    let skin = SplineSurface::near_function((-15.0, 235.0), (-10.0, 220.0), [12, 12], |x, z| at(x, bulge(x, z), z));
    let (mut shapes, panel) = whole(&skin.expect("a panel"));
    let front = Frame::new(Vec3::Y * -80.0, -Vec3::Y, Vec3::X).expect("a frame");
    let oval = Curve::Ellipse {
        frame: Frame { origin: at(52.0, 96.0, 0.0), ..Frame::WORLD },
        major: length / 2.0,
        minor: 16.0,
    };
    let chains = [vec![(0, Segment { curve: oval, start: 0.0, end: TAU })]];
    let cutter = Cutter::Sketch { place: &front, chains: &chains };
    let piece = trim(&mut shapes, &panel, &[cutter], &Keep::Back).expect("a panel with a hole");
    let rim = topology(&shapes, &piece).expect("a rim").edges.swap_remove(0).curve;
    let skin = shapes.surfaces[panel.mesh.surfaces[0] as usize].clone();
    let side = Side::beside(rim.clone(), skin, Smooth::Curved);
    let patch = filled(&[side], &Inside::default(), None, &Limits { gap: 5e-4, ..Limits::USUAL }).expect("a patch");
    println!("  the patch has {} x {} points", patch.surface.count_u(), patch.surface.count_v());
    let patch = std::sync::Arc::new(patch.surface);
    let piece = Piece { surface: Surface::Spline(patch), borders: vec![vec![rim]] };
    let mut shapes = Shapes::default();
    let made = stitch_pieces(&mut shapes, &[piece], 1e-3, false).expect("a trimmed patch").bodies.swap_remove(0);
    (shapes, made)
}

/// A full round pipe with a quarter bend, moved outwards by 22 mm.
pub fn bend() -> Sheet {
    let mut shapes = Shapes::default();
    let step = Revolve {
        place: Frame::WORLD,
        borders: &[vec![(
            0,
            Segment {
                curve: Curve::Circle { frame: Frame { origin: at(100.0, 0.0, 0.0), ..Frame::WORLD }, radius: 24.0 },
                start: 0.0,
                end: TAU,
            },
        )]],
        axis: Axis { origin: Vec3::ZERO, direction: Vec3::Y },
        start: 0.0,
        end: PI / 2.0,
        solid: false,
    };
    let bend = revolve(&mut shapes, &step).expect("a bend");
    let parts = topology(&shapes, &bend).expect("faces");
    let edges: Vec<u32> = (0..parts.edges.len() as u32).collect();
    let long = extend(&mut shapes, &bend, &parts, &edges, 130.0, Beyond::Straight).expect("a pipe");
    (shapes, long)
}

/// An arch pushed along and lofted, 100 mm wide.
pub fn arches() -> SplineSurface {
    let curves: Vec<Spline> = (0..4u32)
        .map(|k| {
            let (y, high) = (140.0 * f64::from(k) / 3.0, [14.0, 20.0, 24.0, 17.0][k as usize]);
            let points: Vec<Vec3> = (0..=6)
                .map(|i| {
                    let share = f64::from(i) / 3.0 - 1.0;
                    at((50.0 - f64::from(k)) * share, y, high * (1.0 - share * share))
                })
                .collect();
            Spline::through(&points, None, None).expect("an arch")
        })
        .collect();
    SplineSurface::through(&curves, false, None, None).expect("a loft")
}

/// The flat underside of a lip with round corners: one flat face of a solid.
pub fn lip() -> Sheet {
    let mut shapes = Shapes::default();
    let rounded = |x: f64, y: f64, r: f64| {
        let mut border = Vec::new();
        let (a, b) = (x - r, y - r);
        for (i, (cx, cy)) in [(a, b), (-a, b), (-a, -b), (a, -b)].into_iter().enumerate() {
            let start = PI / 2.0 * i as f64;
            let frame = Frame { origin: at(cx, cy, 0.0), ..Frame::WORLD };
            border.push((
                2 * i as u32,
                Segment { curve: Curve::Circle { frame, radius: r }, start, end: start + PI / 2.0 },
            ));
            let (from, to) = match i {
                0 => (at(a, y, 0.0), at(-a, y, 0.0)),
                1 => (at(-x, b, 0.0), at(-x, -b, 0.0)),
                2 => (at(-a, -y, 0.0), at(a, -y, 0.0)),
                _ => (at(x, -b, 0.0), at(x, b, 0.0)),
            };
            border.push((2 * i as u32 + 1, line(from, to)));
        }
        border
    };
    let mut raise = |border, low: f64, high: f64| {
        let place = Frame { origin: at(0.0, 0.0, low), ..Frame::WORLD };
        let step = Extrude { place, borders: &[border], start: 0.0, end: high - low, taper: [0.0; 2], solid: true };
        extrude(&mut shapes, &step).expect("a tray")
    };
    let outer = raise(rounded(78.0, 40.0, 13.0), 0.0, 19.0);
    let room = raise(rounded(75.0, 37.0, 10.0), 3.0, 17.0);
    let above = raise(rounded(72.5, 34.5, 7.5), 16.0, 20.0);
    let cover = body::cut(&shapes, &outer, &[&room, &above]).expect("a cover");
    let parts = topology(&shapes, &cover).expect("faces");
    let is_lip = |face: &body::Face| {
        matches!(shapes.surfaces[face.surface as usize], Surface::Plane { .. })
            && face
                .triangles
                .iter()
                .flat_map(|t| cover.mesh.triangles[*t as usize])
                .all(|p| (cover.mesh.points[p as usize].z - 17.0).abs() < 1e-9)
    };
    let lip = parts.faces.iter().position(is_lip).expect("a lip") as u32;
    let sheet = offset(&mut shapes, &cover, &parts, &[lip], 0.0).expect("a copy");
    (shapes, sheet)
}

/// A corrugated sheet whose section has as few points as lie within 0.05 mm of the wave.
pub fn wave() -> Sheet {
    let places: Vec<Vec3> =
        (0..25).map(|i| f64::from(i) / 24.0).map(|s| at(30.0 * s - 90.0, 0.0, 120.0 + 6.0 * (TAU * s).cos())).collect();
    let curve = Spline::through(&places, Some(Vec3::X), Some(Vec3::X)).expect("a wave");
    let curve = curve.simpler(0.05).expect("a simpler wave");
    whole(&SplineSurface::extruded(&curve, at(0.0, 70.0, 0.0)))
}

/// The narrow outline of a boat through four sections.
pub fn hull() -> Sheet {
    let sections: Vec<Spline> = [0.76, 1.0, 0.9, 0.6]
        .iter()
        .enumerate()
        .map(|(i, wide)| {
            let (x, half) = (170.0 * i as f64 / 3.0, 38.0 * wide);
            let places = [(half, 30.0), (0.78 * half, 9.6), (0.0, 0.0), (-0.78 * half, 9.6), (-half, 30.0)];
            Spline::through(&places.map(|(y, z)| at(x, y, z)), None, None).expect("a section")
        })
        .collect();
    whole(&SplineSurface::through(&sections, false, None, None).expect("a hull"))
}

/// The whole front of a solid under a curve of four pieces, 270 mm long and 144 mm wide, with the area under the curve
/// `by` above it along its normals between both ends.
pub fn saddle_block() -> (Shapes, Body, Spline) {
    let x = [-30.0, 20.0, 80.0, 135.0, 195.0, 245.0, 305.0];
    let z = [58.0, 58.0, 46.0, 30.0, 55.0, 66.0, 66.0];
    let points = x.iter().zip(z).map(|(x, z)| at(*x, z, 0.0)).collect();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0, 4.0];
    let curve = Spline { degree: 3, knots, points, weights: Vec::new() };
    let top = Segment { curve: Curve::Spline(curve.clone().into()), start: 0.0, end: 4.0 };
    let (a, b) = (at(-30.0, 0.0, 0.0), at(305.0, 0.0, 0.0));
    let border = vec![line(a, b), line(b, top.end_point()), top.reversed(), line(top.start_point(), a)];
    let border: Vec<(u32, Segment)> = (0..).zip(border).collect();
    let mut shapes = Shapes::default();
    // x along the outline, its y upwards: the outline is pushed along -y of the world
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let step = Extrude { place, borders: &[border], start: -90.0, end: 90.0, taper: [0.0; 2], solid: true };
    let long = extrude(&mut shapes, &step).expect("a long block");
    let middle = Frame { origin: at(137.5, 0.0, 80.0), ..Frame::WORLD };
    let cutter = feature::cuboid(&mut shapes, &middle, at(270.0, 144.0, 100.0)).expect("a cutter");
    let body = body::common(&shapes, &[&long, &cutter]).expect("a block");
    (shapes, body, curve)
}
