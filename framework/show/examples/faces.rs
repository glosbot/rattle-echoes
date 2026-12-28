// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Faces of a finished body that are pushed, moved, replaced or taken away: before and after, side by side.
//! `cargo run --release -p show --example faces FOLDER`

use body::{Body, Shapes, Topology, cut, join, topology};
use feature::{
    Axis, Bevel, BevelSize, End, Extrude, Radius, Rounding, Target, chamfer, cone, cuboid, delete_face, extrude,
    fillet, move_face, moved, offset_face, open_face, replace_face, round_face, turn,
};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Matrix, Result, Vec3};
use show::Show;
use std::sync::Arc;

fn block(shapes: &mut Shapes, from: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: from + size * 0.5, ..Frame::WORLD }, size)
}

fn pin(shapes: &mut Shapes, from: Vec3, radius: f64, height: f64) -> Result<Body> {
    let end = |z: f64| End { centre: from + Vec3::Z * z, radius };
    cone(shapes, end(0.0), end(height))
}

/// A plate with a boss, a pocket and a stepped hole.
fn part(shapes: &mut Shapes) -> Result<Body> {
    let plate = block(shapes, Vec3::ZERO, Vec3::new(60.0, 40.0, 12.0))?;
    let boss = block(shapes, Vec3::new(6.0, 20.0, 12.0), Vec3::new(14.0, 14.0, 8.0))?;
    let pocket = block(shapes, Vec3::new(26.0, 6.0, 5.0), Vec3::new(12.0, 18.0, 20.0))?;
    let hole = pin(shapes, Vec3::new(49.0, 13.0, -1.0), 5.0, 20.0)?;
    let body = join(shapes, &[&plate, &boss])?;
    cut(shapes, &body, &[&pocket, &hole])
}

/// Below a curve in the plane of x and z, 30 mm deep.
fn wave(shapes: &mut Shapes) -> Result<Body> {
    let points = [(0.0, 15.0), (20.0, 38.0), (38.0, 0.0), (60.0, 20.0)].map(|(x, z)| Vec3::new(x, z, 0.0)).to_vec();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let line = |i: u32, a: Vec3, b: Vec3| {
        let long = (b - a).length();
        (i, Segment { curve: Curve::Line { origin: a, direction: (b - a) / long }, start: 0.0, end: long })
    };
    let (a, b) = (points[0], points[3]);
    let top = Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }));
    let (c, d) = (Vec3::new(b.x, 0.0, 0.0), Vec3::ZERO);
    let border = vec![line(0, d, c), line(1, c, b), (2, Segment { curve: top, start: 1.0, end: 0.0 }), line(3, a, d)];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    extrude(shapes, &Extrude { place, borders: &[border], start: 0.0, end: -30.0, taper: [0.0; 2], solid: true })
}

/// The faces whose centre and surface fit a rule.
fn faces(shapes: &Shapes, parts: &Topology, fits: impl Fn(Vec3, &Surface) -> bool) -> Vec<u32> {
    let own = |face: &body::Face| fits(face.centre, &shapes.surfaces[face.surface as usize]);
    (0..).zip(&parts.faces).filter(|(_, face)| own(face)).map(|(i, _)| i).collect()
}

fn is_flat(surface: &Surface) -> bool {
    matches!(surface, Surface::Plane { .. })
}

fn beside(shapes: &mut Shapes, body: &Body, by: f64) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: Vec3::new(by, 0.0, 0.0), ..Matrix::IDENTITY })
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let mut shapes = Shapes::default();
    let shapes = &mut shapes;
    let body = part(shapes)?;
    let parts = topology(shapes, &body)?;
    let view = Vec3::new(-0.7, -1.2, 1.3);

    // The boss goes up, the floor of the pocket down and one side of the plate out
    let steps: Vec<(u32, f64)> = [((13.0, 27.0, 20.0), 10.0), ((32.0, 15.0, 5.0), -3.0), ((30.0, 0.0, 6.0), 8.0)]
        .iter()
        .map(|&((x, y, z), by)| {
            let near = |c: Vec3| (c - Vec3::new(x, y, z)).length();
            let order = |a: &usize, b: &usize| near(parts.faces[*a].centre).total_cmp(&near(parts.faces[*b].centre));
            ((0..parts.faces.len()).min_by(order).unwrap_or(0) as u32, by)
        })
        .collect();
    let after = offset_face(shapes, &body, &parts, &steps)?;
    let after = beside(shapes, &after, 75.0)?;
    show.from(view).add("offset_face", "flat faces, neighbours follow", shapes, &[&body, &after])?;

    // The hole becomes wider, and all roundings of a block larger
    let hole = faces(shapes, &parts, |_, surface| !is_flat(surface));
    let wide = round_face(shapes, &body, &parts, &hole, 9.0)?;
    let wide = beside(shapes, &wide, 75.0)?;
    let cube = block(shapes, Vec3::new(0.0, -50.0, 0.0), Vec3::new(60.0, 35.0, 20.0))?;
    let edges = topology(shapes, &cube)?;
    let all = Rounding { edges: (0..12).collect(), radius: Radius::Constant(2.0), smooth: false };
    let small = fillet(shapes, &cube, &edges, &[all], true)?;
    let own = topology(shapes, &small)?;
    let large = round_face(shapes, &small, &own, &faces(shapes, &own, |_, surface| !is_flat(surface)), 7.0)?;
    let large = beside(shapes, &large, 75.0)?;
    let variant = "round faces: a hole becomes wider, a rounding gets another radius";
    show.from(view).add("offset_face", variant, shapes, &[&body, &wide, &small, &large])?;

    let hill = wave(shapes)?;
    let own = topology(shapes, &hill)?;
    let free = faces(shapes, &own, |_, surface| matches!(surface, Surface::Spline(_)));
    let higher = offset_face(shapes, &hill, &own, &[(free[0], 6.0)])?;
    let higher = beside(shapes, &higher, 75.0)?;
    show.from(Vec3::new(-0.3, -1.4, 0.7)).add("offset_face", "free faces", shapes, &[&hill, &higher])?;

    // The boss turns, and the hole leans
    let on_boss = |c: Vec3| c.x < 21.0 && c.x > 5.0 && c.z > 12.5;
    let boss = faces(shapes, &parts, |c, _| on_boss(c));
    let around = turn(&Axis { origin: Vec3::new(13.0, 24.0, 0.0), direction: Vec3::Z }, 0.6)?;
    let after = move_face(shapes, &body, &parts, &boss, &around)?;
    let own = topology(shapes, &after)?;
    let lean = turn(&Axis { origin: Vec3::new(49.0, 13.0, 12.0), direction: Vec3::X }, -0.5)?;
    let hole = faces(shapes, &own, |_, surface| !is_flat(surface));
    let after = move_face(shapes, &after, &own, &hole, &lean)?;
    let after = beside(shapes, &after, 75.0)?;
    show.from(view).add("move_face", "faces shifted or turned, neighbours follow", shapes, &[&body, &after])?;

    // A block gets a slanted, a round and a folded top
    let low = block(shapes, Vec3::ZERO, Vec3::new(40.0, 40.0, 15.0))?;
    let own = topology(shapes, &low)?;
    let top = faces(shapes, &own, |c, _| c.z > 14.9);
    let frame = Frame::around(Vec3::new(20.0, 20.0, 18.0), Vec3::new(0.3, -0.3, 1.0));
    let slanted = Surface::Plane { frame: frame.ok_or("a direction")? };
    let frame = Frame::around(Vec3::new(20.0, 0.0, -2.0), Vec3::Y).ok_or("a direction")?;
    let round = Surface::Cylinder { frame, radius: 28.0 };
    let mut bodies = vec![low.clone()];
    for (i, target) in [slanted, round].iter().enumerate() {
        let after = replace_face(shapes, &low, &own, &top, Target::Surface(target))?;
        bodies.push(beside(shapes, &after, 52.0 * (i + 1) as f64)?);
    }
    let roof = [(-10.0, 5.0), (20.0, 30.0), (50.0, 5.0)].map(|(x, z)| Vec3::new(x, z, 0.0));
    let line = |a: Vec3, b: Vec3| {
        let long = (b - a).length();
        Segment { curve: Curve::Line { origin: a, direction: (b - a) / long }, start: 0.0, end: long }
    };
    let outline = vec![(0, line(roof[0], roof[1])), (1, line(roof[1], roof[2]))];
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let sheet = Extrude { place, borders: &[outline], start: 5.0, end: -45.0, taper: [0.0; 2], solid: false };
    let sheet = extrude(shapes, &sheet)?;
    let after = replace_face(shapes, &low, &own, &top, Target::Sheet(&sheet))?;
    bodies.push(beside(shapes, &after, 156.0)?);
    let variant = "by a plane, a face or a surface body, neighbours follow";
    show.from(view).add("replace_face", variant, shapes, &bodies.iter().collect::<Vec<_>>())?;

    let mut gone = faces(shapes, &parts, |c, surface| on_boss(c) || !is_flat(surface));
    gone.extend(faces(shapes, &parts, |c, _| {
        c.x > 25.0 && c.x < 39.0 && c.y > 5.0 && c.y < 25.0 && c.z > 4.0 && c.z < 11.0
    }));
    let after = delete_face(shapes, &body, &parts, &gone)?;
    let after = beside(shapes, &after, 75.0)?;
    show.from(view).add("delete_face", "holes, pockets, bosses", shapes, &[&body, &after])?;

    // Roundings around the top and bevels at the upright edges
    let own = topology(shapes, &cube)?;
    let upright = |e: &body::Edge| (e.curve.start_point().z - e.curve.end_point().z).abs() > 1.0;
    let edges = (0..).zip(&own.edges).filter(|(_, e)| upright(e)).map(|(i, _)| i).collect();
    let bevelled = chamfer(shapes, &cube, &own, &[Bevel { edges, size: BevelSize::Equal(6.0) }])?;
    let own = topology(shapes, &bevelled)?;
    let high = |e: &body::Edge| e.curve.start_point().z + e.curve.end_point().z > 39.9;
    let edges = (0..).zip(&own.edges).filter(|(_, e)| high(e)).map(|(i, _)| i).collect();
    let rounding = Rounding { edges, radius: Radius::Constant(3.0), smooth: false };
    let rounded = fillet(shapes, &bevelled, &own, &[rounding], true)?;
    let own = topology(shapes, &rounded)?;
    let bent = faces(shapes, &own, |_, surface| !is_flat(surface));
    let first = delete_face(shapes, &rounded, &own, &bent)?;
    let own = topology(shapes, &first)?;
    let slanted = |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.x.abs() > 0.1 && frame.z.y.abs() > 0.1);
    let second = delete_face(shapes, &first, &own, &faces(shapes, &own, |_, surface| slanted(surface)))?;
    let bodies = [rounded, beside(shapes, &first, 75.0)?, beside(shapes, &second, 150.0)?];
    show.from(view).add("delete_face", "roundings and bevels", shapes, &bodies.iter().collect::<Vec<_>>())?;

    // Without its top and one side the block is an open sheet; a hole without its wall leaves two openings
    let own = topology(shapes, &body)?;
    let gone = faces(shapes, &own, |c, surface| (c.z > 11.9 && c.z < 12.1) || (is_flat(surface) && c.y < 0.1));
    let open = open_face(&body, &own, &gone)?;
    let open = beside(shapes, &open, 75.0)?;
    let variant = "faces taken away without closing the gap, leaves a surface body";
    show.from(view).add("open_face", variant, shapes, &[&body, &open])?;
    Ok(())
}
