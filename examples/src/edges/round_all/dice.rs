// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A set of tumbled dice: polyhedra with four to twenty faces, every edge and corner rolled round.

use super::{painted, steiner};
use crate::draw::block;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3, cut, edge::round_all, measure, moved, solid::half_space, topology,
};
use std::f64::consts::{GOLDEN_RATIO, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "dice",
    name: "Set of tumbled dice",
    about: "Dice with four, six, eight, ten, twelve and twenty faces for a board game. Sharp dice hurt and land badly, so \
            they are tumbled until every edge and every corner is round. One call does that for a whole die, whether three, \
            four or five faces meet in its corners.",
    look_at: "In front each die is painted: white is what is left of its flat faces, red is what the ball made. The same \
              dice in one colour stand behind. The sharp ones can be switched on. Move the radius and watch the corners.",
    variants: &["every outer edge and corner, as rolled over by a ball"],
    settings: &[
        Setting::length("radius", "Radius of all edges and corners", 1.5, 0.5, 2.5),
        Setting::factor("size", "Size of the dice", 1.0, 0.85, 1.3),
    ],
    build,
};

/// How steeply the faces of the die with ten faces look up and down, in degrees.
const STEEP: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (r, size) = (values.number("radius")?, values.number("size")?);
    // Name, distance of the faces from the middle, and the directions in which they look
    let dice = [
        ("4 faces", 5.5, four()),
        ("6 faces", 8.0, six()),
        ("8 faces", 8.5, eight()),
        ("10 faces", 9.0, ten()),
        ("12 faces", 10.5, twelve()),
        ("20 faces", 11.0, twenty()),
    ];
    for (number, (name, inside, normals)) in dice.into_iter().enumerate() {
        let inside = inside * size;
        stage.step(
            format!("Die with {name}"),
            format!("All faces {inside:.1} mm from the middle, then every edge and corner rounded with {r} mm."),
        );
        let normals = lying(&normals);
        let (column, row) = (number % 3, number / 3);
        let place = Vec3::new(36.0 * size * column as f64, -34.0 * size * row as f64, inside);
        let sharp = die(stage, &normals, inside, place)?;
        stage.before(format!("Sharp die, {name}"), sharp.clone())?;
        let faces = topology(&stage.shapes, &sharp)?;
        let round = round_all(&mut stage.shapes, &sharp, &faces, r)?;

        // Steiner: the ball reaches what it reaches from the die with all faces moved inwards by r
        let sizes = measure(&stage.shapes, &sharp)?;
        let mut bend = 0.0;
        for edge in &faces.edges {
            let curve = &edge.curve;
            let middle = curve.curve.point((curve.start + curve.end) / 2.0) - place;
            let beside: Vec<Vec3> =
                normals.iter().copied().filter(|n| (middle.dot(*n) - inside).abs() < 1e-6).collect();
            let turn = beside[0].dot(beside[1]).clamp(-1.0, 1.0).acos();
            bend += 0.5 * (curve.end_point() - curve.start_point()).length() * turn;
        }
        let k = (inside - r) / inside;
        let wanted = steiner(sizes.volume * k.powi(3), sizes.area * k * k, bend * k, r);
        stage.proof(format!("Volume, {name}"), measure(&stage.shapes, &round)?.volume, "mm³", wanted);

        painted(stage, &format!("Die, {name}"), &sharp, &round, Look::White, Look::Red)?;
        let back = Matrix { origin: Vec3::Y * 80.0 * size, ..Matrix::IDENTITY };
        let twin = moved(&mut stage.shapes, &round, &back)?;
        stage.show(format!("Die as it comes out, {name}"), Look::Brass, twin)?;
    }
    Ok(())
}

/// A block from which everything beyond each face is cut away.
fn die(stage: &mut Stage, normals: &[Vec3], inside: f64, place: Vec3) -> Result<Body> {
    let wide = Vec3::new(1.0, 1.0, 1.0) * (4.0 * inside);
    let raw = block(&mut stage.shapes, place - wide, place + wide)?;
    let mut tools = Vec::new();
    for normal in normals {
        let plane = Frame::around(place + *normal * inside, -*normal).unwrap_or(Frame::WORLD);
        tools.push(half_space(&mut stage.shapes, &plane, &[&raw])?);
    }
    cut(&stage.shapes, &raw, &tools.iter().collect::<Vec<_>>())
}

/// The same directions turned so that the first one looks down: then the die lies on that face.
fn lying(normals: &[Vec3]) -> Vec<Vec3> {
    let (from, down) = (normals[0], -Vec3::Z);
    let axis = from.cross(down);
    let (sine, cosine) = (axis.length(), from.dot(down));
    let Some(axis) = axis.unit() else {
        return normals.iter().map(|n| if cosine > 0.0 { *n } else { Vec3::new(n.x, -n.y, -n.z) }).collect();
    };
    normals.iter().map(|n| *n * cosine + axis.cross(*n) * sine + axis * (axis.dot(*n) * (1.0 - cosine))).collect()
}

fn unit(x: f64, y: f64, z: f64) -> Vec3 {
    let long = (x * x + y * y + z * z).sqrt();
    Vec3::new(x / long, y / long, z / long)
}

/// All choices of signs for the parts of a direction that are not 0.
fn signed(x: f64, y: f64, z: f64) -> Vec<Vec3> {
    let signs = |a: f64| if a == 0.0 { vec![0.0] } else { vec![a, -a] };
    let mut all = Vec::new();
    for a in signs(x) {
        for b in signs(y) {
            all.extend(signs(z).into_iter().map(|c| unit(a, b, c)));
        }
    }
    all
}

fn four() -> Vec<Vec3> {
    vec![unit(1.0, 1.0, 1.0), unit(1.0, -1.0, -1.0), unit(-1.0, 1.0, -1.0), unit(-1.0, -1.0, 1.0)]
}

fn six() -> Vec<Vec3> {
    vec![-Vec3::Z, Vec3::Z, Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y]
}

fn eight() -> Vec<Vec3> {
    signed(1.0, 1.0, 1.0)
}

fn ten() -> Vec<Vec3> {
    let (up, out) = (STEEP.to_radians().sin(), STEEP.to_radians().cos());
    let face = |k: u32| {
        let turn = f64::from(k) * PI / 5.0;
        Vec3::new(out * turn.cos(), out * turn.sin(), if k.is_multiple_of(2) { up } else { -up })
    };
    (0..10).map(face).collect()
}

fn twelve() -> Vec<Vec3> {
    [signed(0.0, 1.0, GOLDEN_RATIO), signed(1.0, GOLDEN_RATIO, 0.0), signed(GOLDEN_RATIO, 0.0, 1.0)].concat()
}

fn twenty() -> Vec<Vec3> {
    let narrow = 1.0 / GOLDEN_RATIO;
    [
        signed(1.0, 1.0, 1.0),
        signed(0.0, narrow, GOLDEN_RATIO),
        signed(narrow, GOLDEN_RATIO, 0.0),
        signed(GOLDEN_RATIO, 0.0, narrow),
    ]
    .concat()
}
