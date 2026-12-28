// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/holes.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod parts;

use body::{Body, Shapes, cut, join, topology};
use feature::Axis;
use feature::hole::{
    Depth, Fit, ForScrew, Head, Hole, Mouth, at_centre, at_points, for_screw, for_thread, from_edges, hole, on_edge,
    on_face,
};
use geom::{Curve, Frame, Surface};
use judged::{Case, Ours, compare};
use num::{Error, Result, Vec3};
use parts::{block, edge_at, face_at, raised, round, upright};

/// The kind of hole that the parameters of a case describe.
fn kind(case: &Case) -> Hole {
    let (bore, sink, tip) = (case.two("bore"), case.three("sink"), case.number("tip"));
    let depth = case.number("depth");
    let mouth = if bore[0] > 0.0 {
        Mouth::Bore { diameter: bore[0], depth: bore[1] }
    } else if sink[0] > 0.0 {
        Mouth::Sink { diameter: sink[0], angle: sink[1].to_radians(), recess: sink[2] }
    } else {
        Mouth::Plain
    };
    Hole {
        diameter: case.number("d"),
        taper: case.number("lean").to_radians(),
        depth: if case.name.contains("to_the_end") {
            Depth::Tip(case.number("to_tip"))
        } else if depth > case.three("size")[2] {
            Depth::Through
        } else {
            Depth::Shoulder(depth)
        },
        tip: (tip > 0.0).then(|| tip.to_radians()),
        mouth,
    }
}

/// A pipe with a square opening along x.
fn channel(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let ([x, y, z], t) = (case.three("size"), case.number("wall"));
    let (whole, inner) =
        (block(shapes, [x, y, z], [0.0; 3])?, block(shapes, [x + 2.0, y - 2.0 * t, z - 2.0 * t], [-1.0, t, t])?);
    cut(shapes, &whole, &[&inner])
}

/// A block whose upper face rises along x.
fn ramp(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let ([x, y, z], rise) = (case.three("size"), case.number("rise"));
    let corners = [[0.0, 0.0], [x, 0.0], [x, z + rise], [0.0, z]];
    let place = Frame { origin: Vec3::new(0.0, y, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raised(shapes, &place, &corners, y)
}

fn made(shapes: &mut Shapes, case: &Case) -> Result<Body> {
    let down = |x: f64, y: f64, z: f64| Axis { origin: Vec3::new(x, y, z), direction: -Vec3::Z };
    let drill = |shapes: &mut Shapes, body: &Body, places: &[Axis], kind: &Hole| {
        let parts = topology(shapes, body)?;
        hole(shapes, body, &parts, places, kind)
    };
    let name = case.name.as_str();
    let plain = |depth: Depth| Hole::new(case.number("d"), depth);
    match name {
        "through_both_walls" | "next_first_wall" => {
            let (body, [x, y]) = (channel(shapes, case)?, case.two("at"));
            let depth = if name == "next_first_wall" { Depth::Next } else { Depth::Through };
            drill(shapes, &body, &[down(x, y, case.three("size")[2])], &plain(depth))
        }
        "next_bent_wall" => {
            let height = case.number("length");
            let tube = upright(shapes, case.number("r"), 0.0, height, [0.0; 2])?;
            let inner = upright(shapes, case.number("inner"), -1.0, height + 1.0, [0.0; 2])?;
            let tube = cut(shapes, &tube, &[&inner])?;
            let parts = topology(shapes, &tube)?;
            let face = face_at(shapes, &parts, |s| matches!(s, Surface::Cylinder { radius, .. } if *radius > 10.0));
            let place = on_face(shapes, &parts, face, Vec3::new(30.0, 0.0, 20.0))?;
            hole(shapes, &tube, &parts, &[place], &plain(Depth::Next))
        }
        "face_flat" => {
            // The wall below the floor of the pipe is bored from above, through the upper wall.
            let (body, [x, y]) = (channel(shapes, case)?, case.two("at"));
            let parts = topology(shapes, &body)?;
            let floor = case.number("wall");
            let is_floor = |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - floor).abs() < 1e-9);
            let face = face_at(shapes, &parts, is_floor);
            let place = down(x, y, case.three("size")[2]);
            hole(shapes, &body, &parts, &[place], &plain(Depth::Face(face)))
        }
        "face_slanted" => {
            let (size, [x, y]) = (case.three("size"), case.two("at"));
            let whole = block(shapes, size, [0.0; 3])?;
            let place = Frame { origin: Vec3::new(0.0, size[1] + 1.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            let side = [[-1.0, case.number("low")], [31.0, case.number("high")], [31.0, 14.0], [-1.0, 14.0]];
            let slit = raised(shapes, &place, &side, size[1] + 2.0)?;
            let body = cut(shapes, &whole, &[&slit])?;
            let parts = topology(shapes, &body)?;
            let slanted =
                |s: &Surface| matches!(s, Surface::Plane { frame } if (0.5..0.999).contains(&frame.z.z.abs()));
            let face = face_at(shapes, &parts, slanted);
            hole(shapes, &body, &parts, &[down(x, y, size[2])], &plain(Depth::Face(face)))
        }
        "face_round" => {
            let (size, [x, y]) = (case.three("size"), case.two("at"));
            let whole = block(shapes, size, [0.0; 3])?;
            let end = |x: f64| Vec3::new(x, 10.0, 8.0);
            let cross = round(shapes, case.number("cross"), end(-1.0), end(41.0))?;
            let body = cut(shapes, &whole, &[&cross])?;
            let parts = topology(shapes, &body)?;
            let face = face_at(shapes, &parts, |s| matches!(s, Surface::Cylinder { .. }));
            hole(shapes, &body, &parts, &[down(x, y, size[2])], &plain(Depth::Face(face)))
        }
        "on_a_slope" | "upright_in_a_slope" => {
            let (body, [x, y, z], rise) = (ramp(shapes, case)?, case.three("size"), case.number("rise"));
            let middle = Vec3::new(x / 2.0, y / 2.0, z + rise / 2.0);
            let place = if name == "on_a_slope" {
                let parts = topology(shapes, &body)?;
                let top =
                    |s: &Surface| matches!(s, Surface::Plane { frame } if (0.5..0.999).contains(&frame.z.z.abs()));
                on_face(shapes, &parts, face_at(shapes, &parts, top), middle)?
            } else {
                Axis { origin: middle, direction: -Vec3::Z }
            };
            drill(shapes, &body, &[place], &plain(Depth::Shoulder(case.number("depth"))))
        }
        "under_a_roof" => {
            let (body, [x, y]) = (channel(shapes, case)?, case.two("at"));
            drill(shapes, &body, &[down(x, y, case.number("wall"))], &plain(Depth::Shoulder(case.number("depth"))))
        }
        "into_a_round_bar" => {
            let bar = upright(shapes, case.number("r"), 0.0, case.number("length"), [0.0; 2])?;
            let parts = topology(shapes, &bar)?;
            let face = face_at(shapes, &parts, |s| matches!(s, Surface::Cylinder { .. }));
            let place = on_face(shapes, &parts, face, Vec3::new(50.0, 0.0, 20.0))?;
            let [wide, angle] = case.two("sink");
            let mouth = Mouth::Sink { diameter: wide, angle: angle.to_radians(), recess: 0.0 };
            let kind = Hole { mouth, ..plain(Depth::Shoulder(case.number("depth"))) };
            hole(shapes, &bar, &parts, &[place], &kind)
        }
        "at_the_centre" => {
            let (size, at, r) = (case.three("size"), case.two("at"), case.number("r"));
            let top = size[2] + case.number("high");
            let (plate, boss) = (block(shapes, size, [0.0; 3])?, upright(shapes, r, 4.0, top, at)?);
            let body = join(shapes, &[&plate, &boss])?;
            let parts = topology(shapes, &body)?;
            let edge = edge_at(&parts, |s| matches!(&s.curve, Curve::Circle { frame, .. } if frame.origin.z > 14.0));
            let place = at_centre(shapes, &parts, edge)?;
            hole(shapes, &body, &parts, &[place], &plain(Depth::Shoulder(case.number("depth"))))
        }
        "by_two_edges" => {
            let outline: Vec<[f64; 2]> = case.rows("outline").iter().map(|p| [p[0], p[1]]).collect();
            let body = raised(shapes, &Frame::WORLD, &outline, case.number("high"))?;
            let parts = topology(shapes, &body)?;
            let high = case.number("high");
            let top = |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && frame.origin.z > high / 2.0);
            let face = face_at(shapes, &parts, top);
            let between = |a: usize| {
                let middle = Vec3::new(outline[a][0] + outline[a + 1][0], outline[a][1] + outline[a + 1][1], 0.0) / 2.0;
                let middle = Vec3 { z: high, ..middle };
                edge_at(&parts, |s| (s.curve.point((s.start + s.end) / 2.0) - middle).length() < 1e-6)
            };
            let [one, two] = case.two("from_edges");
            let place = from_edges(shapes, &parts, face, [(between(0), one), (between(1), two)])?;
            hole(shapes, &body, &parts, &[place], &plain(Depth::Through))
        }
        "on_an_edge" => {
            let size = case.three("size");
            let body = block(shapes, size, [0.0; 3])?;
            let parts = topology(shapes, &body)?;
            let top =
                |s: &Surface| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && frame.origin.z > 1.0);
            let middle = Vec3::new(size[0] / 2.0, 0.0, size[2]);
            let edge = edge_at(&parts, |s| (s.curve.point((s.start + s.end) / 2.0) - middle).length() < 1e-6);
            let place = on_edge(shapes, &parts, face_at(shapes, &parts, top), edge, 0.5)?;
            hole(shapes, &body, &parts, &[place], &plain(Depth::Shoulder(case.number("depth"))))
        }
        "far_away" => {
            let ([x, y, z], [a, b, c]) = (case.three("size"), case.three("at"));
            let body = block(shapes, [x, y, z], [a, b, c])?;
            let place = down(a + 15.0, b + 10.0, c + z);
            drill(shapes, &body, &[place], &plain(Depth::Shoulder(case.number("depth"))))
        }
        "refused_beside" => {
            let (size, [x, y]) = (case.three("size"), case.two("at"));
            let body = block(shapes, size, [0.0; 3])?;
            drill(shapes, &body, &[down(x, y, size[2])], &plain(Depth::Next))
        }
        "refused_no_depth" | "refused_leaning" => {
            let (size, [x, y]) = (case.three("size"), case.two("at"));
            let body = block(shapes, size, [0.0; 3])?;
            let taper = if name == "refused_leaning" { case.number("lean").to_radians() } else { 0.0 };
            let kind = Hole { taper, ..plain(Depth::Shoulder(case.number("depth"))) };
            drill(shapes, &body, &[down(x, y, size[2])], &kind)
        }
        _ => {
            let size = case.three("size");
            let body = block(shapes, size, [0.0; 3])?;
            let points: Vec<Vec3> = case.rows("at").iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
            let top = Frame { origin: Vec3::Z * size[2], ..Frame::WORLD };
            let kind = match name {
                "clearance_screw" => {
                    let size = format!("M{}", 6);
                    let screw =
                        ForScrew { size: &size, fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through };
                    let table = for_screw(&screw)?;
                    // The table gives the height of the head; the case sinks it 0.4 mm deeper.
                    let Mouth::Bore { diameter, depth } = table.mouth else {
                        return Err(Error::broken("a socket head without a counterbore"));
                    };
                    Hole { mouth: Mouth::Bore { diameter, depth: depth + 0.4 }, ..table }
                }
                "tapped_thread" => for_thread(&format!("M{}", 8), Some(12.0))?,
                _ => kind(case),
            };
            drill(shapes, &body, &at_points(&top, &points), &kind)
        }
    }
}

#[test]
fn holes() {
    compare("holes", |case| -> Result<Ours> {
        let mut shapes = Shapes::default();
        let body = made(&mut shapes, case)?;
        ours::body(&shapes, &body)
    });
}
