// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures of holes and of the parts of housings: `cargo run --release -p show --example holes FOLDER`.

use body::{Body, Shapes, cut, join, topology};
use feature::hole::{
    DRILL_TIP, Depth, Fit, ForScrew, Head, Hole, Mouth, at_centre, at_points, for_screw, for_thread, from_edges, hole,
};
use feature::plastic::{
    Beam, Boss, BossRibs, Grid, Grille, Hook, Lip, Opening, Rest, Rib, RoundRib, ScrewBoss, Step, Web, grille, groove,
    lip, rest, rib, round_rib, round_slot, screw_boss, slot, snap_hook, snap_window, web,
};
use feature::{Axis, End, Extrude, cone, extrude, moved};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

type Done = std::result::Result<(), Box<dyn std::error::Error>>;

fn main() -> Done {
    let mut show = Show::new()?;
    holes(&mut show)?;
    ribs(&mut show)?;
    round_ribs(&mut show)?;
    webs(&mut show)?;
    bosses(&mut show)?;
    snaps(&mut show)?;
    lips(&mut show)?;
    rests(&mut show)?;
    grilles(&mut show)?;
    Ok(())
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn polygon(corners: &[(f64, f64)]) -> Result<Border> {
    let side = |i: usize| {
        let ((a, b), (c, d)) = (corners[i], corners[(i + 1) % corners.len()]);
        let (from, way) = (at(a, b, 0.0), at(c - a, d - b, 0.0));
        let direction = way.unit().ok_or_else(|| Error::argument("two corners in one place"))?;
        Ok((i as u32, Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: way.length() }))
    };
    (0..corners.len()).map(side).collect()
}

fn raised(shapes: &mut Shapes, place: Frame, corners: &[(f64, f64)], height: f64) -> Result<Body> {
    let borders = &[polygon(corners)?];
    extrude(shapes, &Extrude { place, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true })
}

fn block(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let corners = [(low.x, low.y), (high.x, low.y), (high.x, high.y), (low.x, high.y)];
    raised(shapes, Frame { origin: at(0.0, 0.0, low.z), ..Frame::WORLD }, &corners, high.z - low.z)
}

fn bar(shapes: &mut Shapes, radius: f64, from: Vec3, to: Vec3) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

/// The number of a flat face with this normal in its surface, at this distance from the origin.
fn flat(shapes: &Shapes, body: &Body, normal: Vec3, height: f64) -> Result<u32> {
    let parts = topology(shapes, body)?;
    let is = |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.cross(normal).length() < 1e-6 && (frame.origin.dot(normal) - height).abs() < 1e-6);
    let found = parts.faces.iter().position(|face| is(&shapes.surfaces[face.surface as usize]));
    found.map(|i| i as u32).ok_or_else(|| Error::broken("no such face"))
}

/// What lies behind the plane y = 0, so that one sees into the holes.
fn half(shapes: &mut Shapes, body: &Body) -> Result<Body> {
    let front = block(shapes, at(-500.0, -500.0, -500.0), at(500.0, 0.0, 500.0))?;
    cut(shapes, body, &[&front])
}

fn holes(show: &mut Show) -> Done {
    let down = |x: f64, z: f64| Axis { origin: at(x, 0.0, z), direction: -Vec3::Z };
    let view = at(0.35, -1.0, 0.7);
    let tip = Some(DRILL_TIP);

    let mut shapes = Shapes::default();
    // A pipe with a square opening, whose lower wall one of the holes only reaches.
    let whole = block(&mut shapes, at(-40.0, -15.0, 0.0), at(40.0, 15.0, 40.0))?;
    let inner = block(&mut shapes, at(-50.0, -9.0, 10.0), at(20.0, 9.0, 28.0))?;
    let pipe = cut(&shapes, &whole, &[&inner])?;
    let floor = flat(&shapes, &pipe, Vec3::Z, 10.0)?;
    let mut body = pipe;
    for (x, depth) in
        [(-30.0, Depth::Face(floor)), (-12.0, Depth::Next), (6.0, Depth::Through), (30.0, Depth::Shoulder(22.0))]
    {
        let parts = topology(&shapes, &body)?;
        let depth = if let Depth::Face(_) = depth { Depth::Face(flat(&shapes, &body, Vec3::Z, 10.0)?) } else { depth };
        body = hole(&mut shapes, &body, &parts, &[down(x, 40.0)], &Hole::new(9.0, depth))?;
    }
    let seen = half(&mut shapes, &body)?;
    show.from(view).add("hole", "straight, to a depth, through all, up to a face", &shapes, &[&seen])?;

    let mut three = |what: &str, kinds: [Hole; 3]| -> Done {
        let mut shapes = Shapes::default();
        let mut body = block(&mut shapes, at(-39.0, -13.0, 0.0), at(39.0, 13.0, 26.0))?;
        for (kind, x) in kinds.iter().zip([-26.0, 0.0, 26.0]) {
            let parts = topology(&shapes, &body)?;
            body = hole(&mut shapes, &body, &parts, &[down(x, 26.0)], kind)?;
        }
        let seen = half(&mut shapes, &body)?;
        show.from(view).add("hole", what, &shapes, &[&seen])?;
        Ok(())
    };
    let bore = |diameter, depth| Mouth::Bore { diameter, depth };
    let sink = |diameter, angle: f64, recess| Mouth::Sink { diameter, angle: angle.to_radians(), recess };
    let plain = Hole::new(7.0, Depth::Through);
    three(
        "with a counterbore",
        [
            Hole { mouth: bore(12.0, 7.0), ..plain },
            Hole { mouth: bore(18.0, 3.0), ..plain },
            Hole { mouth: bore(14.0, 9.0), tip, depth: Depth::Shoulder(18.0), ..plain },
        ],
    )?;
    three(
        "with a countersink",
        [
            Hole { mouth: sink(15.0, 90.0, 0.0), ..plain },
            Hole { mouth: sink(15.0, 60.0, 0.0), ..plain },
            Hole { mouth: sink(16.0, 82.0, 3.0), tip, depth: Depth::Shoulder(18.0), ..plain },
        ],
    )?;
    let point = |angle: f64| Hole { tip: Some(angle.to_radians()), ..Hole::new(13.0, Depth::Shoulder(12.0)) };
    three("with a drill tip of any angle", [point(118.0), point(60.0), Hole { tip: None, ..point(90.0) }])?;

    let mut shapes = Shapes::default();
    let place = Frame { origin: at(0.0, 0.0, 0.0), ..Frame::WORLD };
    let plate = raised(&mut shapes, place, &[(-45.0, -25.0), (45.0, -25.0), (32.0, 25.0), (-45.0, 25.0)], 8.0)?;
    let boss = bar(&mut shapes, 11.0, at(-25.0, 0.0, 4.0), at(-25.0, 0.0, 22.0))?;
    let mut body = join(&shapes, &[&plate, &boss])?;
    let parts = topology(&shapes, &body)?;
    let ring =
        parts.edges.iter().position(|e| matches!(&e.curve.curve, Curve::Circle { frame, .. } if frame.origin.z > 20.0));
    let centre = at_centre(&shapes, &parts, ring.ok_or("the boss has no round edge")? as u32)?;
    let top = flat(&shapes, &body, Vec3::Z, 8.0)?;
    let along = |a: Vec3| {
        let middle = |e: &body::Edge| e.curve.curve.point((e.curve.start + e.curve.end) / 2.0);
        parts.edges.iter().position(|e| (middle(e) - a).length() < 1e-6).map(|i| i as u32).ok_or("no such edge")
    };
    let edges = [(along(at(0.0, -25.0, 8.0))?, 9.0), (along(at(38.5, 0.0, 8.0))?, 9.0)];
    let corner = from_edges(&shapes, &parts, top, edges)?;
    let sketch = Frame { origin: at(6.0, 4.0, 8.0), ..Frame::WORLD };
    let mut places =
        at_points(&sketch, &[at(-6.0, 0.0, 0.0), at(4.0, 10.0, 0.0), at(14.0, 0.0, 0.0), at(4.0, -10.0, 0.0)]);
    places.push(corner);
    body = hole(&mut shapes, &body, &parts, &places, &Hole::new(6.0, Depth::Through))?;
    let parts = topology(&shapes, &body)?;
    body = hole(&mut shapes, &body, &parts, &[centre], &Hole::new(10.0, Depth::Shoulder(14.0)))?;
    let what = "at points of a sketch, at the centre of a circle, by distances from edges";
    show.from(at(0.3, -1.0, 1.3)).add("hole", what, &shapes, &[&body])?;

    // Three sizes from the tables, each with its counterbore, its countersink and its tapping drill.
    let mut shapes = Shapes::default();
    let mut body = block(&mut shapes, at(-60.0, 0.0, 0.0), at(60.0, 60.0, 22.0))?;
    for (size, x) in [5, 8, 10].iter().zip([-42.0, -8.0, 36.0]) {
        let name = format!("M{size}");
        let screw = ForScrew { size: &name, fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through };
        let kinds = [
            for_screw(&screw)?,
            for_screw(&ForScrew { head: Some(Head::Flat), ..screw })?,
            for_thread(&name, Some(9.0))?,
        ];
        for (kind, y) in kinds.iter().zip([12.0, 34.0, 50.0]) {
            let parts = topology(&shapes, &body)?;
            let place = Axis { origin: at(x, y, 22.0), direction: -Vec3::Z };
            body = hole(&mut shapes, &body, &parts, &[place], kind)?;
        }
    }
    show.from(at(0.2, -0.8, 1.6)).add("hole", "clearance and tapped holes from a table of sizes", &shapes, &[&body])?;
    Ok(())
}

/// Lines from corner to corner, open.
fn along(corners: &[(f64, f64)]) -> Result<Border> {
    let mut border = polygon(corners)?;
    border.pop();
    Ok(border)
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    let frame = Frame { origin: at(x, y, 0.0), ..Frame::WORLD };
    vec![(0, Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: 2.0 * PI })]
}

/// Moves a body by some millimetres.
fn beside(shapes: &mut Shapes, body: &Body, way: Vec3) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: way, ..Matrix::IDENTITY })
}

/// An open box with walls of 3 mm.
fn tray(shapes: &mut Shapes, low: Vec3, high: Vec3) -> Result<Body> {
    let whole = block(shapes, low, high)?;
    let hollow = block(shapes, low + at(3.0, 3.0, 3.0), high + at(-3.0, -3.0, 5.0))?;
    cut(shapes, &whole, &[&hollow])
}

const RIB: &str = "rib";

fn ribs(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    // An angle with four ribs: in the middle, to one side, along an arc, and with a depth.
    let floor = block(&mut shapes, at(0.0, 0.0, 0.0), at(50.0, 100.0, 5.0))?;
    let wall = block(&mut shapes, at(0.0, 0.0, 0.0), at(5.0, 100.0, 45.0))?;
    let mut body = join(&shapes, &[&floor, &wall])?;
    let upright = |y: f64| Frame { origin: at(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let straight = along(&[(5.0, 40.0), (42.0, 5.0)])?;
    let round = Frame { origin: at(45.0, 40.0, 0.0), ..Frame::WORLD };
    let bow = vec![(0, Segment { curve: Curve::Circle { frame: round, radius: 35.0 }, start: PI, end: 1.5 * PI })];
    let bow = [along(&[(5.0, 40.0), (10.0, 40.0)])?, bow].concat();
    let bow: Border = (0..).zip(bow).map(|(i, (_, piece))| (i, piece)).collect();
    let all = [
        (14.0, &straight, [2.0; 2], None),
        (38.0, &straight, [0.0, 6.0], None),
        (62.0, &bow, [2.0; 2], None),
        (86.0, &straight, [2.0; 2], Some(8.0)),
    ];
    for (y, line, sides, depth) in all {
        let towards = at(-1.0, -1.0, 0.0);
        body = rib(&mut shapes, &body, &Rib { place: upright(y), line, towards, sides, depth, extend: true })?;
    }
    let what = "rib from an open line to the body, thickness to one or both sides, with depth";
    show.from(at(1.0, -0.8, 0.75)).add(RIB, what, &shapes, &[&body])?;

    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, at(0.0, 0.0, 0.0), at(80.0, 30.0, 20.0))?;
    let line = along(&[(10.0, 15.0), (30.0, 15.0), (45.0, 8.0), (80.0, 8.0)])?;
    let cutter = Rib {
        place: upright(15.0),
        line: &line,
        towards: at(0.0, 1.0, 0.0),
        sides: [4.0, 4.0],
        depth: None,
        extend: false,
    };
    let body = slot(&mut shapes, &bar, &cutter)?;
    show.from(at(0.7, -0.8, 1.1)).add(RIB, "slot from an open line out of the body", &shapes, &[&body])?;
    Ok(())
}

fn round_ribs(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let place = Frame { origin: at(0.0, 0.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin: at(0.0, 0.0, 0.0), direction: Vec3::Z };
    let shaft = bar(&mut shapes, 10.0, at(0.0, 0.0, 0.0), at(0.0, 0.0, 70.0))?;
    let (collar, part) =
        (along(&[(10.0, 10.0), (20.0, 14.0), (20.0, 20.0), (10.0, 20.0)])?, along(&[(18.0, 45.0), (18.0, 55.0)])?);
    let one = RoundRib { place, line: &collar, axis, inwards: true, depth: None, angles: None, extend: true };
    let body = round_rib(&mut shapes, &shaft, &one)?;
    let two = RoundRib { line: &part, angles: Some([-0.4, 1.9]), extend: false, ..one };
    let body = round_rib(&mut shapes, &body, &two)?;
    show.from(at(0.8, -1.0, 0.5)).add(RIB, "around an axis, full or in part", &shapes, &[&body])?;

    let mut shapes = Shapes::default();
    let shaft = bar(&mut shapes, 14.0, at(0.0, 0.0, 0.0), at(0.0, 0.0, 70.0))?;
    let (deep, bent) =
        (along(&[(9.0, 12.0), (9.0, 22.0)])?, along(&[(14.0, 35.0), (8.0, 41.0), (8.0, 47.0), (14.0, 53.0)])?);
    let one = RoundRib { place, line: &deep, axis, inwards: false, depth: None, angles: None, extend: false };
    let body = round_slot(&mut shapes, &shaft, &one)?;
    let body = round_slot(&mut shapes, &body, &RoundRib { line: &bent, angles: Some([-0.8, 1.6]), ..one })?;
    show.from(at(0.8, -1.0, 0.5)).add(RIB, "groove around an axis, full or in part", &shapes, &[&body])?;
    Ok(())
}

fn webs(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let body = tray(&mut shapes, at(0.0, 0.0, 0.0), at(90.0, 60.0, 25.0))?;
    let mut lines = [
        along(&[(10.0, 15.0), (80.0, 15.0)])?,
        along(&[(10.0, 45.0), (80.0, 45.0)])?,
        along(&[(25.0, 10.0), (25.0, 50.0)])?,
        along(&[(25.0, 15.0), (65.0, 45.0)])?,
        circle(65.0, 30.0, 10.0),
    ]
    .concat();
    for (i, line) in lines.iter_mut().enumerate() {
        line.0 = i as u32;
    }
    let place = Frame { origin: at(0.0, 0.0, 18.0), ..Frame::WORLD };
    let net = Web { place, lines: &lines, thickness: 2.0, depth: None, draft: 0.0, extend: true };
    let body = web(&mut shapes, &body, &net)?;
    show.from(at(0.35, -0.8, 1.3)).add(RIB, "web: a net of ribs across a hollow", &shapes, &[&body])?;
    Ok(())
}

fn bosses(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let lower = tray(&mut shapes, at(-30.0, -25.0, 0.0), at(30.0, 25.0, 10.0))?;
    let whole = block(&mut shapes, at(-30.0, -25.0, 10.0), at(30.0, 25.0, 50.0))?;
    let hollow = block(&mut shapes, at(-27.0, -22.0, 5.0), at(27.0, 22.0, 47.0))?;
    let upper = cut(&shapes, &whole, &[&hollow])?;
    let ribs = Some(BossRibs { count: 4, thickness: 2.0, below: 6.0, slope: 0.4, turn: PI / 4.0 });
    let screw = ForScrew { size: "M5", fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through };
    let post = Boss { draft: 0.015, foot: 1.0, ribs, ..Boss::new(12.0) };
    let joint = ScrewBoss {
        lower: Boss {
            step: Step::Collar { diameter: 7.5, height: 2.0 },
            hole: Some(Hole { tip: Some(DRILL_TIP), ..for_thread("M5", Some(9.0))? }),
            ..post
        },
        upper: Boss { step: Step::Recess { diameter: 8.0, depth: 2.5 }, back: Some(for_screw(&screw)?), ..post },
        gap: 0.0,
    };
    let place = Frame { origin: at(0.0, 0.0, 22.0), ..Frame::WORLD };
    let [lower, upper] = screw_boss(&mut shapes, [&lower, &upper], &place, &joint)?;
    // The lower half as it is, and beside it both together, open at the front, with the upper one lifted a little.
    let whole = beside(&mut shapes, &lower, at(-75.0, 0.0, 0.0))?;
    let front = half(&mut shapes, &lower)?;
    let back = half(&mut shapes, &upper)?;
    let back = beside(&mut shapes, &back, at(0.0, 0.0, 8.0))?;
    let what = "two halves with holes, ribs and rounded foot";
    show.from(at(0.25, -1.0, 0.9)).add("boss", what, &shapes, &[&whole, &front, &back])?;
    Ok(())
}

fn snaps(show: &mut Show) -> Done {
    let hook = Hook {
        beam: Beam { length: 24.0, thickness: [3.0, 1.8], width: [12.0, 8.0] },
        undercut: 2.0,
        hold: FRAC_PI_2,
        lead: 0.5,
        land: 1.0,
        tip: 1.2,
        foot: 1.5,
    };
    let mut shapes = Shapes::default();
    let base = block(&mut shapes, at(-14.0, -16.0, -4.0), at(10.0, 16.0, 0.0))?;
    let made = snap_hook(&mut shapes, &Frame::WORLD, &hook)?;
    let body = join(&shapes, &[&base, &made])?;
    println!("strain of the hook on its way in: {:.2} %", 100.0 * hook.beam.strain(hook.undercut)?);
    show.from(at(1.0, -1.1, 0.5)).add("snap", "hook with its bending strain", &shapes, &[&body])?;

    // The wall in front of the hook, moved away so that both show
    let wall = block(&mut shapes, at(0.2, -16.0, 6.0), at(3.0, 16.0, 40.0))?;
    let wall = snap_window(&mut shapes, &wall, &Frame::WORLD, &hook, 0.4, None)?;
    let wall = beside(&mut shapes, &wall, at(24.0, 0.0, 0.0))?;
    show.from(at(1.0, -1.1, 0.5)).add("snap", "window for the catch of a hook", &shapes, &[&body, &wall])?;
    Ok(())
}

fn lips(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let half_box = tray(&mut shapes, at(0.0, 0.0, 0.0), at(50.0, 40.0, 16.0))?;
    let rim = |shapes: &Shapes| -> Result<(body::Topology, u32)> {
        let face = flat(shapes, &half_box, Vec3::Z, 16.0)?;
        Ok((topology(shapes, &half_box)?, face))
    };
    let (parts, face) = rim(&shapes)?;
    let kind = Lip { outside: false, edges: None, width: 1.5, height: 3.0, draft: 0.05 };
    let with_lip = lip(&mut shapes, &half_box, &parts, face, &kind)?;
    let grooved = groove(&mut shapes, &half_box, &parts, face, &kind, [0.2, 0.5])?;
    let front = block(&mut shapes, at(-50.0, -50.0, -50.0), at(100.0, 20.0, 100.0))?;
    let view = at(0.5, -1.0, 0.8);
    for (body, what) in [(&with_lip, "lip along a rim"), (&grooved, "groove for a lip, with clearance")] {
        // Whole, and beside it cut open
        let open = cut(&shapes, body, &[&front])?;
        let open = beside(&mut shapes, &open, at(62.0, 0.0, 0.0))?;
        show.from(view).add("lip", what, &shapes, &[body, &open])?;
    }
    Ok(())
}

fn rests(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let bars = |shapes: &mut Shapes, radius: f64| bar(shapes, radius, at(0.0, 0.0, 0.0), at(0.0, 60.0, 0.0));
    let (outer, inner) = (bars(&mut shapes, 30.0)?, bars(&mut shapes, 27.0)?);
    let below = block(&mut shapes, at(-50.0, -10.0, -50.0), at(50.0, 70.0, 0.0))?;
    let solid = cut(&shapes, &outer, &[&below])?;
    let cover = cut(&shapes, &solid, &[&inner])?;
    let borders = [polygon(&[(-14.0, 15.0), (14.0, 15.0), (14.0, 45.0), (-14.0, 45.0)])?];
    let place = |z: f64| Frame { origin: at(0.0, 0.0, z), ..Frame::WORLD };
    let one = rest(&mut shapes, &solid, &Rest { place: place(28.0), borders: &borders, wall: None })?;
    show.from(at(0.6, -1.0, 0.9)).add("rest", "flat place on a round body", &shapes, &[&one])?;

    let two = rest(&mut shapes, &cover, &Rest { place: place(28.0), borders: &borders, wall: Some(3.0) })?;
    let front = block(&mut shapes, at(-50.0, -10.0, -10.0), at(50.0, 30.0, 50.0))?;
    let open = cut(&shapes, &two, &[&front])?;
    let open = beside(&mut shapes, &open, at(75.0, 0.0, 0.0))?;
    let what = "flat place on a thin wall, equally thick";
    show.from(at(0.4, -1.0, 0.6)).add("rest", what, &shapes, &[&two, &open])?;
    Ok(())
}

fn grilles(show: &mut Show) -> Done {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, at(0.0, 0.0, 0.0), at(80.0, 50.0, 3.0))?;
    let frame = vec![polygon(&[(0.0, 0.0), (80.0, 0.0), (80.0, 50.0), (0.0, 50.0)])?];
    let round = vec![circle(40.0, 25.0, 23.0)];
    let grid = |step: [f64; 2], shifted, turn| Grid { start: at(40.0, 25.0, 0.0), step, shifted, turn };
    let six = Opening::Hexagon(6.0);
    let kinds = [
        (Opening::Round(5.0), grid([8.0, 8.0], false, 0.0), &frame, "round holes in rows"),
        (six, grid([7.5, 7.5 * 0.75_f64.sqrt()], true, 0.0), &round, "six-sided holes in a round field"),
        (Opening::Square(5.0), grid([8.0, 8.0], true, 0.0), &frame, "square holes, every second row shifted"),
        (Opening::Slot { length: 16.0, width: 3.0 }, grid([19.0, 6.0], true, 0.5), &frame, "slots, turned"),
    ];
    let place = Frame { origin: at(0.0, 0.0, 3.0), ..Frame::WORLD };
    for (opening, grid, outline, what) in kinds {
        let kind = Grille { opening, grid, margin: 2.0, depth: None };
        let body = grille(&mut shapes, &plate, &place, outline, &kind)?;
        show.from(at(0.2, -0.7, 1.3)).add("grille", what, &shapes, &[&body])?;
    }
    Ok(())
}
