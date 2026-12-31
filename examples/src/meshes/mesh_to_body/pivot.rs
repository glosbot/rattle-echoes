// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A ball pivot on a round flange: its file has only triangles, and every surface is found again.

use crate::draw::{block, line, wires};
use crate::meshes::mesh_repair::skin::placed;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::to_body::{ToBody, body, flat};
use echoes_kernel::meshes::unclean::{self, Inside};
use echoes_kernel::surface::Surface;
use echoes_kernel::{Body, Matrix, Mesh, Result, Vec3, cut, measure, moved};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "pivot",
    name: "Ball pivot from its triangle file",
    about: "A ball pivot on a round flange with countersunk screw holes, as a triangle file holds it: only flat \
            triangles with short numbers. The kernel finds the planes, cylinders, cones, the ball and the two rounded \
            rings behind them and builds the exact part again.",
    look_at: "Left the triangles of the file, in the middle the body made of them, one colour for each kind of surface: grey \
              planes, blue cylinders, yellow cones, a red ball and green rings; the dark lines are the axes that were \
              found. On the right a copy is cut open: it is a solid.",
    variants: &["planes, cylinders, cones, balls recognised"],
    settings: &[
        Setting::count("sides", "Triangles around in the file", 32, 24, 56),
        Setting::length("ball", "Radius of the ball", 15.0, 12.0, 18.0),
        Setting::count("holes", "Screw holes", 4, 3, 6),
        Setting::length("sink", "Radius of the countersinks", 6.0, 4.5, 6.5),
    ],
    build,
};

/// The flange: its radius, thickness and rounded rim.
const FLANGE: (f64, f64, f64) = (38.0, 10.0, 4.0);
/// The radius of the foot of the pivot, of the rounding around it and of the neck.
const FOOT: (f64, f64, f64) = (14.0, 6.0, 9.0);
/// The radius of the screw holes and of the circle on which they sit.
const HOLE: (f64, f64) = (3.2, 27.0);
/// How high the collar, the slope and the neck end.
const HEIGHTS: (f64, f64, f64) = (20.0, 26.0, 40.0);

/// Whether a surface is of one kind.
type Is = fn(&Surface) -> bool;

/// A piece of the outline in distance from the axis and height.
#[derive(Clone, Copy)]
enum Piece {
    Straight([f64; 2], [f64; 2]),
    /// Centre, radius, first and last angle.
    Arc([f64; 2], f64, f64, f64),
}

/// The outline of the pivot from the middle of its foot to the top of the ball.
fn outline(ball: f64) -> Vec<Piece> {
    let ((big, thick, rim), (foot, round, neck)) = (FLANGE, FOOT);
    let (collar, slope, top) = HEIGHTS;
    let below = (ball * ball - neck * neck).sqrt();
    let centre = top + below;
    vec![
        Piece::Straight([0.0, 0.0], [big, 0.0]),
        Piece::Straight([big, 0.0], [big, thick - rim]),
        Piece::Arc([big - rim, thick - rim], rim, 0.0, FRAC_PI_2),
        Piece::Straight([big - rim, thick], [foot + round, thick]),
        Piece::Arc([foot + round, thick + round], round, 3.0 * FRAC_PI_2, PI),
        Piece::Straight([foot, thick + round], [foot, collar]),
        Piece::Straight([foot, collar], [neck, slope]),
        Piece::Straight([neck, slope], [neck, top]),
        Piece::Arc([0.0, centre], ball, -below.atan2(neck), FRAC_PI_2),
    ]
}

/// The volume of the outline turned about the axis: the sum of ∫ π r² dz along its pieces.
fn turned_volume(pieces: &[Piece]) -> f64 {
    let one = |piece: &Piece| match *piece {
        Piece::Straight([r, z], [s, w]) => PI / 3.0 * (r * r + r * s + s * s) * (w - z),
        Piece::Arc([c, _], rho, from, to) => {
            let part = |t: f64| {
                let (sin, cos) = t.sin_cos();
                c * c * sin + c * rho * (t + sin * cos) + rho * rho * (sin - sin * sin * sin / 3.0)
            };
            PI * rho * (part(to) - part(from))
        }
    };
    pieces.iter().map(one).sum()
}

/// The corners of the outline with so many steps on the arcs.
fn corners(pieces: &[Piece], sides: u32) -> Vec<[f64; 2]> {
    let mut all = vec![[0.0, 0.0]];
    for piece in pieces {
        match *piece {
            Piece::Straight(_, end) => all.push(end),
            Piece::Arc([c, h], rho, from, to) => {
                let steps = (f64::from(sides) * (to - from).abs() / TAU).ceil().max(3.0) as u32;
                let at = |i: u32| from + (to - from) * f64::from(i) / f64::from(steps);
                all.extend((1..=steps).map(|i| [c + rho * at(i).cos(), h + rho * at(i).sin()]));
            }
        }
    }
    // The last corner is on the axis.
    if let Some(last) = all.last_mut() {
        last[0] = 0.0;
    }
    all
}

/// Turns corners of distance and height about an upright axis through `centre`, as a mesh of triangles.
fn turned_mesh(centre: Vec3, outline: &[[f64; 2]], sides: u32) -> Mesh {
    let count = outline.len() as u32;
    let mut mesh = Mesh::default();
    let mut numbers = Vec::new();
    for i in 0..sides {
        let (sin, cos) = (f64::from(i) * TAU / f64::from(sides)).sin_cos();
        for (j, &[r, z]) in outline.iter().enumerate() {
            // On the axis there is one point.
            if i > 0 && r == 0.0 {
                numbers.push(numbers[j]);
            } else {
                numbers.push(mesh.points.len() as u32);
                mesh.points.push(centre + Vec3::new(r * cos, r * sin, z));
            }
        }
    }
    let at = |i: u32, j: u32| numbers[((i % sides) * count + j % count) as usize];
    for i in 0..sides {
        for j in 0..count {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            for t in [[a, b, c], [a, c, d]] {
                if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                    mesh.triangles.push(t);
                }
            }
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

/// The part as a file has it: screw holes cut into the turned skin, and numbers of 24 bits.
fn file(pieces: &[Piece], sides: u32, holes: u32, sink: f64) -> Result<Mesh> {
    let skin = turned_mesh(Vec3::ZERO, &corners(pieces, sides), sides);
    let ((a, far), thick) = (HOLE, FLANGE.1);
    // A drill with a cone of 90 degrees that widens the mouth.
    let drill = [[0.0, -2.0], [a, -2.0], [a, thick - (sink - a)], [sink + 2.0, thick + 2.0], [0.0, thick + 2.0]];
    let drills: Vec<Mesh> = (0..holes)
        .map(|i| {
            let turn = TAU * (f64::from(i) + 0.5) / f64::from(holes);
            turned_mesh(Vec3::new(far * turn.cos(), far * turn.sin(), 0.0), &drill, (sides / 2).max(20))
        })
        .collect();
    let mut made = unclean::cut(&skin, &drills.iter().collect::<Vec<_>>(), Inside::Positive)?;
    for p in &mut made.points {
        (p.x, p.y, p.z) = (f64::from(p.x as f32), f64::from(p.y as f32), f64::from(p.z as f32));
    }
    made.surfaces.iter_mut().for_each(|s| *s = 0);
    Ok(made)
}

/// The sides of all triangles, each once: corners at one place count as one.
pub(super) fn sides_of(mesh: &Mesh) -> Result<Vec<echoes_kernel::curve::Segment>> {
    let key = |p: Vec3| [p.x, p.y, p.z].map(|x| (x * 1e3).round() as i64);
    let mut seen = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let [a, b] = [t[k], t[(k + 1) % 3]].map(|i| mesh.points[i as usize]);
            seen.entry((key(a).min(key(b)), key(a).max(key(b)))).or_insert((a, b));
        }
    }
    seen.values().map(|&(a, b)| line(a, b)).collect()
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (sides, ball) = (values.count("sides")?, values.number("ball")?);
    let (holes, sink) = (values.count("holes")?, values.number("sink")?);
    let pieces = outline(ball);

    stage.step("Triangle file", "The pivot as a file has it: flat triangles, numbers with 24 bits, no surfaces.");
    let mesh = file(&pieces, sides, holes, sink)?;
    stage.note("Triangles in the file", mesh.triangles.len() as f64, "");
    let shown = placed(&mesh, Vec3::X * -48.0);
    let facets = Body { solid: false, ..flat(&mut stage.shapes, &shown, 1e-6)? };
    stage.show("Mesh from the file", Look::White, facets)?;
    let edges = wires(&mut stage.shapes, &sides_of(&shown)?, 0.22)?;
    stage.mark("Sides of the triangles", edges)?;

    stage.step(
        "Body",
        "Every surface behind the triangles is found with its sizes, and they are joined at exact edges.",
    );
    let made = body(&mut stage.shapes, &mesh, &ToBody::default())?;
    let [planes, cylinders, cones, balls, rings, free] = made.kinds.map(|n| n as f64);
    let holes_number = f64::from(holes);
    stage.proof("Planes found", planes, "", 2.0);
    stage.proof("Cylinders found", cylinders, "", 3.0 + holes_number);
    stage.proof("Cones found", cones, "", 1.0 + holes_number);
    stage.proof("Balls found", balls, "", 1.0);
    stage.proof("Rounded rings found", rings, "", 2.0);
    stage.proof("Faces left flat", free, "", 0.0);
    // Cylinder and countersink of a screw hole.
    let (a, deep) = (HOLE.0, sink - HOLE.0);
    let hole = PI * a * a * (FLANGE.1 - deep) + PI * deep / 3.0 * (a * a + a * sink + sink * sink);
    let expected = turned_volume(&pieces) - holes_number * hole;
    stage.proof("Volume of the body", measure(&stage.shapes, &made.body)?.volume, "mm³", expected);
    stage.note("Farthest corner of the file from the body", made.farthest, "mm");

    stage.step("Surfaces", "The faces of the body by their kind, with the axes that were found.");
    let aside = Vec3::X * 48.0;
    let shift = Matrix { origin: aside, ..Matrix::IDENTITY };
    let mut axes = Vec::new();
    let mut centre = Vec3::ZERO;
    for face in &made.exact.faces {
        match &face.surface {
            Surface::Sphere { frame, radius } => {
                centre = frame.origin;
                stage.proof("Radius of the ball found", *radius, "mm", ball);
            }
            Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
                let at = Vec3::new(frame.origin.x, frame.origin.y, 0.0);
                if !axes.iter().any(|known: &Vec3| (*known - at).length() < 0.01) {
                    axes.push(at);
                }
            }
            _ => {}
        }
    }
    let kinds: [(&str, Look, Is); 5] = [
        ("Planes", Look::Grey, |s| matches!(s, Surface::Plane { .. })),
        ("Cylinders", Look::Blue, |s| matches!(s, Surface::Cylinder { .. })),
        ("Cones", Look::Yellow, |s| matches!(s, Surface::Cone { .. })),
        ("Ball", Look::Red, |s| matches!(s, Surface::Sphere { .. })),
        ("Rings", Look::Green, |s| matches!(s, Surface::Torus { .. })),
    ];
    for (name, look, is) in kinds {
        let mut part = Mesh { points: made.body.mesh.points.clone(), ..Mesh::default() };
        for (t, &s) in made.body.mesh.triangles.iter().zip(&made.body.mesh.surfaces) {
            if is(&stage.shapes.surfaces[s as usize]) {
                part.triangles.push(*t);
                part.surfaces.push(s);
            }
        }
        let part = moved(&mut stage.shapes, &Body { mesh: part, solid: false }, &shift)?;
        stage.show(name, look, part)?;
    }
    let top = centre.z + ball + 10.0;
    let lines: Result<Vec<_>> = axes
        .iter()
        .map(|&at| {
            let high = if at.length() < 0.01 { top } else { FLANGE.1 + 12.0 };
            line(at + aside - Vec3::Z * 8.0, at + aside + Vec3::Z * high)
        })
        .collect();
    let found = wires(&mut stage.shapes, &lines?, 0.7)?;
    stage.mark("Axes found", found)?;

    stage
        .step("Cut open", "A copy of the body without its front half: it is a solid, with exact faces inside and out.");
    let front = block(&mut stage.shapes, Vec3::new(-50.0, -50.0, -10.0), Vec3::new(50.0, 0.0, 100.0))?;
    let half = cut(&stage.shapes, &made.body, &[&front])?;
    let half = moved(&mut stage.shapes, &half, &Matrix { origin: aside * 3.0, ..Matrix::IDENTITY })?;
    stage.show("Body, cut open", Look::Aluminium, half)?;
    Ok(())
}
