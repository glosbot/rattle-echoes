// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Features found on parts that OpenCascade builds too; the numbers it reads off its faces are compared with ours.
//!
//! `judged.rs` asks for CARGO_MANIFEST_DIR, which Rattle gives only to a crate whose own folder names it.

#[path = "../../cases/judged.rs"]
mod judged;

use body::{Body, Shapes, Topology, cut, join, topology};
use feature::hole::{Depth, Hole as Drill, Mouth, hole};
use feature::{Axis, Bevel, BevelSize, End, Extrude, Radius, Rounding, chamfer, cone, cuboid, extrude, fillet, sphere};
use geom::{Curve, Frame, Segment, Surface};
use inspect::{Features, Pattern, Step, Subject, aligned, hole_groups};
use judged::{Case, Ours};
use num::{Result, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

fn block(shapes: &mut Shapes, low: [f64; 3], size: [f64; 3]) -> Result<Body> {
    let (low, size) = (Vec3::new(low[0], low[1], low[2]), Vec3::new(size[0], size[1], size[2]));
    cuboid(shapes, &Frame { origin: low + size / 2.0, ..Frame::WORLD }, size)
}

fn frustum(shapes: &mut Shapes, from: Vec3, low: f64, to: Vec3, high: f64) -> Result<Body> {
    cone(shapes, End { centre: from, radius: low }, End { centre: to, radius: high })
}

/// A round bar along z.
fn pin(shapes: &mut Shapes, x: f64, y: f64, z: [f64; 2], radius: f64) -> Result<Body> {
    frustum(shapes, Vec3::new(x, y, z[0]), radius, Vec3::new(x, y, z[1]), radius)
}

fn less(shapes: &Shapes, body: &Body, tools: &[Body]) -> Result<Body> {
    cut(shapes, body, &tools.iter().collect::<Vec<_>>())
}

fn line(a: (f64, f64), b: (f64, f64)) -> Segment {
    let (a, b) = (Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0));
    let way = b - a;
    Segment { curve: Curve::Line { origin: a, direction: way / way.length() }, start: 0.0, end: way.length() }
}

fn arc(centre: (f64, f64), radius: f64, from: f64, to: f64) -> Segment {
    let frame = Frame { origin: Vec3::new(centre.0, centre.1, 0.0), ..Frame::WORLD };
    Segment { curve: Curve::Circle { frame, radius }, start: from, end: to }
}

fn prism(shapes: &mut Shapes, parts: Vec<Segment>, low: f64, high: f64) -> Result<Body> {
    let borders = [(0..).zip(parts).collect::<Vec<(u32, Segment)>>()];
    extrude(
        shapes,
        &Extrude { place: Frame::WORLD, borders: &borders, start: low, end: high, taper: [0.0; 2], solid: true },
    )
}

fn drilled(shapes: &mut Shapes, body: Body, at: [f64; 3], drill: &Drill) -> Result<Body> {
    let faces = topology(shapes, &body)?;
    let place = Axis { origin: Vec3::new(at[0], at[1], at[2]), direction: -Vec3::Z };
    hole(shapes, &body, &faces, &[place], drill)
}

/// All edges of a block, rounded or bevelled.
fn every_edge(shapes: &mut Shapes, case: &Case, rounded: bool) -> Result<Body> {
    let body = block(shapes, [0.0; 3], case.three("size"))?;
    let faces = topology(shapes, &body)?;
    let edges = (0..faces.edges.len() as u32).collect();
    if rounded {
        let all = Rounding { edges, radius: Radius::Constant(case.number("r")), smooth: false };
        fillet(shapes, &body, &faces, &[all], true)
    } else {
        chamfer(shapes, &body, &faces, &[Bevel { edges, size: BevelSize::Equal(case.number("c")) }])
    }
}

fn part(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let n = |name: &str| case.number(name);
    let plate = |shapes: &mut Shapes| block(shapes, [0.0; 3], [40.0, 30.0, 10.0]);
    let top = [20.0, 15.0, 10.0];
    match case.name.as_str() {
        "through_hole" => {
            let body = plate(shapes)?;
            drilled(shapes, body, top, &Drill::new(n("d"), Depth::Through))
        }
        "blind_hole" => {
            let body = plate(shapes)?;
            drilled(shapes, body, top, &Drill::new(n("d"), Depth::Shoulder(n("depth"))))
        }
        "drill_point" => {
            let body = block(shapes, [0.0; 3], [40.0, 30.0, 16.0])?;
            let drill = Drill { tip: Some(n("tip").to_radians()), ..Drill::new(n("d"), Depth::Shoulder(n("depth"))) };
            drilled(shapes, body, [20.0, 15.0, 16.0], &drill)
        }
        "counterbore" => {
            let body = plate(shapes)?;
            let mouth = Mouth::Bore { diameter: n("bore"), depth: n("sunk") };
            drilled(shapes, body, top, &Drill { mouth, ..Drill::new(n("d"), Depth::Through) })
        }
        "countersink" => {
            let body = plate(shapes)?;
            let mouth = Mouth::Sink { diameter: n("head"), angle: n("angle").to_radians(), recess: 0.0 };
            drilled(shapes, body, top, &Drill { mouth, ..Drill::new(n("d"), Depth::Through) })
        }
        "slanted_mouth" => {
            let corners = [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 10.0)];
            let sides = (0..4).map(|i| line(corners[i], corners[(i + 1) % 4])).collect();
            let wedge = prism(shapes, sides, 0.0, 20.0)?;
            let tool =
                frustum(shapes, Vec3::new(20.0, -2.0, 10.0), n("d") / 2.0, Vec3::new(20.0, 43.0, 10.0), n("d") / 2.0)?;
            less(shapes, &wedge, &[tool])
        }
        "crossed_holes" => {
            let body = block(shapes, [-15.0, -15.0, 0.0], [30.0; 3])?;
            let narrow = pin(shapes, 0.0, 0.0, [-2.0, 32.0], n("d") / 2.0)?;
            let r = n("wide") / 2.0;
            let wide = frustum(shapes, Vec3::new(-17.0, 0.0, 15.0), r, Vec3::new(17.0, 0.0, 15.0), r)?;
            less(shapes, &body, &[narrow, wide])
        }
        "two_lugs" => {
            let fork = block(shapes, [0.0; 3], [30.0, 20.0, 30.0])?;
            let slot = block(shapes, [10.0, -1.0, 10.0], [10.0, 22.0, 21.0])?;
            let r = n("d") / 2.0;
            let bolt = frustum(shapes, Vec3::new(-2.0, 10.0, 20.0), r, Vec3::new(32.0, 10.0, 20.0), r)?;
            less(shapes, &fork, &[slot, bolt])
        }
        "boss_with_hole" => {
            let base = block(shapes, [0.0; 3], [40.0, 30.0, 5.0])?;
            let boss = pin(shapes, 20.0, 15.0, [4.0, 5.0 + n("high")], n("d") / 2.0)?;
            let body = join(shapes, &[&base, &boss])?;
            let bore = pin(shapes, 20.0, 15.0, [n("high") - 3.0, n("high") + 6.0], n("bore") / 2.0)?;
            less(shapes, &body, &[bore])
        }
        "rounded_box" => every_edge(shapes, case, true),
        "chamfered_box" => every_edge(shapes, case, false),
        "rounded_rim" => {
            let body = block(shapes, [0.0; 3], [30.0, 30.0, 10.0])?;
            let body = drilled(shapes, body, [15.0, 15.0, 10.0], &Drill::new(n("d"), Depth::Through))?;
            let faces = topology(shapes, &body)?;
            let rim = |e: &body::Edge| {
                matches!(e.curve.curve, Curve::Circle { .. }) && (e.curve.start_point().z - 10.0).abs() < 1e-9
            };
            let edges = (0..).zip(&faces.edges).filter(|(_, e)| rim(e)).map(|(i, _)| i).collect();
            let round = Rounding { edges, radius: Radius::Constant(n("r")), smooth: false };
            fillet(shapes, &body, &faces, &[round], true)
        }
        "slot" => {
            let (r, low) = (n("r"), 10.0 - n("depth"));
            let plate = block(shapes, [0.0; 3], [50.0, 30.0, 10.0])?;
            let outline = vec![
                line((15.0, 15.0 - r), (35.0, 15.0 - r)),
                arc((35.0, 15.0), r, -FRAC_PI_2, FRAC_PI_2),
                line((35.0, 15.0 + r), (15.0, 15.0 + r)),
                arc((15.0, 15.0), r, FRAC_PI_2, 3.0 * FRAC_PI_2),
            ];
            let tool = prism(shapes, outline, low, 11.0)?;
            less(shapes, &plate, &[tool])
        }
        "nested_pockets" => {
            let body = block(shapes, [0.0; 3], [60.0, 50.0, 20.0])?;
            let outer = block(shapes, [5.0, 5.0, 20.0 - n("outer")], [50.0, 40.0, 10.0])?;
            let inner = block(shapes, [10.0, 10.0, 20.0 - n("inner")], [20.0, 20.0, 30.0])?;
            less(shapes, &body, &[outer, inner])
        }
        "window" => {
            let body = block(shapes, [0.0; 3], [40.0, 30.0, n("thick")])?;
            let tool = block(shapes, [10.0, 8.0, -1.0], [n("a"), n("b"), n("thick") + 2.0])?;
            less(shapes, &body, &[tool])
        }
        "rib" => {
            let plate = block(shapes, [0.0; 3], [50.0, 30.0, 4.0])?;
            let rib = block(shapes, [10.0, 14.0, 3.0], [n("long"), n("thick"), n("high") + 1.0])?;
            join(shapes, &[&plate, &rib])
        }
        "grid_of_holes" | "bolt_circle" => {
            let plate = block(shapes, [0.0; 3], [60.0, 40.0, 10.0])?;
            let places: Vec<(f64, f64)> = if case.name == "grid_of_holes" {
                let cells = (0..3).flat_map(|i| (0..2).map(move |j| (i, j)));
                cells.map(|(i, j)| (10.0 + n("dx") * f64::from(i), 10.0 + n("dy") * f64::from(j))).collect()
            } else {
                let count = n("n") as u32;
                let angle = |i: u32| TAU * f64::from(i) / f64::from(count);
                (0..count).map(|i| (30.0 + n("r") * angle(i).cos(), 20.0 + n("r") * angle(i).sin())).collect()
            };
            let tools: Vec<Body> =
                places.iter().map(|&(x, y)| pin(shapes, x, y, [-2.0, 12.0], 2.0)).collect::<Result<_>>()?;
            less(shapes, &plate, &tools)
        }
        "ball_end" => {
            let plate = block(shapes, [0.0; 3], [30.0, 30.0, 12.0])?;
            let bar = pin(shapes, 15.0, 15.0, [6.0, 13.0], n("d") / 2.0)?;
            let end = sphere(shapes, Vec3::new(15.0, 15.0, 6.0), n("d") / 2.0)?;
            let tool = join(shapes, &[&bar, &end])?;
            less(shapes, &plate, &[tool])
        }
        "plain_block" => block(shapes, [0.0; 3], case.three("size")),
        other => panic!("unknown case {other}"),
    }
}

/// The area of those of these faces that lie on a surface of one kind.
fn area(shapes: &Shapes, faces: &Topology, own: &[u32], kind: impl Fn(&Surface) -> bool) -> f64 {
    let own = own.iter().map(|&f| &faces.faces[f as usize]);
    own.filter(|f| kind(&shapes.surfaces[f.surface as usize])).map(|f| f.area).sum()
}

fn numbers(shapes: &Shapes, case: &Case, faces: &Topology, f: &Features) -> Vec<(&'static str, f64)> {
    let any = |_: &Surface| true;
    let all = |own: &[u32]| area(shapes, faces, own, any);
    let count = |x: usize| x as f64;
    let holes = count(f.holes.len());
    let hole = || f.holes.first().expect("a hole");
    let hole_area = || f.holes.iter().map(|h| all(&h.faces)).sum::<f64>();
    let round = |s: &Surface| matches!(s, Surface::Cylinder { .. });
    let pointed = |s: &Surface| matches!(s, Surface::Cone { .. });
    let flat = |s: &Surface| matches!(s, Surface::Plane { .. });
    match case.name.as_str() {
        "through_hole" => {
            vec![("holes", holes), ("diameter", hole().diameter), ("depth", hole().depth), ("wall", hole_area())]
        }
        "blind_hole" => vec![
            ("holes", holes),
            ("diameter", hole().diameter),
            ("depth", hole().depth),
            ("wall", area(shapes, faces, &hole().faces, round)),
            ("floor", area(shapes, faces, &hole().faces, flat)),
        ],
        "drill_point" => vec![
            ("holes", holes),
            ("depth", hole().depth),
            ("tip", hole().tip_angle.expect("a tip").to_degrees()),
            ("wall", area(shapes, faces, &hole().faces, round)),
            ("point", area(shapes, faces, &hole().faces, pointed)),
        ],
        "counterbore" => vec![
            ("holes", holes),
            ("diameter", hole().diameter),
            ("mouth", hole().mouth_diameter),
            ("sunk", hole().mouth_depth),
            ("depth", hole().depth),
        ],
        "countersink" => vec![
            ("holes", holes),
            ("mouth", hole().mouth_diameter),
            ("angle", hole().mouth_angle.expect("a countersink").to_degrees()),
            ("sunk", hole().mouth_depth),
            ("bevels", count(f.bevels.len())),
            ("width", f.bevels[0].width),
            ("cone", all(&f.bevels[0].faces)),
        ],
        "slanted_mouth" => {
            vec![("holes", holes), ("diameter", hole().diameter), ("depth", hole().depth), ("wall", hole_area())]
        }
        "crossed_holes" => {
            let by = |d: f64| f.holes.iter().find(|h| (h.diameter - d).abs() < 1e-3).expect("a hole");
            let (narrow, wide) = (by(case.number("d")), by(case.number("wide")));
            vec![
                ("holes", holes),
                ("narrow", narrow.diameter),
                ("wide", wide.diameter),
                ("narrow_area", all(&narrow.faces)),
                ("wide_area", all(&wide.faces)),
            ]
        }
        "two_lugs" => vec![
            ("holes", holes),
            ("aligned", count(aligned(&f.holes).len())),
            ("diameter", hole().diameter),
            ("depth", hole().depth),
            ("wall", hole_area()),
        ],
        "boss_with_hole" => vec![
            ("bosses", count(f.bosses.len())),
            ("holes", holes),
            ("diameter", f.bosses[0].diameter),
            ("height", f.bosses[0].height),
            ("bore", hole().diameter),
            ("depth", hole().depth),
        ],
        "rounded_box" => vec![
            ("chains", count(f.roundings.len())),
            ("pieces", count(f.roundings[0].faces.len())),
            ("radius", f.roundings[0].radius),
            ("length", f.roundings[0].length),
            ("area", all(&f.roundings[0].faces)),
        ],
        "rounded_rim" => vec![
            ("holes", holes),
            ("chains", count(f.roundings.len())),
            ("radius", f.roundings[0].radius),
            ("area", all(&f.roundings[0].faces)),
            ("diameter", hole().diameter),
        ],
        "chamfered_box" => vec![
            ("bevels", count(f.bevels.len())),
            ("width", f.bevels[0].width),
            ("area", f.bevels.iter().map(|b| all(&b.faces)).sum()),
        ],
        "slot" => vec![
            ("holes", holes),
            ("pockets", count(f.pockets.len())),
            ("depth", f.pockets[0].depth),
            ("opening", f.pockets[0].area),
            ("corner", f.pockets[0].corner.expect("a corner")),
            ("chains", count(f.roundings.len())),
        ],
        "nested_pockets" => {
            let mut pockets: Vec<_> = f.pockets.iter().collect();
            pockets.sort_by(|a, b| a.area.total_cmp(&b.area));
            vec![
                ("pockets", count(pockets.len())),
                ("deep", pockets[0].depth),
                ("shallow", pockets[1].depth),
                ("small", pockets[0].area),
                ("large", pockets[1].area),
            ]
        }
        "window" => vec![
            ("pockets", count(f.pockets.len())),
            ("through", count(usize::from(f.pockets[0].through))),
            ("depth", f.pockets[0].depth),
            ("opening", f.pockets[0].area),
            ("walls", all(&f.pockets[0].walls)),
        ],
        "rib" => vec![
            ("ribs", count(f.ribs.len())),
            ("thickness", f.ribs[0].thickness),
            ("height", f.ribs[0].height),
            ("length", f.ribs[0].length),
        ],
        "grid_of_holes" => {
            let groups = hole_groups(&f.holes);
            let Some(Pattern::Grid { first, second, counts, .. }) = groups[0].pattern else { panic!("no grid") };
            let along_x = usize::from(first.x.abs() < first.y.abs());
            let steps = [first.length(), second.length()];
            vec![
                ("holes", holes),
                ("groups", count(groups.len())),
                ("across", count(counts[along_x])),
                ("down", count(counts[1 - along_x])),
                ("dx", steps[along_x]),
                ("dy", steps[1 - along_x]),
                ("wall", hole_area()),
            ]
        }
        "bolt_circle" => {
            let Some(Pattern::Circle { radius, count: n, .. }) = hole_groups(&f.holes)[0].pattern else {
                panic!("no circle")
            };
            vec![("holes", holes), ("count", count(n)), ("radius", radius)]
        }
        "ball_end" => {
            let ball = hole().steps.iter().find_map(|s| match *s {
                Step::Ball { diameter, .. } => Some(diameter),
                _ => None,
            });
            vec![("holes", holes), ("depth", hole().depth), ("ball", ball.expect("a ball end")), ("area", hole_area())]
        }
        _ => vec![
            ("holes", holes),
            ("bosses", count(f.bosses.len())),
            ("chains", count(f.roundings.len())),
            ("bevels", count(f.bevels.len())),
            ("pockets", count(f.pockets.len())),
            ("ribs", count(f.ribs.len())),
            ("plain", count(f.plain.len())),
        ],
    }
}

#[test]
fn analysis_find() {
    judged::compare("analysis_find", |case| {
        let mut shapes = Shapes::default();
        let body = part(&mut shapes, case)?;
        let faces = topology(&shapes, &body)?;
        let found = Subject::new(&shapes, &body, &faces)?.features(Vec3::Z, f64::INFINITY)?;
        Ok::<_, num::Error>(Ours::numbers(&numbers(&shapes, case, &faces, &found)))
    });
}
