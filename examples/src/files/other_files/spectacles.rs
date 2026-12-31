// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Spectacles of which the USD file holds only one half: the other side is the same bodies at mirrored places.

use super::scene::{Material, Model, proofs, shift, show};
use super::usd_text::read;
use crate::draw::{arc, at, border, line, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Shapes, Vec3, cut,
    file::{usd, zip::Archive},
    join, mirror, moved,
    sketch::Border,
    solid::{PathCorners, Pipe, PipeSection, cuboid, pipe},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "spectacles",
    name: "Spectacles for trying on",
    about: "Spectacles as a shop sends them to a phone, where one tries them on with the camera: packed as one USDZ \
            file. Rim, lens, temple, hinge and nose pad are in it once. The other side of the face is the same five \
            bodies at mirrored places, and the lenses are see-through.",
    look_at: "Look at the spectacles from above: the left side is a mirrored place of the right one. Make the lenses \
              wider or the temples longer, or ask for sunglasses: both sides follow.",
    variants: &["USD out"],
    settings: &[
        Setting::length("lens", "Width of a lens", 50.0, 44.0, 56.0),
        Setting::length("bridge", "Width of the bridge", 18.0, 14.0, 22.0),
        Setting::length("temple", "Length of a temple up to the ear", 95.0, 85.0, 110.0),
        Setting::choice("frame", "Frame", &["Black", "Red", "Wood"]),
        Setting::switch("sun", "Sunglasses", false),
    ],
    build,
};

/// Height of a lens, how wide the rim around it is, and its thickness from front to back.
const HIGH: f64 = 38.0;
const RIM: f64 = 3.5;
const THICK: f64 = 4.0;
/// Length of a hinge from the rim to the temple.
const HINGE: f64 = 7.0;
/// Radius of the round corners of a lens.
const ROUND: f64 = 15.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lens, bridge, long) = (values.number("lens")?, values.number("bridge")?, values.number("temple")?);
    let (drawn, rgb) = match values.choice("frame")? {
        "Red" => (Look::Red, [0.6, 0.06, 0.08]),
        "Wood" => (Look::Wood, [0.5, 0.33, 0.18]),
        _ => (Look::Black, [0.04, 0.04, 0.05]),
    };
    let mut model = Model::default();
    let frame = model.material(Material { roughness: 0.25, ..Material::plain("frame", drawn, rgb) });
    let metal = model.material(Material::metal("hinge steel", Look::Steel, [0.7, 0.7, 0.72]));
    let soft = model.material(Material { opacity: 0.6, ..Material::plain("silicone", Look::White, [0.9, 0.9, 0.88]) });
    let glass = if values.is_on("sun")? {
        Material { opacity: 0.8, ..Material::plain("sun lens", Look::Grey, [0.12, 0.13, 0.15]) }
    } else {
        Material { opacity: 0.2, ..Material::plain("clear lens", Look::Clear, [0.93, 0.97, 1.0]) }
    };
    let glass = model.material(Material { roughness: 0.03, ..glass });

    stage.step("One half", format!("A rim with a lens of {lens} x {HIGH} mm, a temple, a hinge and a nose pad."));
    let shapes = &mut stage.shapes;
    // The front stands upright: x to the side, z up, and the face looks along -y
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let near = bridge / 2.0 + RIM;
    let hollow = |by: f64| -> Result<Border> {
        rounded_rectangle(at(near - by, -HIGH / 2.0 - by), at(near + lens + by, HIGH / 2.0 + by), ROUND + by)
    };
    let hole: Border = hollow(0.0)?.iter().rev().zip(100..).map(|((_, piece), k)| (k, piece.reversed())).collect();
    let rim = raise(shapes, &front, &[hollow(RIM)?, hole], THICK)?;
    // A little smaller than its rim, and in the middle of it
    let pane = raise(shapes, &Frame { origin: Vec3::Y * -1.0, ..front }, &[hollow(-0.1)?], 2.0)?;
    let side = near + lens + RIM / 2.0;
    let temple = temple(shapes, long)?;
    let hinge = hinge(shapes, side)?;
    let pad = pad(shapes)?;
    let arm = pad_arm(shapes, near)?;
    let bar = Pipe {
        path: &[arc_over(bridge)],
        section: PipeSection::Round,
        size: 3.0,
        wall: None,
        corners: PathCorners::Cut,
        part: 1.0,
    };
    let bar = pipe(shapes, &bar)?;
    // Room for what is melted into the rim and the pad
    let rim = cut(shapes, &rim, &[&arm, &bar])?;
    let beside = shift(near - 5.2, 8.0, -7.0);
    let pad = moved(shapes, &pad, &beside)?;
    let pad = cut(shapes, &pad, &[&arm])?;

    stage.step("The other half", "The same bodies at places that a mirror in the middle of the face makes.");
    let across = mirror(&Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X })?;
    let bodies = [
        ("Rim", rim, frame, Matrix::IDENTITY),
        ("Lens", pane, glass, Matrix::IDENTITY),
        ("Temple", temple, frame, shift(side, HINGE, 0.0)),
        ("Hinge", hinge, metal, Matrix::IDENTITY),
        ("Nose pad", pad, soft, Matrix::IDENTITY),
        ("Pad arm", arm, metal, Matrix::IDENTITY),
    ];
    for (name, body, look, place) in bodies {
        let part = model.part(name, body, look);
        model.place(part, place);
        model.place(part, place.then(&across));
    }
    let bar = model.part("Bridge", bar, frame);
    model.place(bar, Matrix::IDENTITY);

    stage.step("Pack the USDZ file", "An archive that is not compressed, so that a phone reads the scene in place.");
    let data = usd::write_packed(&model.scene("Spectacles", &stage.shapes))?;
    let start = data.windows(5).position(|five| five == b"#usda").unwrap_or(1);
    stage.proof("Rest of the first byte of the scene by 64", (start % 64) as f64, "", 0.0);
    let archive = Archive::open(&data)?;
    let file = read(&archive.read("Spectacles.usda", data.len())?)?;
    let found = file.found()?;
    proofs(stage, &model, data.len(), &file, &found);
    let mirrored = found.iter().filter(|one| one.place.determinant() < 0.0).count();
    stage.proof("Mirrored places in the file", mirrored as f64, "", 6.0);

    stage.step("Show what the file holds", "Every body at the places that the file gives.");
    let names: Vec<&str> = model.parts.iter().map(|part| part.name).collect();
    show(stage, &model, &found, &names)
}

/// A small block behind the rim with an upright pin at its end, where the temple folds.
fn hinge(shapes: &mut Shapes, side: f64) -> Result<Body> {
    let place = Frame { origin: Vec3::new(side, HINGE / 2.0, 0.0), ..Frame::WORLD };
    let body = cuboid(shapes, &place, Vec3::new(3.0, HINGE, 5.0))?;
    let pin = |z: f64| Vec3::new(side, HINGE - 2.8, z);
    let pin = rod(shapes, pin(-3.5), pin(3.5), 2.2)?;
    join(shapes, &[&body, &pin])
}

/// A bar that runs back to the ear and bends down behind it, 3 mm thick and 5 mm high. It begins at the origin.
fn temple(shapes: &mut Shapes, long: f64) -> Result<Body> {
    // Seen from the side, x runs back and y up. Both edges bend around one point below the end of the straight piece.
    let (half, round, bend) = (2.5, 30.0, PI / 3.5);
    let centre = at(long, -round);
    let on = |radius: f64, angle: f64| centre + at(angle.cos(), angle.sin()) * radius;
    let (from, to) = (PI / 2.0, PI / 2.0 - bend);
    let way = at(to.sin(), -to.cos()) * 25.0;
    let [low, high] = [on(round - half, to), on(round + half, to)];
    let tip = (low + high) / 2.0 + way;
    let outline = border([
        line(at(0.0, -half), at(long, -half))?,
        arc(centre, round - half, from, to),
        line(low, low + way)?,
        arc(tip, half, to - PI, to),
        line(high + way, high)?,
        arc(centre, round + half, to, from),
        line(at(long, half), at(0.0, half))?,
        line(at(0.0, half), at(0.0, -half))?,
    ]);
    let place = Frame { origin: Vec3::X * -1.5, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
    raise(shapes, &place, &[outline], 3.0)
}

/// A soft oval with a round rim, leaning against the nose. Its middle is the origin.
fn pad(shapes: &mut Shapes) -> Result<Body> {
    let (sin, cos) = 0.45f64.sin_cos();
    let z = Vec3::new(cos, -sin, 0.0);
    let place = Frame { origin: z * -1.5, x: Vec3::new(sin, cos, 0.0), y: Vec3::Z, z };
    raise(shapes, &place, &[rounded_rectangle(at(-3.5, -7.0), at(3.5, 7.0), 3.4)?], 3.0)
}

/// The wire from the back of the rim to the nose pad.
fn pad_arm(shapes: &mut Shapes, near: f64) -> Result<Body> {
    rod(shapes, Vec3::new(near - 2.0, -1.0, -7.0), Vec3::new(near - 4.6, 7.6, -7.0), 0.7)
}

/// The middle line of the bridge: a flat arch from rim to rim.
fn arc_over(bridge: f64) -> echoes_kernel::curve::Segment {
    // Its ends lie 1.5 mm inside of the rims, 5 mm above their middle, and it rises 4 mm
    let (half, rise) = (bridge / 2.0 + 1.5, 4.0);
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let angle = (half / radius).asin();
    let centre = Vec3::new(0.0, -THICK / 2.0, 5.0 + rise - radius);
    let frame = Frame { origin: centre, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let curve = echoes_kernel::curve::Curve::Circle { frame, radius };
    echoes_kernel::curve::Segment { curve, start: PI / 2.0 - angle, end: PI / 2.0 + angle }
}
