// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Parts of housings: what is refused, the strain of a hook by closed formulas, and joints of two halves worked out by hand.

mod parts;

use body::{Body, Shapes, join, measure, topology};
use feature::hole::{Depth, Fit, ForScrew, Head, Hole, Mouth, for_screw, for_thread};
use feature::plastic::{
    Beam, Boss, BossRibs, Grid, Grille, Hook, Lip, Opening, Rest, Rib, RoundRib, ScrewBoss, Step, Web, boss, grille,
    groove, lip, openings, rest, rib, round_rib, screw_boss, slot, snap_hook, snap_window, web,
};
use feature::{Axis, moved};
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Fault, Matrix, Result, Vec3};
use parts::{arc, block, face_at, lines, polygon, upright};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

#[track_caller]
fn says<T>(result: Result<T>, fault: Fault, text: &str) {
    match result {
        Ok(_) => panic!("this had to be refused: {text}"),
        Err(error) => {
            assert_eq!(error.fault, fault, "{error}");
            assert!(error.text.contains(text), "{error}");
        }
    }
}

#[track_caller]
fn near(value: f64, expected: f64) {
    assert!((value - expected).abs() <= 1e-9 * expected.abs().max(1.0), "{value} is not {expected}");
}

fn volume(shapes: &Shapes, body: &Body) -> f64 {
    measure(shapes, body).expect("a body has a size").volume
}

/// A floor of 60 x 40 x 5 and a wall of 5 x 40 x 40 at x = 0.
fn corner(shapes: &mut Shapes) -> Result<Body> {
    let (floor, wall) = (block(shapes, [60.0, 40.0, 5.0], [0.0; 3])?, block(shapes, [5.0, 40.0, 40.0], [0.0; 3])?);
    join(shapes, &[&floor, &wall])
}

/// The plane y = 20, seen against y: its x is that of space, and its y is z.
fn upright_plane() -> Frame {
    Frame { origin: Vec3::Y * 20.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);

fn spline() -> Border {
    let points = vec![Vec3::new(5.0, 30.0, 0.0), Vec3::new(20.0, 10.0, 0.0), Vec3::new(45.0, 5.0, 0.0)];
    let spline = Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], points, weights: Vec::new() };
    vec![(0, Segment { curve: Curve::Spline(Arc::new(spline)), start: 0.0, end: 1.0 })]
}

#[test]
fn ribs_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = corner(&mut shapes)?;
    let mut with = |line: &[[f64; 2]], change: fn(&mut Rib)| {
        let line = lines(line);
        let mut own =
            Rib { place: upright_plane(), line: &line, towards: DOWN, sides: [1.0; 2], depth: None, extend: false };
        change(&mut own);
        rib(&mut shapes, &body, &own)
    };
    let good = [[5.0, 30.0], [45.0, 5.0]];
    with(&good, |_| ())?;
    says(with(&[[5.0, 30.0], [80.0, 5.0]], |_| ()), Fault::Refused, "does not meet the body on its way");
    says(with(&[[20.0, 60.0], [30.0, 60.0]], |rib| rib.extend = true), Fault::Refused, "does not meet the body");
    says(with(&[[1.0, 3.0], [4.0, 2.0]], |_| ()), Fault::Refused, "wholly inside");
    says(with(&good, |rib| rib.sides = [0.0; 2]), Fault::Refused, "without thickness");
    says(with(&good, |rib| rib.sides = [-1.0, 3.0]), Fault::Refused, "cannot be -1 mm");
    says(with(&good, |rib| rib.sides = [f64::NAN, 3.0]), Fault::Refused, "cannot be NaN mm");
    says(with(&good, |rib| rib.towards = Vec3::Z), Fault::Argument, "needs a direction");
    says(with(&good, |rib| rib.depth = Some(0.0)), Fault::Refused, "depth of a rib cannot be 0 mm");
    says(with(&good, |rib| rib.towards = Vec3::new(40.0, -25.0, 0.0)), Fault::Refused, "runs along the way");
    says(with(&[[5.0, 30.0], [30.0, 20.0], [20.0, 10.0]], |_| ()), Fault::Refused, "goes back over itself");
    says(with(&[[5.0, 30.0], [30.0, 20.0], [20.0, 10.0], [5.0, 30.0]], |_| ()), Fault::Refused, "closed");
    // A bar in the air between nothing
    says(with(&[[20.0, 30.0], [40.0, 30.0]], |rib| rib.depth = Some(2.0)), Fault::Refused, "does not touch the body");
    // The second line does not begin where the first one ends.
    let mut apart = lines(&good);
    apart.extend(lines(&[[50.0, 5.0], [55.0, 5.0]]));
    let mut own =
        Rib { place: upright_plane(), line: &apart, towards: DOWN, sides: [1.0; 2], depth: None, extend: false };
    says(rib(&mut shapes, &body, &own), Fault::Refused, "do not follow each other");
    let bent = spline();
    own.line = &bent;
    says(rib(&mut shapes, &body, &own), Fault::Missing, "ellipses and splines");
    own.line = &[];
    says(rib(&mut shapes, &body, &own), Fault::Refused, "no line");
    let above = lines(&[[10.0, 50.0], [50.0, 50.0]]);
    let own = Rib { line: &above, depth: Some(5.0), ..own };
    says(slot(&mut shapes, &body, &own), Fault::Refused, "does not meet the body");
    Ok(())
}

#[test]
fn a_rib_in_any_place() -> Result<()> {
    // The same rib with everything turned and moved has the same volume.
    let mut shapes = Shapes::default();
    let body = corner(&mut shapes)?;
    let turn = feature::turn(&Axis { origin: Vec3::ZERO, direction: Vec3::new(2.0, -1.0, 2.0) / 3.0 }, 0.7)?;
    let matrix = Matrix { origin: Vec3::new(120.0, -35.0, 8.0), ..turn };
    let body = moved(&mut shapes, &body, &matrix)?;
    let plane = upright_plane();
    let place = Frame {
        origin: matrix.point(plane.origin),
        x: matrix.vector(plane.x),
        y: matrix.vector(plane.y),
        z: matrix.vector(plane.z),
    };
    let line = lines(&[[5.0, 30.0], [45.0, 5.0]]);
    let own = Rib { place, line: &line, towards: DOWN, sides: [1.5; 2], depth: None, extend: true };
    let made = rib(&mut shapes, &body, &own)?;
    near(volume(&shapes, &made), 60.0 * 40.0 * 5.0 + 5.0 * 40.0 * 35.0 + 3.0 * 500.0);
    Ok(())
}

#[test]
fn an_arc_that_turns_back_is_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = corner(&mut shapes)?;
    let line = vec![(0, arc(30.0, 20.0, 5.0, -PI / 4.0, PI))];
    let own = Rib { place: upright_plane(), line: &line, towards: DOWN, sides: [1.0; 2], depth: None, extend: false };
    says(rib(&mut shapes, &body, &own), Fault::Refused, "goes back over itself");
    Ok(())
}

#[test]
fn round_ribs_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let shaft = upright(&mut shapes, 10.0, 0.0, 40.0, [0.0; 2])?;
    let place = Frame { x: Vec3::X, y: Vec3::Z, z: -Vec3::Y, ..Frame::WORLD };
    let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let mut with = |line: &[[f64; 2]], axis: Axis, inwards: bool| {
        let line = lines(line);
        round_rib(
            &mut shapes,
            &shaft,
            &RoundRib { place, line: &line, axis, inwards, depth: None, angles: None, extend: false },
        )
    };
    let good = [[15.0, 10.0], [15.0, 20.0]];
    with(&good, axis, true)?;
    says(with(&good, axis, false), Fault::Refused, "does not meet the body on its way");
    says(with(&[[15.0, 50.0], [15.0, 60.0]], axis, true), Fault::Refused, "does not meet the body on its way");
    // A disc between two flanges touches the body, but fills the axis.
    says(with(&[[8.0, 41.0], [8.0, 45.0]], axis, true), Fault::Refused, "does not meet the body on its way");
    says(with(&[[-5.0, 10.0], [15.0, 20.0]], axis, true), Fault::Refused, "crosses the axis");
    let beside = Axis { origin: Vec3::Y, direction: Vec3::Z };
    says(with(&good, beside, true), Fault::Refused, "axis does not lie in the plane");
    says(with(&good, Axis { direction: Vec3::Y, ..axis }, true), Fault::Refused, "axis does not lie in the plane");
    Ok(())
}

#[test]
fn webs_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, [80.0, 60.0, 30.0], [0.0; 3])?;
    let inner = block(&mut shapes, [72.0, 52.0, 30.0], [4.0, 4.0, 4.0])?;
    let tray = body::cut(&shapes, &whole, &[&inner])?;
    let mut with = |net: Border, change: fn(&mut Web)| {
        let place = Frame { origin: Vec3::Z * 25.0, ..Frame::WORLD };
        let mut own = Web { place, lines: &net, thickness: 2.0, depth: None, draft: 0.0, extend: true };
        change(&mut own);
        web(&mut shapes, &tray, &own)
    };
    let one = || lines(&[[20.0, 30.0], [60.0, 30.0]]);
    with(one(), |_| ())?;
    says(with(one(), |web| web.thickness = 0.0), Fault::Refused, "thickness of a web cannot be 0 mm");
    says(with(one(), |web| web.draft = -0.1), Fault::Refused, "draft of a web");
    says(with(one(), |web| web.place.origin.z = 35.0), Fault::Refused, "does not meet the body");
    says(with(one(), |web| web.place.origin.z = -5.0), Fault::Refused, "below the body");
    says(with(one(), |web| (web.depth, web.extend) = (Some(5.0), false)), Fault::Refused, "does not touch the body");
    says(with(Vec::new(), |_| ()), Fault::Refused, "no line");
    let sharp = lines(&[[20.0, 30.0], [60.0, 30.0], [20.0, 31.0]]);
    says(with(sharp, |_| ()), Fault::Refused, "so small an angle");
    let mut beside_an_arc = vec![(0, arc(40.0, 30.0, 10.0, 0.0, PI))];
    beside_an_arc.extend(lines(&[[50.0, 30.0], [70.0, 30.0]]));
    says(with(beside_an_arc, |_| ()), Fault::Missing, "sharp corner beside an arc");
    Ok(())
}

#[test]
fn bosses_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [60.0, 50.0, 5.0], [0.0; 3])?;
    let mut with = |x: f64, z: f64, own: Boss| {
        let place = Frame { origin: Vec3::new(x, 25.0, z), ..Frame::WORLD };
        boss(&mut shapes, &plate, &place, &own)
    };
    let post = Boss::new(10.0);
    let hole = |diameter: f64| Some(Hole::new(diameter, Depth::Shoulder(10.0)));
    let ribs = BossRibs { count: 4, thickness: 2.0, below: 5.0, slope: 0.5, turn: 0.0 };
    with(30.0, 20.0, post)?;
    // Ribs from the very end of the post. Each has two sides and a slope, and nothing level. They part the side of the post
    // into four faces between them and four above their slopes.
    let full = with(30.0, 20.0, Boss { ribs: Some(BossRibs { below: 0.0, ..ribs }), ..post })?;
    says(with(2.0, 20.0, post), Fault::Refused, "with its whole width");
    says(with(30.0, 4.0, post), Fault::Refused, "wholly inside");
    says(with(30.0, -1.0, post), Fault::Refused, "begins below the body");
    says(with(30.0, 20.0, Boss::new(0.0)), Fault::Refused, "diameter of a boss cannot be 0 mm");
    says(with(30.0, 20.0, Boss { hole: hole(10.0), ..post }), Fault::Refused, "leaves nothing of a boss");
    says(with(30.0, 20.0, Boss { back: hole(12.0), ..post }), Fault::Refused, "as wide as the boss");
    says(with(30.0, 20.0, Boss { ribs: Some(BossRibs { count: 0, ..ribs }), ..post }), Fault::Refused, "0 ribs");
    says(
        with(30.0, 20.0, Boss { ribs: Some(BossRibs { thickness: 10.0, ..ribs }), ..post }),
        Fault::Refused,
        "as thick",
    );
    says(with(30.0, 20.0, Boss { ribs: Some(BossRibs { slope: 0.0, ..ribs }), ..post }), Fault::Refused, "lean less");
    let collar = Step::Collar { diameter: 10.0, height: 2.0 };
    says(with(30.0, 20.0, Boss { step: collar, ..post }), Fault::Refused, "not thinner than its boss");
    let recess = Step::Recess { diameter: 4.0, depth: 2.0 };
    says(with(30.0, 20.0, Boss { step: recess, hole: hole(5.0), ..post }), Fault::Refused, "wider than the hole");
    let at_a_face = Some(Hole::new(3.0, Depth::Face(0)));
    says(with(30.0, 20.0, Boss { hole: at_a_face, ..post }), Fault::Argument, "cannot end at a face");
    assert_eq!(topology(&shapes, &full)?.faces.len(), 6 + 1 + 8 + 4 * 3);
    Ok(())
}

/// Two plates, 40 mm apart, with the joint of an M5 screw between them.
#[test]
fn two_halves_of_a_joint() -> Result<()> {
    let mut shapes = Shapes::default();
    let lower = block(&mut shapes, [60.0, 50.0, 5.0], [0.0; 3])?;
    let upper = block(&mut shapes, [60.0, 50.0, 5.0], [0.0, 0.0, 45.0])?;
    let size = format!("M{}", 5);
    let head = for_screw(&ForScrew { size: &size, fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through })?;
    let Mouth::Bore { diameter: wide, depth: deep } = head.mouth else { panic!("a socket head has a counterbore") };
    let thread = Hole { tip: None, ..for_thread(&size, Some(10.0))? };
    let Depth::Shoulder(threaded) = thread.depth else { panic!("a thread of 10 mm has a depth") };
    let joint = ScrewBoss {
        lower: Boss { step: Step::Collar { diameter: 7.0, height: 2.0 }, hole: Some(thread), ..Boss::new(12.0) },
        upper: Boss { step: Step::Recess { diameter: 7.4, depth: 2.5 }, back: Some(head), ..Boss::new(12.0) },
        gap: 0.5,
    };
    let place = Frame { origin: Vec3::new(30.0, 25.0, 24.5), ..Frame::WORLD };
    let [below, above] = screw_boss(&mut shapes, [&lower, &upper], &place, &joint)?;
    let disc = |diameter: f64, height: f64| PI * diameter * diameter / 4.0 * height;
    let expected = 15_000.0 + disc(12.0, 19.5) + disc(7.0, 2.0) - disc(thread.diameter, threaded + 2.0);
    near(volume(&shapes, &below), expected);
    // From 25 to 45, and the head from the upper side at 50
    let through = 25.0 - 2.5 - deep;
    let expected = 15_000.0 + disc(12.0, 20.0) - disc(7.4, 2.5) - disc(wide, deep) - disc(head.diameter, through);
    near(volume(&shapes, &above), expected);
    // The collar has room in the recess, so the two halves only face each other.
    assert!(body::intersect(&shapes, &below, &above)?.mesh.triangles.is_empty());

    let high = Boss { step: Step::Collar { diameter: 7.0, height: 4.0 }, ..joint.lower };
    let with = ScrewBoss { lower: high, ..joint };
    says(screw_boss(&mut shapes, [&lower, &upper], &place, &with), Fault::Refused, "does not fit into the other");
    let flat = Boss { step: Step::None, ..joint.upper };
    let with = ScrewBoss { upper: flat, ..joint };
    says(screw_boss(&mut shapes, [&lower, &upper], &place, &with), Fault::Refused, "does not fit into the other");
    Ok(())
}

#[test]
fn the_strain_of_a_hook() -> Result<()> {
    let equal = Beam { length: 20.0, thickness: [2.0; 2], width: [6.0; 2] };
    // 3/2 t y / l², and the force w t³ E y / (4 l³)
    near(equal.strain(1.5)?, 1.5 * 2.0 * 1.5 / 400.0);
    near(equal.deflection(0.02)?, 0.02 * 400.0 / 3.0);
    near(equal.force(1.5, 2000.0)?, 6.0 * 8.0 * 2000.0 * 1.5 / (4.0 * 8000.0));
    // Half the thickness at the end: the integral of u² / ((1 + u) / 2)³ from 0 to 1 is 8 (ln 2 - 5/8).
    let thinner = Beam { thickness: [2.0, 1.0], ..equal };
    let way = 2.0 * 8.0 * (2f64.ln() - 0.625);
    near(thinner.deflection(0.02)?, way * 0.02 * 400.0 / 2.0);
    assert!((way - 1.09).abs() < 0.005, "the tables of the makers have 1.09, this is {way}");
    // A quarter of the width: the integral of u² / ((1 + 3u) / 4) is 4 (1/6 - 1/9 + ln 4 / 27).
    let narrower = Beam { width: [8.0, 2.0], ..equal };
    let way = 2.0 * 4.0 * (1.0 / 6.0 - 1.0 / 9.0 + 4f64.ln() / 27.0);
    near(narrower.deflection(0.02)?, way * 0.02 * 400.0 / 2.0);
    assert!((way - 0.86).abs() < 0.005, "the tables of the makers have 0.86, this is {way}");
    // A quarter of the thickness: the strain is largest a third of the way from the end, 4/3 of that at the root.
    // The integral of u² / ((1 + 3u) / 4)³ is 64/27 (ln 4 + 2/4 - 2 - 1/32 + 1/2).
    let thin = Beam { thickness: [2.0, 0.5], ..equal };
    let way = 2.0 * 64.0 / 27.0 * (4f64.ln() - 1.5 + 0.5 - 1.0 / 32.0);
    near(thin.strain(1.0)?, 4.0 / 3.0 * 2.0 / (400.0 * way));

    let hook =
        Hook { beam: equal, undercut: 1.5, hold: FRAC_PI_2, lead: 30f64.to_radians(), land: 0.0, tip: 1.0, foot: 0.0 };
    let (across, slope) = (4.5, 30f64.to_radians().tan());
    near(hook.push(2000.0, 0.3)?, across * (0.3 + slope) / (1.0 - 0.3 * slope));
    says(hook.pull(2000.0, 0.3), Fault::Refused, "does not slide");
    says(Hook { hold: 80f64.to_radians(), ..hook }.pull(2000.0, 0.3), Fault::Refused, "does not slide");
    assert!(Hook { hold: 45f64.to_radians(), ..hook }.pull(2000.0, 0.3)? > hook.push(2000.0, 0.3)?);
    says(equal.deflection(0.0), Fault::Refused, "a strain of 0");
    says(equal.strain(-1.0), Fault::Refused, "cannot be -1 mm");
    says(Beam { length: 0.0, ..equal }.strain(1.0), Fault::Refused, "length of a hook");
    Ok(())
}

#[test]
fn hooks_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let beam = Beam { length: 20.0, thickness: [2.0; 2], width: [6.0; 2] };
    let good = Hook { beam, undercut: 1.5, hold: FRAC_PI_2, lead: 0.5, land: 0.0, tip: 1.0, foot: 0.5 };
    let mut with = |hook: Hook| snap_hook(&mut shapes, &Frame::WORLD, &hook);
    with(good)?;
    says(with(Hook { undercut: 0.0, ..good }), Fault::Refused, "undercut of a hook");
    says(with(Hook { tip: 3.5, ..good }), Fault::Refused, "nothing leads it in");
    says(with(Hook { hold: 2.0, ..good }), Fault::Refused, "less than a quarter turn");
    says(with(Hook { lead: FRAC_PI_2, ..good }), Fault::Refused, "less than a quarter turn");
    says(with(Hook { foot: 25.0, ..good }), Fault::Refused, "larger than the hook is long");
    says(with(Hook { beam: Beam { thickness: [2.0, 3.0], ..beam }, ..good }), Fault::Refused, "thicker or wider");
    let behind = block(&mut shapes, [5.0, 30.0, 40.0], [-20.0, -15.0, 0.0])?;
    says(snap_window(&mut shapes, &behind, &Frame::WORLD, &good, 0.2, None), Fault::Refused, "behind the body");
    // A wall right in front of the beam: with its window the hook stands free in it and holds behind its lower edge.
    let wall = block(&mut shapes, [3.0, 30.0, 34.0], [0.0, -15.0, 6.0])?;
    let hook = snap_hook(&mut shapes, &Frame::WORLD, &Hook { lead: 1.0, ..good })?;
    assert!(!body::intersect(&shapes, &wall, &hook)?.mesh.triangles.is_empty());
    let open = snap_window(&mut shapes, &wall, &Frame::WORLD, &Hook { lead: 1.0, ..good }, 0.2, None)?;
    assert!(body::intersect(&shapes, &open, &hook)?.mesh.triangles.is_empty());
    // It holds with all of its catch, 1.5 x 6.
    let held = body::contact(&shapes, &open, &hook)?;
    let level = |t: &[u32; 3]| t.iter().all(|i| (held.mesh.points[*i as usize].z - 20.0).abs() < 1e-9);
    let area = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| held.mesh.points[i as usize]);
        (b - a).cross(c - a).length() / 2.0
    };
    near(held.mesh.triangles.iter().filter(|t| level(t)).map(area).sum(), 1.5 * 6.0);
    Ok(())
}

#[test]
fn lips_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, [60.0, 40.0, 15.0], [0.0; 3])?;
    let inner = block(&mut shapes, [52.0, 32.0, 15.0], [4.0, 4.0, 3.0])?;
    let tray = body::cut(&shapes, &whole, &[&inner])?;
    let parts = topology(&shapes, &tray)?;
    let level = |height: f64| move |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - height).abs() < 1e-6);
    let (rim, below) = (face_at(&shapes, &parts, level(15.0)), face_at(&shapes, &parts, level(0.0)));
    let good = Lip { outside: true, edges: None, width: 1.5, height: 2.0, draft: 0.0 };
    lip(&mut shapes, &tray, &parts, rim, &good)?;
    let mut with = |face: u32, own: Lip| lip(&mut shapes, &tray, &parts, face, &own);
    says(with(rim, Lip { width: 5.0, ..good.clone() }), Fault::Refused, "not wider than 5 mm");
    says(with(rim, Lip { outside: false, width: 4.5, ..good.clone() }), Fault::Refused, "not wider than 4.5 mm");
    says(with(rim, Lip { width: 0.0, ..good.clone() }), Fault::Refused, "width of a lip");
    says(with(rim, Lip { height: -1.0, ..good.clone() }), Fault::Refused, "height of a lip");
    says(with(rim, Lip { draft: 0.8, ..good.clone() }), Fault::Refused, "nothing is left of it");
    says(with(below, Lip { outside: false, ..good.clone() }), Fault::Refused, "no opening");
    says(with(99, good.clone()), Fault::Argument, "no face 99");
    let own = parts.faces[rim as usize].loops.iter().find(|ring| ring.outer).expect("a rim has a border").edges[0].0;
    let one = Lip { edges: Some(vec![own]), ..good.clone() };
    says(with(rim, Lip { draft: 0.1, ..one.clone() }), Fault::Missing, "single edges with a draft");
    says(with(rim, Lip { outside: false, ..one }), Fault::Refused, "does not belong to the border");
    says(groove(&mut shapes, &tray, &parts, rim, &good, [-0.1, 0.0]), Fault::Refused, "room beside a lip");
    let bar = upright(&mut shapes, 10.0, 0.0, 20.0, [0.0; 2])?;
    let parts = topology(&shapes, &bar)?;
    let side = face_at(&shapes, &parts, |s| matches!(s, Surface::Cylinder { .. }));
    says(lip(&mut shapes, &bar, &parts, side, &good), Fault::Refused, "flat rim");
    Ok(())
}

#[test]
fn a_lip_fits_into_its_groove() -> Result<()> {
    // Two halves of one box: the lower one gets the lip, the upper one the groove, with room on the free sides.
    let mut shapes = Shapes::default();
    let half = |shapes: &mut Shapes, low: f64, hollow: f64| -> Result<Body> {
        let whole = block(shapes, [60.0, 40.0, 15.0], [0.0, 0.0, low])?;
        let inner = block(shapes, [52.0, 32.0, 12.0], [4.0, 4.0, hollow])?;
        body::cut(shapes, &whole, &[&inner])
    };
    let (lower, upper) = (half(&mut shapes, 0.0, 3.0)?, half(&mut shapes, 15.0, 15.0)?);
    let rim = |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - 15.0).abs() < 1e-6);
    for (outside, draft) in [(true, 0.0), (false, 0.0), (true, 0.1), (false, 0.1)] {
        let own = Lip { outside, edges: None, width: 2.0, height: 3.0, draft };
        let parts = topology(&shapes, &lower)?;
        let face = face_at(&shapes, &parts, rim);
        let with_lip = lip(&mut shapes, &lower, &parts, face, &own)?;
        let parts = topology(&shapes, &upper)?;
        let face = face_at(&shapes, &parts, rim);
        for room in [[0.0, 0.0], [0.1, 0.2]] {
            let with_groove = groove(&mut shapes, &upper, &parts, face, &own, room)?;
            assert!(body::intersect(&shapes, &with_lip, &with_groove)?.mesh.triangles.is_empty(), "{own:?} {room:?}");
            let sum = volume(&shapes, &with_lip) + volume(&shapes, &with_groove);
            let both = volume(&shapes, &lower) + volume(&shapes, &upper);
            if room == [0.0, 0.0] { near(sum, both) } else { assert!(sum < both - 1.0) }
        }
    }
    Ok(())
}

#[test]
fn rests_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [60.0, 40.0, 10.0], [0.0; 3])?;
    let mut with = |x: f64, z: f64, wall: Option<f64>| {
        let borders = [polygon(&[[x, 10.0], [x + 30.0, 10.0], [x + 30.0, 25.0], [x, 25.0]])];
        let place = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        rest(&mut shapes, &plate, &Rest { place, borders: &borders, wall })
    };
    with(10.0, 14.0, None)?;
    says(with(40.0, 14.0, None), Fault::Refused, "does not meet the body");
    says(with(40.0, 14.0, Some(2.0)), Fault::Refused, "reaches beyond the body");
    says(with(10.0, 10.0, None), Fault::Refused, "changes nothing");
    says(with(10.0, 14.0, Some(8.0)), Fault::Refused, "no room inside");
    says(with(10.0, 14.0, Some(0.0)), Fault::Refused, "wall of a rest");
    Ok(())
}

/// A closed box of 60 x 40 x 30 with walls of 3 mm: the wall across stays whole.
#[test]
fn rests_on_a_closed_housing() -> Result<()> {
    let mut shapes = Shapes::default();
    let whole = block(&mut shapes, [60.0, 40.0, 30.0], [0.0; 3])?;
    let hollow = block(&mut shapes, [54.0, 34.0, 24.0], [3.0; 3])?;
    let housing = body::cut(&shapes, &whole, &[&hollow])?;
    let start = 72_000.0 - 54.0 * 34.0 * 24.0;
    let borders = [polygon(&[[15.0, 10.0], [45.0, 10.0], [45.0, 30.0], [15.0, 30.0]])];
    let mut with = |body: &Body, z: f64| {
        let place = Frame { origin: Vec3::Z * z, ..Frame::WORLD };
        rest(&mut shapes, body, &Rest { place, borders: &borders, wall: Some(3.0) })
    };
    // The plate has 30 x 20, the opening inside of its walls 24 x 14, and the ring around it 36 x 26.
    let above = with(&housing, 37.0)?;
    let sunk = with(&housing, 24.0)?;
    let level = with(&housing, 30.0)?;
    near(volume(&shapes, &above), start + 3.0 * 600.0 + 4.0 * (600.0 - 336.0) - 3.0 * 336.0);
    near(volume(&shapes, &sunk), start + 6.0 * (936.0 - 600.0));
    near(volume(&shapes, &level), start);
    let post = upright(&mut shapes, 4.0, 2.0, 28.0, [30.0, 20.0])?;
    let stiff = join(&shapes, &[&housing, &post])?;
    let place = Frame { origin: Vec3::Z * 37.0, ..Frame::WORLD };
    let result = rest(&mut shapes, &stiff, &Rest { place, borders: &borders, wall: Some(3.0) });
    says(result, Fault::Refused, "joins the wall of the housing to the one across");
    Ok(())
}

#[test]
fn grilles_that_are_refused() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, [60.0, 40.0, 3.0], [0.0; 3])?;
    let place = Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD };
    let grid = Grid { start: Vec3::new(30.0, 20.0, 0.0), step: [6.0, 6.0], shifted: false, turn: 0.0 };
    let good = Grille { opening: Opening::Round(4.0), grid, margin: 2.0, depth: None };
    let field = |x: f64, y: f64| [polygon(&[[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]])];
    let mut with = |own: Grille| grille(&mut shapes, &plate, &place, &field(60.0, 40.0), &own);
    with(good)?;
    says(with(Grille { opening: Opening::Round(6.5), ..good }), Fault::Refused, "overlap");
    says(with(Grille { margin: 19.0, ..good }), Fault::Refused, "no opening of the grille fits");
    says(with(Grille { grid: Grid { step: [0.01, 6.0], ..grid }, ..good }), Fault::Refused, "about");
    says(with(Grille { grid: Grid { step: [0.0, 6.0], ..grid }, ..good }), Fault::Refused, "step of a grille");
    let round = Opening::Slot { length: 3.0, width: 3.0 };
    says(with(Grille { opening: round, ..good }), Fault::Refused, "longer than wide");
    says(with(Grille { depth: Some(-1.0), ..good }), Fault::Refused, "depth of a grille");
    // An outline with a hole: no opening may touch the hole either. 9 rows and columns of 6 mm have one place in it.
    let mut ring = field(60.0, 60.0).to_vec();
    ring.push(vec![(0, Segment { start: TAU, end: 0.0, ..arc(30.0, 30.0, 3.0, 0.0, TAU) })]);
    let middle = Grid { start: Vec3::new(30.0, 30.0, 0.0), ..grid };
    let found = openings(&ring, &Grille { grid: middle, margin: 0.5, ..good })?;
    assert_eq!(found.len(), 9 * 9 - 1);
    Ok(())
}
