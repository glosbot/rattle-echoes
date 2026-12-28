// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Slanted walls and moulds: `cargo run --release -p show --example draft FOLDER`.

use body::{Body, Mesh, Shapes, Topology, cut, join, topology};
use feature::{
    Around, Axis, Draft, End, Radius, Rounding, Slant, allow_shrinkage, cone, cuboid, draft, fillet, moved, parting,
    slopes, sphere, split_mould, split_silhouette, torus, undercuts,
};
use geom::{Frame, Surface};
use num::{Matrix, Result, Vec3};
use show::Show;

/// A block with its smallest corner at `at`.
fn block(shapes: &mut Shapes, size: Vec3, at: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
}

fn post(shapes: &mut Shapes, at: Vec3, along: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: at, radius }, End { centre: at + along, radius })
}

fn beside(shapes: &mut Shapes, body: &Body, x: f64) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: Vec3::new(x, 0.0, 0.0), ..Matrix::IDENTITY })
}

/// The faces whose middle fulfils a condition.
fn faces(topology: &Topology, which: impl Fn(Vec3) -> bool) -> Vec<u32> {
    (0..topology.faces.len()).filter(|i| which(topology.faces[*i].centre)).map(|i| i as u32).collect()
}

/// A block with rounded edges: the upright ones, or those around the top.
fn rounded(shapes: &mut Shapes, size: Vec3, radius: f64, upright: bool) -> Result<Body> {
    let plain = block(shapes, size, Vec3::ZERO)?;
    let topology = topology(shapes, &plain)?;
    let middle = |edge: usize| {
        let curve = &topology.edges[edge].curve;
        curve.curve.point((curve.start + curve.end) / 2.0).z
    };
    let height = if upright { size.z / 2.0 } else { size.z };
    let chosen = (0..topology.edges.len()).filter(|i| (middle(*i) - height).abs() < 1e-6);
    let edges = chosen.map(|i| i as u32).collect();
    fillet(shapes, &plain, &topology, &[Rounding { edges, radius: Radius::Constant(radius), smooth: false }], false)
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let view = Vec3::new(-0.7, -1.6, 0.7);
    let floor = Frame::WORLD;

    let mut shapes = Shapes::default();
    let plain = block(&mut shapes, Vec3::new(40.0, 30.0, 25.0), Vec3::ZERO)?;
    let pocket = block(&mut shapes, Vec3::new(20.0, 40.0, 15.0), Vec3::new(10.0, -5.0, 10.0))?;
    let before = cut(&shapes, &plain, &[&pocket])?;
    let parts = topology(&shapes, &before)?;
    let sides = faces(&parts, |p| [0.0, 10.0, 30.0, 40.0].iter().any(|x| (p.x - x).abs() < 1e-6));
    let step = Draft {
        faces: &sides,
        pull: Vec3::Z,
        around: Around::Plane(&floor),
        slant: Slant::Whole(6f64.to_radians()),
        tangent: true,
    };
    let after = draft(&mut shapes, &before, &parts, &step)?;
    let after = beside(&mut shapes, &after, 55.0)?;
    show.from(view).add("draft", "flat faces around a fixed plane, one angle", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let boss = post(&mut shapes, Vec3::ZERO, Vec3::new(0.0, 0.0, 30.0), 15.0)?;
    let hole = post(&mut shapes, Vec3::new(0.0, 0.0, 12.0), Vec3::new(0.0, 0.0, 30.0), 6.0)?;
    let before = cut(&shapes, &boss, &[&hole])?;
    let parts = topology(&shapes, &before)?;
    let round = faces(&parts, |p| p.z > 13.0 && p.z < 29.0 || (p.z - 15.0).abs() < 1e-6);
    let after = draft(&mut shapes, &before, &parts, &Draft { faces: &round, ..step })?;
    let after = beside(&mut shapes, &after, 40.0)?;
    show.from(Vec3::new(-0.3, -1.2, 1.1)).add("draft", "cylinders and cones", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let before = rounded(&mut shapes, Vec3::new(40.0, 30.0, 30.0), 7.0, true)?;
    let parts = topology(&shapes, &before)?;
    let one = faces(&parts, |p| p.y.abs() < 1e-6);
    let middle = Frame { origin: Vec3::new(0.0, 0.0, 12.0), ..Frame::WORLD };
    let slant = Slant::Both([12f64.to_radians(), 8f64.to_radians()]);
    let halved = Draft { faces: &one, around: Around::Plane(&middle), slant, ..step };
    let after = draft(&mut shapes, &before, &parts, &halved)?;
    let after = beside(&mut shapes, &after, 55.0)?;
    show.from(Vec3::new(-0.7, -1.6, 0.3));
    show.add("draft", "two angles on both sides of a parting line", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let before = rounded(&mut shapes, Vec3::new(40.0, 30.0, 30.0), 7.0, true)?;
    let parts = topology(&shapes, &before)?;
    let one = faces(&parts, |p| p.y.abs() < 1e-6);
    let after = draft(&mut shapes, &before, &parts, &Draft { faces: &one, ..step })?;
    let after = beside(&mut shapes, &after, 55.0)?;
    show.from(view).add("draft", "with the faces that go on from them", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let before = rounded(&mut shapes, Vec3::new(40.0, 30.0, 25.0), 5.0, false)?;
    let parts = topology(&shapes, &before)?;
    let walls = faces(&parts, |p| (p.z - 10.0).abs() < 1e-6);
    let slant = Slant::Whole(14f64.to_radians());
    let after = draft(&mut shapes, &before, &parts, &Draft { faces: &walls, slant, ..step })?;
    let after = beside(&mut shapes, &after, 55.0)?;
    show.from(view).add("draft", "roundings beside a wall that keep their radius", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let before = block(&mut shapes, Vec3::new(40.0, 30.0, 25.0), Vec3::ZERO)?;
    let parts = topology(&shapes, &before)?;
    let wall = faces(&parts, |p| p.x > 39.0);
    let top = (0..parts.edges.len() as u32).filter(|edge| {
        let curve = &parts.edges[*edge as usize].curve;
        let p = curve.curve.point((curve.start + curve.end) / 2.0);
        p.x > 39.0 && p.z > 24.0
    });
    let top: Vec<u32> = top.collect();
    let turned = Draft { faces: &wall, around: Around::Edges(&top), slant, ..step };
    let after = draft(&mut shapes, &before, &parts, &turned)?;
    let after = beside(&mut shapes, &after, 55.0)?;
    show.from(view).add("draft", "around an edge", &shapes, &[&before, &after])?;

    let mut shapes = Shapes::default();
    let before = post(&mut shapes, Vec3::ZERO, Vec3::new(0.0, 0.0, 30.0), 12.0)?;
    let parts = topology(&shapes, &before)?;
    let wall = faces(&parts, |p| (p.z - 15.0).abs() < 1e-6);
    let slope = Frame::around(Vec3::new(0.0, 0.0, 15.0), Vec3::new(-0.6, 0.0, 1.0)).ok_or("a plane")?;
    let leaning = Draft { faces: &wall, around: Around::Plane(&slope), slant, ..step };
    let after = draft(&mut shapes, &before, &parts, &leaning)?;
    let after = beside(&mut shapes, &after, 35.0)?;
    show.from(Vec3::new(0.0, -1.0, 0.3));
    show.add("draft", "round walls, with a plane or a pull at a slope", &shapes, &[&before, &after])?;

    // Divided last: a body that is moved forgets it
    let mut shapes = Shapes::default();
    let whole = torus(&mut shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Z }, 20.0, 7.0)?;
    let parts = topology(&shapes, &whole)?;
    let ring = split_silhouette(&mut shapes, &whole, &parts, &[0], Vec3::new(0.3, -0.5, 1.0))?;
    let ball = sphere(&mut shapes, Vec3::new(42.0, 0.0, 0.0), 12.0)?;
    let parts = topology(&shapes, &ball)?;
    let ball = split_silhouette(&mut shapes, &ball, &parts, &[0], Vec3::new(0.3, -0.5, 1.0))?;
    show.from(Vec3::new(-0.3, -1.4, 0.7));
    show.add("split_face", "along the silhouette seen from a direction", &shapes, &[&ring, &ball])?;

    // A cup with a flange and a hole in its floor, between the two halves of its mould
    let mut shapes = Shapes::default();
    let round = |shapes: &mut Shapes, low: f64, high: f64, radii: [f64; 2]| {
        let end = |z: f64, radius: f64| End { centre: Vec3::new(0.0, 0.0, z), radius };
        cone(shapes, end(low, radii[0]), end(high, radii[1]))
    };
    let (outer, flange) = (round(&mut shapes, 0.0, 24.0, [18.0, 15.0])?, round(&mut shapes, 0.0, 3.0, [25.0, 24.8])?);
    let (inner, hole) = (round(&mut shapes, -1.0, 21.0, [15.6, 12.5])?, round(&mut shapes, 20.0, 25.0, [4.0, 5.0])?);
    let full = join(&shapes, &[&outer, &flange])?;
    let part = cut(&shapes, &full, &[&inner, &hole])?;
    let parts = topology(&shapes, &part)?;
    let grown = allow_shrinkage(&mut shapes, &part, &parts, &Frame::WORLD, [0.02; 3])?;
    let grown_parts = topology(&shapes, &grown)?;
    let found = parting(&mut shapes, &grown, &grown_parts, Vec3::Z, false)?;
    let steel = block(&mut shapes, Vec3::new(70.0, 70.0, 50.0), Vec3::new(-35.0, -35.0, -14.0))?;
    let halves = split_mould(&mut shapes, &found, &steel, None)?;
    // Cut open, so that one sees both hollows
    let front = block(&mut shapes, Vec3::new(100.0, 50.0, 100.0), Vec3::new(-50.0, -50.0, -50.0))?;
    let mut open = Vec::new();
    for (body, z) in [(&halves.back, -30.0), (&grown, 0.0), (&halves.front, 30.0)] {
        let body = cut(&shapes, body, &[&front])?;
        open.push(moved(&mut shapes, &body, &Matrix { origin: Vec3::Z * z, ..Matrix::IDENTITY })?);
    }
    show.from(Vec3::new(-0.35, -1.0, 0.45));
    let [low, middle, high] = &open[..] else { return Err("three bodies".into()) };
    show.add("mould", "block divided into its two halves around a part", &shapes, &[low, middle, high])?;

    // The surface between the halves goes up and down with the lower side of the part
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, Vec3::new(40.0, 30.0, 20.0), Vec3::ZERO)?;
    let slot = block(&mut shapes, Vec3::new(14.0, 50.0, 9.0), Vec3::new(13.0, -10.0, -1.0))?;
    let bridge = cut(&shapes, &bar, &[&slot])?;
    let parts = topology(&shapes, &bridge)?;
    let found = parting(&mut shapes, &bridge, &parts, Vec3::Z, false)?;
    let steel = block(&mut shapes, Vec3::new(70.0, 60.0, 50.0), Vec3::new(-15.0, -15.0, -15.0))?;
    let halves = split_mould(&mut shapes, &found, &steel, None)?;
    let above = moved(&mut shapes, &bridge, &Matrix { origin: Vec3::Z * 32.0, ..Matrix::IDENTITY })?;
    show.from(Vec3::new(-0.5, -1.0, 0.7));
    show.add("mould", "parting line and surface that go up and down", &shapes, &[&halves.back, &above])?;

    // A roof as the surface between the halves, that begins at the lower edges of the part
    let mut shapes = Shapes::default();
    let part = block(&mut shapes, Vec3::new(40.0, 30.0, 16.0), Vec3::ZERO)?;
    let parts = topology(&shapes, &part)?;
    let found = parting(&mut shapes, &part, &parts, Vec3::Z, false)?;
    let mut sheet = Mesh::default();
    let outline = [(-40.0, -16.0), (0.0, 0.0), (40.0, 0.0), (80.0, -16.0)];
    for y in [-50.0, 80.0] {
        sheet.points.extend(outline.map(|(x, z)| Vec3::new(x, y, z)));
    }
    for i in 0..3u32 {
        let [p, q] = [i, i + 1].map(|i| sheet.points[i as usize]);
        let normal = (q - p).cross(Vec3::Y).unit().ok_or("a slope")?;
        let surface = shapes.number(Surface::Plane { frame: Frame::around(p, normal).ok_or("a plane")? });
        sheet.triangles.extend([[i, i + 1, i + 5], [i, i + 5, i + 4]]);
        sheet.surfaces.extend([surface; 2]);
    }
    let steel = block(&mut shapes, Vec3::new(70.0, 60.0, 50.0), Vec3::new(-15.0, -15.0, -20.0))?;
    let halves = split_mould(&mut shapes, &found, &steel, Some(&Body { mesh: sheet, solid: false }))?;
    let up = |shapes: &mut Shapes, body: &Body, z: f64| {
        moved(shapes, body, &Matrix { origin: Vec3::Z * z, ..Matrix::IDENTITY })
    };
    let (above, high) = (up(&mut shapes, &part, 12.0)?, up(&mut shapes, &halves.front, 45.0)?);
    show.from(Vec3::new(-0.4, -1.0, 0.3));
    show.add("mould", "along a surface of one's own", &shapes, &[&halves.back, &above, &high])?;

    // A lying bar: its wall is divided along the silhouette and its flat ends straight across
    let mut shapes = Shapes::default();
    let bar = post(&mut shapes, Vec3::ZERO, Vec3::X * 45.0, 9.0)?;
    let parts = topology(&shapes, &bar)?;
    let found = parting(&mut shapes, &bar, &parts, Vec3::Z, false)?;
    let ends = found.front.iter().filter(|front| **front).count();
    if (found.lines.len(), found.front.len(), ends) != (1, 6, 3) {
        return Err("one line around a wall and two ends, each in two parts".into());
    }
    show.from(Vec3::new(-0.6, -1.0, 0.5));
    show.add("mould", "parting lines of a part", &shapes, &[&found.body])?;

    // Six times the usual shrinkage, so that one sees it
    let mut shapes = Shapes::default();
    let plain = block(&mut shapes, Vec3::new(40.0, 30.0, 12.0), Vec3::ZERO)?;
    let hole = post(&mut shapes, Vec3::new(20.0, 15.0, -1.0), Vec3::Z * 14.0, 9.0)?;
    let before = cut(&shapes, &plain, &[&hole])?;
    let parts = topology(&shapes, &before)?;
    let after = allow_shrinkage(&mut shapes, &before, &parts, &Frame::WORLD, [0.25, 0.0, 0.12])?;
    let after = beside(&mut shapes, &after, 50.0)?;
    show.from(Vec3::new(-0.3, -1.0, 1.2));
    show.add("mould", "larger by the shrinkage, evenly or not", &shapes, &[&before, &after])?;

    // What was measured: a dovetail groove holds with both walls, the smallest slope is that of these walls
    let mut shapes = Shapes::default();
    let plain = block(&mut shapes, Vec3::new(50.0, 30.0, 20.0), Vec3::ZERO)?;
    let side = block(&mut shapes, Vec3::new(20.0, 50.0, 8.0), Vec3::new(38.0, -10.0, 6.0))?;
    let across = post(&mut shapes, Vec3::new(18.0, -1.0, 10.0), Vec3::Y * 32.0, 6.0)?;
    let held = cut(&shapes, &plain, &[&side, &across])?;
    let parts = topology(&shapes, &held)?;
    let found = undercuts(&shapes, &held, &parts, Vec3::Z)?;
    if found.len() != 2 {
        return Err("the groove and the hole are undercuts".into());
    }
    // A pin stands in each gap where it is widest
    let mut pins = Vec::new();
    for undercut in &found {
        let front = Vec3::new(undercut.place.x, -3.0, undercut.place.z);
        pins.push(post(&mut shapes, front, Vec3::Z * undercut.gap, 0.8)?);
    }
    let pins = join(&shapes, &pins.iter().collect::<Vec<_>>())?;
    show.from(Vec3::new(0.35, -1.0, 0.4));
    show.add("measure", "undercuts for a direction", &shapes, &[&held, &pins])?;

    let mut shapes = Shapes::default();
    let whole = round(&mut shapes, 0.0, 22.0, [18.0, 14.0])?;
    let hole = round(&mut shapes, -1.0, 23.0, [6.0, 9.0])?;
    let part = cut(&shapes, &whole, &[&hole])?;
    let parts = topology(&shapes, &part)?;
    let slope = slopes(&shapes, &part, &parts, Vec3::Z)?;
    let steep = slope.iter().filter(|slope| slope.least > 0.1 && slope.most < 0.2).count();
    if steep != 2 {
        return Err("two walls lean by 10.3 and 7.1 degrees".into());
    }
    show.from(Vec3::new(0.2, -1.0, 0.9));
    show.add("measure", "slope of every face for a direction", &shapes, &[&part])?;
    Ok(())
}
