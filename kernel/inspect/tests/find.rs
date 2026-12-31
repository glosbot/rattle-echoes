// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Features found on bodies whose sizes are known by hand.

use body::{Body, Shapes, cut, join, topology};
use feature::hole::{Depth, Hole as Drill, Mouth, hole};
use feature::{Axis, Bevel, BevelSize, End, Extrude, Radius, Rounding, chamfer, cone, cuboid};
use feature::{extrude, fillet, sphere};
use geom::{Curve, Frame, Segment};
use inspect::{Bottom, Features, HoleKind, Pattern, Step, Subject, aligned, hole_groups};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const NEAR: f64 = 1e-6;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < NEAR
}

fn block(shapes: &mut Shapes, low: Vec3, size: Vec3) -> Result<Body> {
    cuboid(shapes, &Frame { origin: low + size / 2.0, ..Frame::WORLD }, size)
}

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius })
}

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    let (a, b) = (Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0));
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way.unit().unwrap() }, start: 0.0, end: way.length() }
}

fn arc(centre: (f64, f64), radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre.0, centre.1, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

/// The outline pushed up from `low` to `high`.
fn prism(shapes: &mut Shapes, parts: Vec<Segment>, low: f64, high: f64) -> Result<Body> {
    let border: Vec<(u32, Segment)> = (0..).zip(parts).collect();
    let borders = [border];
    extrude(
        shapes,
        &Extrude { place: Frame::WORLD, borders: &borders, start: low, end: high, taper: [0.0; 2], solid: true },
    )
}

fn polygon(shapes: &mut Shapes, corners: &[(f64, f64)], low: f64, high: f64) -> Result<Body> {
    let n = corners.len();
    let parts = (0..n).map(|i| line(corners[i], corners[(i + 1) % n])).collect();
    prism(shapes, parts, low, high)
}

fn features(shapes: &Shapes, body: &Body) -> Result<Features> {
    let faces = topology(shapes, body)?;
    let subject = Subject::new(shapes, body, &faces)?;
    subject.features(Vec3::Z, f64::INFINITY)
}

fn down(x: f64, y: f64, top: f64) -> Axis {
    Axis { origin: Vec3::new(x, y, top), direction: -Vec3::Z }
}

/// A plate 60 x 40 x 10 from the origin, with these holes drilled from the top.
fn drilled(shapes: &mut Shapes, places: &[(f64, f64)], drill: &Drill) -> Result<Body> {
    let plate = block(shapes, Vec3::ZERO, Vec3::new(60.0, 40.0, 10.0))?;
    let faces = topology(shapes, &plate)?;
    let places: Vec<Axis> = places.iter().map(|&(x, y)| down(x, y, 10.0)).collect();
    hole(shapes, &plate, &faces, &places, drill)
}

#[test]
fn a_plain_cube_has_no_feature() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(10.0, 10.0, 10.0))?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty() && f.bosses.is_empty() && f.roundings.is_empty(), "{f:?}");
    assert!(f.bevels.is_empty() && f.pockets.is_empty() && f.ribs.is_empty(), "{f:?}");
    assert_eq!(f.plain, [0, 1, 2, 3, 4, 5]);
    Ok(())
}

#[test]
fn a_through_hole() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &Drill::new(8.0, Depth::Through))?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 1);
    let h = &f.holes[0];
    assert!(h.through && h.bottom == Bottom::None && h.kind == HoleKind::Simple, "{h:?}");
    assert!(near(h.diameter, 8.0) && near(h.depth, 10.0), "{h:?}");
    // Of two equal ends the higher one is the mouth.
    assert!((h.axis.origin - Vec3::new(20.0, 15.0, 10.0)).length() < NEAR && h.axis.direction.z < -0.999, "{h:?}");
    assert!(f.pockets.is_empty() && f.bosses.is_empty() && f.roundings.is_empty(), "{f:?}");
    Ok(())
}

#[test]
fn a_blind_hole_with_a_flat_floor_and_one_with_a_drill_point() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &Drill::new(6.0, Depth::Shoulder(7.0)))?;
    let f = features(&shapes, &body)?;
    let h = &f.holes[0];
    assert!(!h.through && h.bottom == Bottom::Flat && near(h.depth, 7.0) && near(h.diameter, 6.0), "{h:?}");
    assert_eq!(h.faces.len(), 2);
    assert!(f.pockets.is_empty(), "a hole is not reported twice: {f:?}");
    let tip = 118f64.to_radians();
    let drill = Drill { tip: Some(tip), ..Drill::new(6.0, Depth::Shoulder(7.0)) };
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &drill)?;
    let h = &features(&shapes, &body)?.holes[0];
    let point = 3.0 / (tip / 2.0).tan();
    assert!(matches!(h.bottom, Bottom::Tip(a) if (a - tip).abs() < 1e-9), "{h:?}");
    assert!(near(h.depth, 7.0 + point) && h.kind == HoleKind::Simple, "{h:?}");
    assert!(
        matches!(h.steps[..], [Step::Cylinder { depth, .. }, Step::Cone { to, .. }]
        if near(depth, 7.0) && near(to, 0.0)),
        "{h:?}"
    );
    Ok(())
}

#[test]
fn a_counterbore() -> Result<()> {
    let mut shapes = Shapes::default();
    let drill = Drill { mouth: Mouth::Bore { diameter: 10.0, depth: 4.0 }, ..Drill::new(5.0, Depth::Through) };
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &drill)?;
    let h = &features(&shapes, &body)?.holes[0];
    assert!(h.through && h.kind == HoleKind::Counterbore, "{h:?}");
    assert!(near(h.mouth_diameter, 10.0) && near(h.mouth_depth, 4.0) && near(h.diameter, 5.0), "{h:?}");
    assert!(
        matches!(h.steps[..], [Step::Cylinder { .. }, Step::Ring { outer, inner }, Step::Cylinder { depth, .. }]
        if near(outer, 10.0) && near(inner, 5.0) && near(depth, 6.0)),
        "{h:?}"
    );
    assert_eq!(h.faces.len(), 3);
    Ok(())
}

#[test]
fn a_countersink_of_90_degrees_is_a_bevel_too() -> Result<()> {
    let mut shapes = Shapes::default();
    let mouth = Mouth::Sink { diameter: 10.0, angle: FRAC_PI_2, recess: 0.0 };
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &Drill { mouth, ..Drill::new(6.0, Depth::Through) })?;
    let f = features(&shapes, &body)?;
    let h = &f.holes[0];
    assert!(h.kind == HoleKind::Countersink && h.through, "{h:?}");
    assert!(near(h.mouth_diameter, 10.0) && near(h.mouth_depth, 2.0), "{h:?}");
    assert!(h.mouth_angle.is_some_and(|a| near(a, FRAC_PI_2)), "{h:?}");
    assert_eq!(f.bevels.len(), 1, "{f:?}");
    let b = &f.bevels[0];
    assert!(near(b.width, 2.0 * 2f64.sqrt()) && near(b.angle, PI / 4.0) && near(b.setbacks[0], 2.0), "{b:?}");
    Ok(())
}

#[test]
fn a_tapered_hole_and_a_stepped_one() -> Result<()> {
    let mut shapes = Shapes::default();
    let drill = Drill { taper: 0.1, ..Drill::new(8.0, Depth::Shoulder(6.0)) };
    let body = drilled(&mut shapes, &[(20.0, 15.0)], &drill)?;
    let h = &features(&shapes, &body)?.holes[0];
    let narrow = 8.0 - 2.0 * 6.0 * 0.1f64.tan();
    assert!(h.kind == HoleKind::Tapered && near(h.diameter, narrow) && near(h.mouth_diameter, 8.0), "{h:?}");
    // Three cylinders, 12, 8 and 4 mm across.
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 30.0, 12.0))?;
    let tools = [(6.0, 9.0), (4.0, 5.0), (2.0, -1.0)]
        .map(|(r, low)| rod(&mut shapes, Vec3::new(15.0, 15.0, low), Vec3::new(15.0, 15.0, 13.0), r));
    let tools: Vec<Body> = tools.into_iter().collect::<Result<_>>()?;
    let body = cut(&shapes, &plate, &tools.iter().collect::<Vec<_>>())?;
    let h = &features(&shapes, &body)?.holes[0];
    assert!(h.kind == HoleKind::Stepped && h.through && h.steps.len() == 5, "{h:?}");
    assert!(near(h.mouth_diameter, 12.0) && near(h.diameter, 4.0) && near(h.depth, 12.0), "{h:?}");
    Ok(())
}

#[test]
fn a_ball_ended_hole() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 30.0, 12.0))?;
    let bar = rod(&mut shapes, Vec3::new(15.0, 15.0, 6.0), Vec3::new(15.0, 15.0, 13.0), 3.0)?;
    let end = sphere(&mut shapes, Vec3::new(15.0, 15.0, 6.0), 3.0)?;
    let tool = join(&shapes, &[&bar, &end])?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let f = features(&shapes, &body)?;
    let h = &f.holes[0];
    assert!(h.bottom == Bottom::Ball && !h.through && near(h.depth, 9.0), "{h:?}");
    assert!(
        matches!(h.steps[..], [Step::Cylinder { .. }, Step::Ball { diameter, depth }]
        if near(diameter, 6.0) && near(depth, 3.0)),
        "{h:?}"
    );
    assert!(f.roundings.is_empty(), "{f:?}");
    Ok(())
}

#[test]
fn a_hole_tangent_to_an_edge_and_one_that_breaks_out() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = drilled(&mut shapes, &[(5.0, 20.0)], &Drill::new(10.0, Depth::Through))?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 1);
    assert!(near(f.holes[0].diameter, 10.0), "{f:?}");
    // Three quarters of the wall are left: still a hole.
    let body = drilled(&mut shapes, &[(3.5, 20.0)], &Drill::new(10.0, Depth::Through))?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 1, "{f:?}");
    // Less than half: none.
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 30.0, 10.0))?;
    let bar = rod(&mut shapes, Vec3::new(-2.0, 15.0, -1.0), Vec3::new(-2.0, 15.0, 11.0), 5.0)?;
    let body = cut(&shapes, &plate, &[&bar])?;
    assert!(features(&shapes, &body)?.holes.is_empty());
    Ok(())
}

#[test]
fn a_hole_through_a_slanted_face() -> Result<()> {
    let mut shapes = Shapes::default();
    // Height 10 at x = 0 and 30 at x = 40: at x = 20 it is 20 high.
    let side = [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 10.0)];
    let wedge = polygon(&mut shapes, &side, 0.0, 20.0)?;
    let tool = rod(&mut shapes, Vec3::new(20.0, -1.0, 10.0), Vec3::new(20.0, 40.0, 10.0), 3.0)?;
    let body = cut(&shapes, &wedge, &[&tool])?;
    let h = &features(&shapes, &body)?.holes[0];
    assert!(h.through && near(h.depth, 20.0) && near(h.diameter, 6.0), "{h:?}");
    assert!((h.axis.origin - Vec3::new(20.0, 20.0, 10.0)).length() < NEAR, "{h:?}");
    Ok(())
}

#[test]
fn a_blind_hole_that_ends_in_a_cross_hole_opens_into_it() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 20.0))?;
    let across = rod(&mut shapes, Vec3::new(-1.0, 15.0, 10.0), Vec3::new(41.0, 15.0, 10.0), 4.0)?;
    let top = rod(&mut shapes, Vec3::new(20.0, 15.0, 10.0), Vec3::new(20.0, 15.0, 21.0), 2.0)?;
    let body = cut(&shapes, &plate, &[&across, &top])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 2, "{f:?}");
    let small = f.holes.iter().find(|h| near(h.diameter, 4.0)).unwrap();
    // The axis meets the wall of the wide hole 4 mm above its axis. It opens into that hole, not to the outside.
    assert!(!small.through && small.bottom == Bottom::Hollow && near(small.depth, 6.0), "{small:?}");
    let wide = f.holes.iter().find(|h| near(h.diameter, 8.0)).unwrap();
    assert!(wide.through && near(wide.depth, 40.0), "{wide:?}");
    Ok(())
}

#[test]
fn crossing_holes_of_one_size_stay_two() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(-20.0, -20.0, -10.0), Vec3::new(40.0, 40.0, 20.0))?;
    let x = rod(&mut shapes, Vec3::new(-21.0, 0.0, 0.0), Vec3::new(21.0, 0.0, 0.0), 4.0)?;
    let y = rod(&mut shapes, Vec3::new(0.0, -21.0, 0.0), Vec3::new(0.0, 21.0, 0.0), 4.0)?;
    let body = cut(&shapes, &plate, &[&x, &y])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 2, "{f:?}");
    assert!(f.holes.iter().all(|h| h.through && near(h.depth, 40.0)), "{f:?}");
    Ok(())
}

#[test]
fn a_wide_bore_across_a_narrow_hole_leaves_it_one() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(-15.0, -15.0, 0.0), Vec3::new(30.0, 30.0, 30.0))?;
    let narrow = rod(&mut shapes, Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 0.0, 31.0), 3.0)?;
    let wide = rod(&mut shapes, Vec3::new(-16.0, 0.0, 15.0), Vec3::new(16.0, 0.0, 15.0), 5.0)?;
    let body = cut(&shapes, &plate, &[&narrow, &wide])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 2, "{f:?}");
    let narrow = f.holes.iter().find(|h| near(h.diameter, 6.0)).unwrap();
    assert!(narrow.through && near(narrow.depth, 30.0), "{narrow:?}");
    Ok(())
}

#[test]
fn two_lugs_are_two_aligned_holes() -> Result<()> {
    let mut shapes = Shapes::default();
    // A fork: a block with a slot from the top, and one pin hole through both arms.
    let fork = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 20.0, 30.0))?;
    let slot = block(&mut shapes, Vec3::new(10.0, -1.0, 10.0), Vec3::new(10.0, 22.0, 21.0))?;
    let pin = rod(&mut shapes, Vec3::new(-1.0, 10.0, 20.0), Vec3::new(31.0, 10.0, 20.0), 4.0)?;
    let body = cut(&shapes, &fork, &[&slot, &pin])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 2, "{f:?}");
    assert!(f.holes.iter().all(|h| h.through && near(h.depth, 10.0) && near(h.diameter, 8.0)), "{f:?}");
    assert_eq!(aligned(&f.holes), [vec![0, 1]]);
    Ok(())
}

#[test]
fn a_hole_of_two_half_walls_is_one() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(-15.0, -15.0, 0.0), Vec3::new(30.0, 30.0, 10.0))?;
    // Two half cylinders from different frames: the wall is cut into two faces.
    let half = |shapes: &mut Shapes, from: f64| -> Result<Body> {
        let ends = [(4.0, 0.0), (-4.0, 0.0)];
        let (a, b) = if from == 0.0 { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        prism(shapes, vec![arc((0.0, 0.0), 4.0, from, from + PI), line(b, a)], -1.0, 11.0)
    };
    let one = half(&mut shapes, 0.0)?;
    let two = half(&mut shapes, PI)?;
    let body = cut(&shapes, &plate, &[&one, &two])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 1, "{f:?}");
    assert!(near(f.holes[0].diameter, 8.0) && near(f.holes[0].depth, 10.0), "{f:?}");
    Ok(())
}

#[test]
fn a_slot_with_round_ends_is_a_pocket_and_no_hole() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(50.0, 30.0, 10.0))?;
    let outline = vec![
        line((15.0, 11.0), (35.0, 11.0)),
        arc((35.0, 15.0), 4.0, -FRAC_PI_2, FRAC_PI_2),
        line((35.0, 19.0), (15.0, 19.0)),
        arc((15.0, 15.0), 4.0, FRAC_PI_2, 3.0 * FRAC_PI_2),
    ];
    let tool = prism(&mut shapes, outline, 6.0, 11.0)?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty(), "{f:?}");
    assert_eq!(f.pockets.len(), 1, "{f:?}");
    let p = &f.pockets[0];
    assert!(!p.through && !p.open && near(p.depth, 4.0) && p.walls.len() == 4, "{p:?}");
    assert!(near(p.area, 160.0 + PI * 16.0), "{p:?}");
    assert!(p.corner.is_some_and(|c| near(c, 4.0)), "{p:?}");
    // The two ends are full roundings of the slot's walls.
    assert_eq!(f.roundings.len(), 2, "{f:?}");
    assert!(f.roundings.iter().all(|r| !r.convex && near(r.radius, 4.0) && near(r.length, 4.0)), "{f:?}");
    Ok(())
}

#[test]
fn a_rounded_box_is_one_chain_of_edges_and_corners() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 20.0, 10.0))?;
    let faces = topology(&shapes, &body)?;
    let edges = (0..faces.edges.len() as u32).collect();
    let all = Rounding { edges, radius: Radius::Constant(2.0), smooth: false };
    let body = fillet(&mut shapes, &body, &faces, &[all], true)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.roundings.len(), 1, "{f:?}");
    let r = &f.roundings[0];
    assert!(r.convex && near(r.radius, 2.0) && near(r.largest, 2.0) && r.faces.len() == 20, "{r:?}");
    assert_eq!(r.between.len(), 6);
    // Four edges of each direction, shortened by two radii at both ends.
    assert!(near(r.length, 4.0 * (26.0 + 16.0 + 6.0)), "{r:?}");
    assert!(f.holes.is_empty() && f.bosses.is_empty() && f.bevels.is_empty() && f.ribs.is_empty(), "{f:?}");
    assert_eq!(f.plain.len(), 6);
    Ok(())
}

#[test]
fn a_rounding_with_a_changing_radius() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 20.0, 10.0))?;
    let faces = topology(&shapes, &body)?;
    // The upright edge at x = 30 and y = 20.
    let upright = |e: &body::Edge| {
        let (a, b) = (e.curve.start_point(), e.curve.end_point());
        near(a.x, 30.0) && near(b.x, 30.0) && near(a.y, 20.0) && near(b.y, 20.0)
    };
    let edge = (0..).zip(&faces.edges).find(|(_, e)| upright(e)).unwrap().0;
    let radius = Radius::Along(vec![(0.0, 2.0), (1.0, 4.0)]);
    let body = fillet(&mut shapes, &body, &faces, &[Rounding { edges: vec![edge], radius, smooth: false }], true)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.roundings.len(), 1, "{f:?}");
    let r = &f.roundings[0];
    assert!((r.radius - 2.0).abs() < 1e-6 && (r.largest - 4.0).abs() < 1e-6 && r.convex, "{r:?}");
    Ok(())
}

#[test]
fn a_hollow_rounding_and_a_full_round() -> Result<()> {
    let mut shapes = Shapes::default();
    // An L of two arms with the inner corner rounded by 3, and the end of one arm rounded all over.
    let outline = vec![
        line((0.0, 0.0), (40.0, 0.0)),
        arc((40.0, 5.0), 5.0, -FRAC_PI_2, FRAC_PI_2),
        line((40.0, 10.0), (13.0, 10.0)),
        arc((13.0, 13.0), 3.0, 3.0 * FRAC_PI_2, PI),
        line((10.0, 13.0), (10.0, 30.0)),
        line((10.0, 30.0), (0.0, 30.0)),
        line((0.0, 30.0), (0.0, 0.0)),
    ];
    let mut outline = outline;
    outline[3] = Segment { start: 3.0 * FRAC_PI_2, end: PI, ..outline[3].clone() };
    let body = prism(&mut shapes, outline, 0.0, 5.0)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.roundings.len(), 2, "{f:?}");
    let full = f.roundings.iter().find(|r| r.convex).unwrap();
    assert!(near(full.radius, 5.0) && near(full.length, 5.0) && full.between.len() == 2, "{full:?}");
    let inner = f.roundings.iter().find(|r| !r.convex).unwrap();
    assert!(near(inner.radius, 3.0), "{inner:?}");
    Ok(())
}

/// A plate with a pin of 8 mm and 12 mm height, with a hole of 4 mm in it.
fn pinned(shapes: &mut Shapes, bore: bool) -> Result<Body> {
    let plate = block(shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 5.0))?;
    let pin = rod(shapes, Vec3::new(20.0, 15.0, 4.0), Vec3::new(20.0, 15.0, 17.0), 4.0)?;
    let body = join(shapes, &[&plate, &pin])?;
    if !bore {
        return Ok(body);
    }
    let drill = rod(shapes, Vec3::new(20.0, 15.0, 9.0), Vec3::new(20.0, 15.0, 18.0), 2.0)?;
    cut(shapes, &body, &[&drill])
}

#[test]
fn a_boss_with_a_hole() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = pinned(&mut shapes, true)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bosses.len(), 1, "{f:?}");
    let b = &f.bosses[0];
    assert!(near(b.diameter, 8.0) && near(b.height, 12.0) && b.hole == Some(0), "{b:?}");
    assert!((b.axis.origin - Vec3::new(20.0, 15.0, 5.0)).length() < NEAR && b.axis.direction.z > 0.999, "{b:?}");
    assert_eq!(f.holes.len(), 1);
    let h = &f.holes[0];
    assert!(near(h.diameter, 4.0) && near(h.depth, 8.0) && h.bottom == Bottom::Flat, "{h:?}");
    assert!(f.pockets.is_empty() && f.ribs.is_empty(), "{f:?}");
    Ok(())
}

#[test]
fn a_boss_with_a_rounded_foot_is_as_high_as_from_the_plate() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = pinned(&mut shapes, false)?;
    let faces = topology(&shapes, &body)?;
    let circle = |e: &body::Edge| {
        matches!(e.curve.curve, Curve::Circle { radius, .. } if near(radius, 4.0)) && near(e.curve.start_point().z, 5.0)
    };
    let edges = (0..).zip(&faces.edges).filter(|(_, e)| circle(e)).map(|(i, _)| i).collect();
    let foot = Rounding { edges, radius: Radius::Constant(1.5), smooth: false };
    let body = fillet(&mut shapes, &body, &faces, &[foot], true)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bosses.len(), 1, "{f:?}");
    assert!(near(f.bosses[0].height, 12.0) && near(f.bosses[0].diameter, 8.0), "{f:?}");
    assert_eq!(f.roundings.len(), 1, "{f:?}");
    assert!(!f.roundings[0].convex && near(f.roundings[0].radius, 1.5), "{f:?}");
    Ok(())
}

#[test]
fn a_turned_part_with_free_ends_is_no_boss() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = rod(&mut shapes, Vec3::ZERO, Vec3::Z * 20.0, 5.0)?;
    assert!(features(&shapes, &body)?.bosses.is_empty());
    // A stepped shaft: the thin step stands on the thick one, the thick one has both ends free.
    let thick = rod(&mut shapes, Vec3::ZERO, Vec3::Z * 10.0, 5.0)?;
    let thin = rod(&mut shapes, Vec3::Z * 9.0, Vec3::Z * 25.0, 3.0)?;
    let body = join(&shapes, &[&thick, &thin])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bosses.len(), 1, "{f:?}");
    assert!(near(f.bosses[0].diameter, 6.0) && near(f.bosses[0].height, 15.0), "{f:?}");
    // A strut between two plates is none.
    let low = block(&mut shapes, Vec3::new(-10.0, -10.0, 0.0), Vec3::new(20.0, 20.0, 3.0))?;
    let high = block(&mut shapes, Vec3::new(-10.0, -10.0, 17.0), Vec3::new(20.0, 20.0, 3.0))?;
    let strut = rod(&mut shapes, Vec3::Z * 2.0, Vec3::Z * 18.0, 3.0)?;
    let body = join(&shapes, &[&low, &high, &strut])?;
    assert!(features(&shapes, &body)?.bosses.is_empty());
    Ok(())
}

#[test]
fn chamfers_and_a_slanted_wall() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 20.0, 10.0))?;
    let faces = topology(&shapes, &body)?;
    let edges = (0..faces.edges.len() as u32).collect();
    let body = chamfer(&mut shapes, &body, &faces, &[Bevel { edges, size: BevelSize::Equal(1.5) }])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bevels.len(), 12, "{f:?}");
    for b in &f.bevels {
        assert!(near(b.width, 1.5 * 2f64.sqrt()) && near(b.angle, PI / 4.0) && b.convex, "{b:?}");
        assert!(near(b.setbacks[0], 1.5) && near(b.setbacks[1], 1.5), "{b:?}");
    }
    // Only those up to the width that is asked for.
    let faces = topology(&shapes, &body)?;
    assert!(Subject::new(&shapes, &body, &faces)?.bevels(2.0)?.is_empty());
    // A wedge's slant is a wall, not a bevel.
    let side = [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 10.0)];
    let wedge = polygon(&mut shapes, &side, 0.0, 20.0)?;
    assert!(features(&shapes, &wedge)?.bevels.is_empty());
    Ok(())
}

#[test]
fn a_bevel_with_unequal_sides() -> Result<()> {
    let mut shapes = Shapes::default();
    // A corner cut off 3 mm along x and 1.5 mm along y.
    let side = [(0.0, 0.0), (30.0, 0.0), (30.0, 18.5), (27.0, 20.0), (0.0, 20.0)];
    let body = polygon(&mut shapes, &side, 0.0, 15.0)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bevels.len(), 1, "{f:?}");
    let b = &f.bevels[0];
    let mut setbacks = b.setbacks;
    setbacks.sort_by(f64::total_cmp);
    assert!(near(b.width, (9.0f64 + 2.25).sqrt()) && near(setbacks[0], 1.5) && near(setbacks[1], 3.0), "{b:?}");
    Ok(())
}

#[test]
fn nested_pockets_and_an_island() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(60.0, 50.0, 20.0))?;
    let outer = block(&mut shapes, Vec3::new(5.0, 5.0, 12.0), Vec3::new(50.0, 40.0, 10.0))?;
    let inner = block(&mut shapes, Vec3::new(10.0, 10.0, 6.0), Vec3::new(20.0, 20.0, 10.0))?;
    let body = cut(&shapes, &plate, &[&outer, &inner])?;
    let island = block(&mut shapes, Vec3::new(40.0, 20.0, 11.0), Vec3::new(8.0, 8.0, 5.0))?;
    let body = join(&shapes, &[&body, &island])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.pockets.len(), 2, "{f:?}");
    let deep = f.pockets.iter().find(|p| near(p.depth, 6.0)).unwrap();
    assert!(near(deep.area, 400.0) && deep.islands == 0 && !deep.open, "{deep:?}");
    assert!(deep.corner == Some(0.0) && deep.walls.len() == 4, "{deep:?}");
    let shallow = f.pockets.iter().find(|p| near(p.depth, 8.0)).unwrap();
    assert!(shallow.islands == 1 && near(shallow.area, 2000.0) && !shallow.open, "{shallow:?}");
    assert_eq!(shallow.walls.len(), 8, "{shallow:?}");
    Ok(())
}

#[test]
fn a_window_and_a_step() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 6.0))?;
    let window = block(&mut shapes, Vec3::new(10.0, 8.0, -1.0), Vec3::new(20.0, 12.0, 8.0))?;
    let body = cut(&shapes, &plate, &[&window])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.pockets.len(), 1, "{f:?}");
    let p = &f.pockets[0];
    assert!(p.through && near(p.depth, 6.0) && near(p.area, 240.0) && p.floors.is_empty(), "{p:?}");
    assert!(p.corner == Some(0.0), "{p:?}");
    // A step: a floor with one wall, open on three sides.
    let step = block(&mut shapes, Vec3::new(25.0, -1.0, 4.0), Vec3::new(20.0, 32.0, 5.0))?;
    let body = cut(&shapes, &plate, &[&step])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.pockets.len(), 1, "{f:?}");
    let p = &f.pockets[0];
    assert!(p.open && !p.through && near(p.depth, 2.0) && near(p.area, 450.0) && p.corner.is_none(), "{p:?}");
    Ok(())
}

#[test]
fn a_pocket_with_rounded_corners_says_which_cutter_fits() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 10.0))?;
    // 20 x 12 with corners of 3.
    let outline = vec![
        line((13.0, 9.0), (27.0, 9.0)),
        arc((27.0, 12.0), 3.0, -FRAC_PI_2, 0.0),
        line((30.0, 12.0), (30.0, 18.0)),
        arc((27.0, 18.0), 3.0, 0.0, FRAC_PI_2),
        line((27.0, 21.0), (13.0, 21.0)),
        arc((13.0, 18.0), 3.0, FRAC_PI_2, PI),
        line((10.0, 18.0), (10.0, 12.0)),
        arc((13.0, 12.0), 3.0, PI, 3.0 * FRAC_PI_2),
    ];
    let tool = prism(&mut shapes, outline, 4.0, 11.0)?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty(), "{f:?}");
    let p = &f.pockets[0];
    assert!(p.corner.is_some_and(|c| near(c, 3.0)) && near(p.depth, 6.0) && p.walls.len() == 8, "{p:?}");
    assert!(near(p.area, 240.0 - (4.0 - PI) * 9.0), "{p:?}");
    Ok(())
}

#[test]
fn a_rib_on_a_plate() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(50.0, 30.0, 4.0))?;
    let rib = block(&mut shapes, Vec3::new(10.0, 14.0, 3.0), Vec3::new(30.0, 2.0, 11.0))?;
    let body = join(&shapes, &[&plate, &rib])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.ribs.len(), 1, "{f:?}");
    let r = &f.ribs[0];
    assert!(near(r.thickness, 2.0) && near(r.height, 10.0) && near(r.length, 30.0), "{r:?}");
    assert!(f.pockets.is_empty() && f.bosses.is_empty(), "{f:?}");
    // Across the whole plate, the two halves of its top are no pockets.
    let rib = block(&mut shapes, Vec3::new(0.0, 14.0, 3.0), Vec3::new(50.0, 2.0, 11.0))?;
    let body = join(&shapes, &[&plate, &rib])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.ribs.len(), 1, "{f:?}");
    assert!(f.pockets.is_empty(), "{f:?}");
    // A thick block is no rib.
    let thick = block(&mut shapes, Vec3::new(10.0, 10.0, 3.0), Vec3::new(20.0, 12.0, 9.0))?;
    let body = join(&shapes, &[&plate, &thick])?;
    assert!(features(&shapes, &body)?.ribs.is_empty());
    Ok(())
}

#[test]
fn groups_of_equal_holes_and_their_patterns() -> Result<()> {
    let mut shapes = Shapes::default();
    let grid: Vec<(f64, f64)> = [10.0, 20.0, 30.0].iter().flat_map(|&x| [(x, 10.0), (x, 25.0)]).collect();
    let body = drilled(&mut shapes, &grid, &Drill::new(4.0, Depth::Through))?;
    let holes = features(&shapes, &body)?.holes;
    let groups = hole_groups(&holes);
    assert_eq!((groups.len(), groups[0].holes.len()), (1, 6));
    let Some(Pattern::Grid { counts, first, second, .. }) = groups[0].pattern else { panic!("{groups:?}") };
    let mut sizes = [(counts[0], first.length()), (counts[1], second.length())];
    sizes.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(sizes[0].0 == 2 && near(sizes[0].1, 15.0) && sizes[1].0 == 3 && near(sizes[1].1, 10.0), "{sizes:?}");
    // A row of four and one odd hole.
    let row: Vec<(f64, f64)> = [8.0, 20.0, 32.0, 44.0].iter().map(|&x| (x, 30.0)).collect();
    let body = drilled(&mut shapes, &row, &Drill::new(4.0, Depth::Through))?;
    let faces = topology(&shapes, &body)?;
    let body = hole(&mut shapes, &body, &faces, &[down(10.0, 10.0, 10.0)], &Drill::new(6.0, Depth::Through))?;
    let holes = features(&shapes, &body)?.holes;
    let groups = hole_groups(&holes);
    assert_eq!(groups.len(), 2, "{groups:?}");
    let row = groups.iter().find(|g| g.holes.len() == 4).unwrap();
    assert!(matches!(row.pattern, Some(Pattern::Row { step, count: 4, .. }) if near(step.length(), 12.0)), "{row:?}");
    // Five on a circle of radius 12.
    let circle: Vec<(f64, f64)> = (0..5)
        .map(|i| (30.0 + 12.0 * (TAU * f64::from(i) / 5.0).cos(), 20.0 + 12.0 * (TAU * f64::from(i) / 5.0).sin()))
        .collect();
    let body = drilled(&mut shapes, &circle, &Drill::new(4.0, Depth::Through))?;
    let groups = hole_groups(&features(&shapes, &body)?.holes);
    let Some(Pattern::Circle { centre, radius, count, even }) = groups[0].pattern else { panic!("{groups:?}") };
    assert!(even && count == 5 && near(radius, 12.0) && (centre - Vec3::new(30.0, 20.0, 10.0)).length() < NEAR);
    Ok(())
}

/// The sizes of all features, for bodies that are the same but for place, size and hand.
fn sizes(shapes: &Shapes, body: &Body, scale: f64) -> Result<Vec<f64>> {
    let faces = topology(shapes, body)?;
    let f = Subject::new(shapes, body, &faces)?.features(Vec3::Z, f64::INFINITY)?;
    let mut all = vec![
        f.holes.len() as f64,
        f.bosses.len() as f64,
        f.roundings.len() as f64,
        f.bevels.len() as f64,
        f.ribs.len() as f64,
    ];
    let mut part = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        all.extend(v);
    };
    part(f.holes.iter().flat_map(|h| [h.diameter / scale, h.depth / scale, h.mouth_diameter / scale]).collect());
    part(f.bosses.iter().flat_map(|b| [b.diameter / scale, b.height / scale]).collect());
    part(f.roundings.iter().flat_map(|r| [r.radius / scale, r.length / scale]).collect());
    part(f.bevels.iter().map(|b| b.width / scale).collect());
    part(f.ribs.iter().flat_map(|r| [r.thickness / scale, r.height / scale, r.length / scale]).collect());
    Ok(all)
}

/// A plate with a counterbored hole, a pin with a hole, a rib and a slot end rounded.
fn part(shapes: &mut Shapes, scale: f64) -> Result<Body> {
    let v = |x: f64, y: f64, z: f64| Vec3::new(x, y, z) * scale;
    let plate = block(shapes, Vec3::ZERO, v(60.0, 40.0, 8.0))?;
    let pin = rod(shapes, v(12.0, 20.0, 7.0), v(12.0, 20.0, 18.0), 5.0 * scale)?;
    let rib = block(shapes, v(25.0, 30.0, 7.0), v(30.0, 2.0, 8.0))?;
    let body = join(shapes, &[&plate, &pin, &rib])?;
    let bore = rod(shapes, v(12.0, 20.0, 10.0), v(12.0, 20.0, 19.0), 2.0 * scale)?;
    let small = rod(shapes, v(45.0, 15.0, -1.0), v(45.0, 15.0, 9.0), 3.0 * scale)?;
    let wide = rod(shapes, v(45.0, 15.0, 5.0), v(45.0, 15.0, 9.0), 5.0 * scale)?;
    cut(shapes, &body, &[&bore, &small, &wide])
}

fn close(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-6 * (1.0 + x.abs()))
}

#[test]
fn place_size_and_hand_do_not_matter() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = part(&mut shapes, 1.0)?;
    let first = sizes(&shapes, &body, 1.0)?;
    assert_eq!(&first[..5], [2.0, 1.0, 0.0, 0.0, 1.0], "{first:?}");
    for scale in [0.05, 40.0] {
        let body = part(&mut shapes, scale)?;
        let found = sizes(&shapes, &body, scale)?;
        assert!(close(&found, &first), "scale {scale}: {found:?} {first:?}");
    }
    let turned =
        feature::turn(&Axis { origin: Vec3::new(3.0, 1.0, 2.0), direction: Vec3::new(1.0, 2.0, 2.0) / 3.0 }, 1.1)?;
    let far = num::Matrix { origin: Vec3::new(1e5, -1e5, 1e5), ..num::Matrix::IDENTITY };
    let mirrored = feature::mirror(&Frame::WORLD)?;
    for matrix in [turned, far, mirrored] {
        let moved = feature::moved(&mut shapes, &body, &matrix)?;
        let found = sizes(&shapes, &moved, 1.0)?;
        assert!(close(&found, &first), "{matrix:?}: {found:?} {first:?}");
    }
    Ok(())
}

#[test]
fn a_body_read_back_from_a_file_has_the_same_features() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = part(&mut shapes, 1.0)?;
    let first = sizes(&shapes, &body, 1.0)?;
    let items = vec![io::Item { name: "part", part: 0, place: None }];
    let parts = vec![io::Part { name: "part", body: &body, look: None, faces: Vec::new() }];
    let scene = io::Scene { name: "part", program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
    let made = io::step::model(&scene).map_err(num::Error::from)?;
    let bytes = io::step::write(&made.model, &io::step::Header::default()).map_err(num::Error::from)?;
    let read = io::step::read(&bytes).map_err(num::Error::from)?;
    let mut again = Shapes::default();
    let exact = read.model.products.iter().flat_map(|p| p.bodies.iter()).next().unwrap();
    let body = body::faces::body(&mut again, exact)?;
    let found = sizes(&again, &body, 1.0)?;
    assert!(close(&found, &first), "{found:?} {first:?}");
    Ok(())
}

#[test]
fn the_same_body_gives_the_same_lists() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = part(&mut shapes, 1.0)?;
    assert_eq!(features(&shapes, &body)?, features(&shapes, &body)?);
    Ok(())
}

#[test]
fn a_surface_body_is_answered() -> Result<()> {
    let mut shapes = Shapes::default();
    let outline = vec![(0, line((0.0, 0.0), (10.0, 0.0))), (1, line((10.0, 0.0), (10.0, 8.0)))];
    let borders = [outline];
    let body = extrude(
        &mut shapes,
        &Extrude { place: Frame::WORLD, borders: &borders, start: 0.0, end: 5.0, taper: [0.0; 2], solid: false },
    )?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty() && f.bosses.is_empty() && f.pockets.is_empty() && f.ribs.is_empty(), "{f:?}");
    Ok(())
}

#[test]
fn pockets_need_a_direction() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0))?;
    let faces = topology(&shapes, &body)?;
    assert!(Subject::new(&shapes, &body, &faces)?.pockets(Vec3::ZERO).is_err());
    Ok(())
}

#[test]
fn a_sealed_cavity_and_a_dimple_are_no_holes() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(20.0, 20.0, 10.0))?;
    let inside = rod(&mut shapes, Vec3::new(10.0, 10.0, 3.0), Vec3::new(10.0, 10.0, 7.0), 4.0)?;
    let body = cut(&shapes, &plate, &[&inside])?;
    assert!(features(&shapes, &body)?.holes.is_empty());
    let ball = sphere(&mut shapes, Vec3::new(10.0, 10.0, 12.0), 4.0)?;
    let body = cut(&shapes, &plate, &[&ball])?;
    assert!(features(&shapes, &body)?.holes.is_empty());
    Ok(())
}

#[test]
fn a_tiny_hole_in_a_large_plate() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(2000.0, 1000.0, 5.0))?;
    let pin = rod(&mut shapes, Vec3::new(1999.0, 999.0, -1.0), Vec3::new(1999.0, 999.0, 6.0), 0.25)?;
    let body = cut(&shapes, &plate, &[&pin])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.holes.len(), 1, "{f:?}");
    assert!(near(f.holes[0].diameter, 0.5) && near(f.holes[0].depth, 5.0), "{f:?}");
    Ok(())
}

/// Many holes: some hundred faces, to be answered in below a second in release.
#[test]
fn a_plate_with_two_hundred_holes() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(210.0, 110.0, 6.0))?;
    let faces = topology(&shapes, &plate)?;
    let places: Vec<Axis> =
        (0..200).map(|i| down(10.0 + 10.0 * f64::from(i % 20), 10.0 + 10.0 * f64::from(i / 20), 6.0)).collect();
    let mouth = Mouth::Sink { diameter: 6.0, angle: FRAC_PI_2, recess: 0.0 };
    let body = hole(&mut shapes, &plate, &faces, &places, &Drill { mouth, ..Drill::new(4.0, Depth::Through) })?;
    let faces = topology(&shapes, &body)?;
    assert!(faces.faces.len() >= 406);
    let subject = Subject::new(&shapes, &body, &faces)?;
    let start = std::time::Instant::now();
    let f = subject.features(Vec3::Z, f64::INFINITY)?;
    let taken = start.elapsed();
    assert_eq!((f.holes.len(), f.bevels.len()), (200, 200));
    let groups = hole_groups(&f.holes);
    assert!(matches!(groups[..], [ref g] if matches!(g.pattern, Some(Pattern::Grid { .. }))), "{}", groups.len());
    println!("{} faces in {taken:?}", faces.faces.len());
    assert!(cfg!(debug_assertions) || taken.as_secs_f64() < 1.0, "{taken:?}");
    Ok(())
}

/// The one hole of a plate 30 x 30 x 20 after a rod of radius 3 from z = `from` up and then `keep` joined back into it.
fn filled(shapes: &mut Shapes, from: f64, keep: &Body) -> Result<inspect::Hole> {
    let plate = block(shapes, Vec3::ZERO, Vec3::new(30.0, 30.0, 20.0))?;
    let bar = rod(shapes, Vec3::new(15.0, 15.0, from), Vec3::new(15.0, 15.0, 21.0), 3.0)?;
    let tool = cut(shapes, &bar, &[keep])?;
    let body = cut(shapes, &plate, &[&tool])?;
    let f = features(shapes, &body)?;
    assert_eq!(f.holes.len(), 1, "{f:?}");
    assert!(f.pockets.is_empty(), "{f:?}");
    Ok(f.holes[0].clone())
}

#[test]
fn a_blind_hole_with_a_slanted_floor_is_not_through() -> Result<()> {
    let mut shapes = Shapes::default();
    // The floor rises from z = 4 at x = 0 to z = 14 at x = 30: at the axis it is 9 high.
    let side = [(0.0, 0.0), (30.0, 0.0), (30.0, 14.0), (0.0, 4.0)];
    let wedge = polygon(&mut shapes, &side, -30.0, 0.0)?;
    let quarter = num::Matrix { y: Vec3::Z, z: -Vec3::Y, origin: Vec3::ZERO, ..num::Matrix::IDENTITY };
    let wedge = feature::moved(&mut shapes, &wedge, &quarter)?;
    let h = filled(&mut shapes, 2.0, &wedge)?;
    assert!(!h.through && h.bottom == Bottom::Other && near(h.depth, 11.0), "{h:?}");
    assert_eq!(h.faces.len(), 2, "{h:?}");
    Ok(())
}

#[test]
fn a_blind_hole_with_a_domed_floor_or_a_hollow_one_is_not_through() -> Result<()> {
    let mut shapes = Shapes::default();
    // A ball of radius 5 whose top is at z = 9 stands up into the bottom of the hole.
    let dome = sphere(&mut shapes, Vec3::new(15.0, 15.0, 4.0), 5.0)?;
    let h = filled(&mut shapes, 2.0, &dome)?;
    assert!(!h.through && h.bottom == Bottom::Other && near(h.depth, 11.0), "{h:?}");
    // A wide dish: the outline of the drill ends in an arc of radius 5, 2 mm deeper at the axis than at the wall.
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(30.0, 30.0, 20.0))?;
    let low = (-3.0f64 / 5.0).asin();
    let parts = vec![
        arc((0.0, 11.0), 5.0, -FRAC_PI_2, low),
        line((4.0, 8.0), (4.0, 21.0)),
        line((4.0, 21.0), (0.0, 21.0)),
        line((0.0, 21.0), (0.0, 6.0)),
    ];
    let borders = [(0..).zip(parts).collect::<Vec<(u32, Segment)>>()];
    let origin = Vec3::new(15.0, 15.0, 0.0);
    let place = Frame { origin, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let axis = Axis { origin, direction: Vec3::Z };
    let turn = feature::Revolve { place, borders: &borders, axis, start: 0.0, end: TAU, solid: true };
    let tool = feature::revolve(&mut shapes, &turn)?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let f = features(&shapes, &body)?;
    let h = &f.holes[0];
    assert!(!h.through && h.bottom == Bottom::Other && near(h.depth, 14.0), "{f:?}");
    Ok(())
}

#[test]
fn a_blind_hole_up_to_a_curved_face_is_not_through() -> Result<()> {
    let mut shapes = Shapes::default();
    // A cylinder of radius 8 lying across, whose top is at z = 9 under the hole.
    let drum = rod(&mut shapes, Vec3::new(-1.0, 15.0, 1.0), Vec3::new(31.0, 15.0, 1.0), 8.0)?;
    let h = filled(&mut shapes, -0.5, &drum)?;
    assert!(!h.through && h.bottom == Bottom::Other && near(h.depth, 11.0), "{h:?}");
    Ok(())
}

#[test]
fn a_pocket_without_a_flat_floor_is_not_listed_and_its_faces_are_plain() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 10.0))?;
    let ball = sphere(&mut shapes, Vec3::new(20.0, 15.0, 16.0), 10.0)?;
    let body = cut(&shapes, &plate, &[&ball])?;
    let f = features(&shapes, &body)?;
    assert!(f.pockets.is_empty() && f.holes.is_empty(), "{f:?}");
    assert_eq!(f.plain.len(), 7, "{f:?}");
    Ok(())
}

#[test]
fn a_hole_with_a_spline_wall_is_not_listed_as_a_hole() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(40.0, 30.0, 10.0))?;
    let ellipse = |x: f64, y: f64| {
        let frame = Frame { origin: Vec3::new(x, y, 0.0), ..Frame::WORLD };
        Segment { curve: Curve::Ellipse { frame, major: 6.0, minor: 3.0 }, start: 0.0, end: TAU }
    };
    // Downwards it is a way through the plate, which is a pocket.
    let tool = prism(&mut shapes, vec![ellipse(20.0, 15.0)], -1.0, 11.0)?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty() && f.pockets.len() == 1 && f.pockets[0].through, "{f:?}");
    // Sideways, seen from above, it is in no list: its wall stays plain.
    let tool = prism(&mut shapes, vec![ellipse(15.0, 5.0)], -1.0, 41.0)?;
    let side = num::Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: Vec3::ZERO };
    let tool = feature::moved(&mut shapes, &tool, &side)?;
    let body = cut(&shapes, &plate, &[&tool])?;
    let faces = topology(&shapes, &body)?;
    let f = features(&shapes, &body)?;
    assert!(f.holes.is_empty() && f.pockets.is_empty(), "{f:?}");
    let is_spline = |face: &body::Face| matches!(shapes.surfaces[face.surface as usize], geom::Surface::Spline(_));
    let wall = faces.faces.iter().position(is_spline).unwrap();
    assert!(f.plain.contains(&(wall as u32)), "{f:?}");
    Ok(())
}

#[test]
fn a_drafted_rib() -> Result<()> {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, Vec3::new(50.0, 30.0, 4.0))?;
    // 30 x 2 at z = 3, every side leaning in by 2 degrees on the way up to z = 14.
    let parts = vec![
        line((10.0, 14.0), (40.0, 14.0)),
        line((40.0, 14.0), (40.0, 16.0)),
        line((40.0, 16.0), (10.0, 16.0)),
        line((10.0, 16.0), (10.0, 14.0)),
    ];
    let borders = [(0..).zip(parts).collect::<Vec<(u32, Segment)>>()];
    let lean = 2f64.to_radians();
    let step = Extrude {
        place: Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD },
        borders: &borders,
        start: 0.0,
        end: 11.0,
        taper: [0.0, -lean],
        solid: true,
    };
    let rib = extrude(&mut shapes, &step)?;
    let body = join(&shapes, &[&plate, &rib])?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.ribs.len(), 1, "{f:?}");
    let r = &f.ribs[0];
    // Halfway up the rib, 9 mm above the plane of the outline.
    assert!(near(r.height, 10.0) && near(r.thickness, 2.0 - 2.0 * 6.0 * lean.tan()), "{r:?}");
    assert!(f.bevels.is_empty() && f.pockets.is_empty(), "{f:?}");
    Ok(())
}

#[test]
fn a_bevel_that_fills_an_inner_corner() -> Result<()> {
    let mut shapes = Shapes::default();
    let side = [(0.0, 0.0), (30.0, 0.0), (30.0, 8.0), (10.0, 8.0), (8.0, 10.0), (8.0, 30.0), (0.0, 30.0)];
    let body = polygon(&mut shapes, &side, 0.0, 10.0)?;
    let f = features(&shapes, &body)?;
    assert_eq!(f.bevels.len(), 1, "{f:?}");
    let b = &f.bevels[0];
    assert!(!b.convex && near(b.width, 8f64.sqrt()) && near(b.angle, PI / 4.0), "{b:?}");
    assert!(near(b.setbacks[0], 2.0) && near(b.setbacks[1], 2.0), "{b:?}");
    Ok(())
}

/// A block with two upright edges rounded and two bevelled.
fn dressed(shapes: &mut Shapes, scale: f64) -> Result<Body> {
    let v = |x: f64, y: f64, z: f64| Vec3::new(x, y, z) * scale;
    let body = block(shapes, Vec3::ZERO, v(40.0, 30.0, 10.0))?;
    let upright = |shapes: &Shapes, body: &Body, x: f64| -> Result<(body::Topology, Vec<u32>)> {
        let faces = topology(shapes, body)?;
        let at = |e: &body::Edge| {
            let (a, b) = (e.curve.start_point(), e.curve.end_point());
            (a.x - x * scale).abs() < 1e-9 && (b.x - x * scale).abs() < 1e-9 && (a.z - b.z).abs() > scale
        };
        let edges = (0..).zip(&faces.edges).filter(|(_, e)| at(e)).map(|(i, _)| i).collect();
        Ok((faces, edges))
    };
    let (faces, edges) = upright(shapes, &body, 40.0)?;
    let round = Rounding { edges, radius: Radius::Constant(4.0 * scale), smooth: false };
    let body = fillet(shapes, &body, &faces, &[round], true)?;
    let (faces, edges) = upright(shapes, &body, 0.0)?;
    chamfer(shapes, &body, &faces, &[Bevel { edges, size: BevelSize::Equal(2.0 * scale) }])
}

fn dressed_sizes(shapes: &Shapes, body: &Body, scale: f64) -> Result<Vec<f64>> {
    let f = features(shapes, body)?;
    assert_eq!((f.roundings.len(), f.bevels.len()), (2, 2), "{f:?}");
    let mut found: Vec<f64> =
        f.roundings.iter().flat_map(|r| [r.radius / scale, r.largest / scale, r.length / scale]).collect();
    found.extend(f.roundings.iter().map(|r| f64::from(u8::from(r.convex))));
    found.extend(f.bevels.iter().flat_map(|b| [b.width / scale, b.setbacks[0] / scale, b.angle, b.length / scale]));
    found.extend(f.bevels.iter().map(|b| f64::from(u8::from(b.convex))));
    Ok(found)
}

#[test]
fn roundings_and_bevels_at_any_place_size_and_hand() -> Result<()> {
    let mut shapes = Shapes::default();
    let body = dressed(&mut shapes, 1.0)?;
    let first = dressed_sizes(&shapes, &body, 1.0)?;
    assert!(near(first[0], 4.0) && near(first[2], 10.0) && near(first[8], 2.0 * 2f64.sqrt()), "{first:?}");
    for scale in [0.05, 40.0] {
        let body = dressed(&mut shapes, scale)?;
        let found = dressed_sizes(&shapes, &body, scale)?;
        assert!(close(&found, &first), "scale {scale}: {found:?} {first:?}");
    }
    let turned =
        feature::turn(&Axis { origin: Vec3::new(3.0, 1.0, 2.0), direction: Vec3::new(1.0, 2.0, 2.0) / 3.0 }, 1.1)?;
    let far = num::Matrix { origin: Vec3::new(1e5, -1e5, 1e5), ..num::Matrix::IDENTITY };
    let mirrored = feature::mirror(&Frame::WORLD)?;
    for matrix in [turned, far, mirrored] {
        let moved = feature::moved(&mut shapes, &body, &matrix)?;
        let found = dressed_sizes(&shapes, &moved, 1.0)?;
        assert!(close(&found, &first), "{matrix:?}: {found:?} {first:?}");
    }
    Ok(())
}

#[test]
fn the_cone_of_a_bevel_around_a_corner_is_no_rounding() -> Result<()> {
    let mut shapes = Shapes::default();
    let outline = vec![
        line((5.0, 0.0), (25.0, 0.0)),
        arc((25.0, 5.0), 5.0, -FRAC_PI_2, 0.0),
        line((30.0, 5.0), (30.0, 15.0)),
        arc((25.0, 15.0), 5.0, 0.0, FRAC_PI_2),
        line((25.0, 20.0), (5.0, 20.0)),
        arc((5.0, 15.0), 5.0, FRAC_PI_2, PI),
        line((0.0, 15.0), (0.0, 5.0)),
        arc((5.0, 5.0), 5.0, PI, 3.0 * FRAC_PI_2),
    ];
    let body = prism(&mut shapes, outline, 0.0, 8.0)?;
    let faces = topology(&shapes, &body)?;
    let top = |e: &body::Edge| near(e.curve.start_point().z, 8.0) && near(e.curve.end_point().z, 8.0);
    let edges = (0..).zip(&faces.edges).filter(|(_, e)| top(e)).map(|(i, _)| i).collect();
    let body = chamfer(&mut shapes, &body, &faces, &[Bevel { edges, size: BevelSize::Equal(1.0) }])?;
    let f = features(&shapes, &body)?;
    assert_eq!((f.bevels.len(), f.roundings.len()), (8, 4), "{f:?}");
    let faces = topology(&shapes, &body)?;
    assert_eq!(Subject::new(&shapes, &body, &faces)?.roundings()?.len(), 4);
    Ok(())
}
