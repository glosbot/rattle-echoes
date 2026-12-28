// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A phone case made from the skin of the phone itself, a small gap away.

use crate::draw::{at, block, level, raise, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Matrix, Result, Topology, Vec3, cut,
    edge::{Bevel, BevelSize, chamfer},
    join, measure, moved, scale,
    surface::{offset, thicken},
    topology, turn,
};
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

pub(super) const EXAMPLE: Example = Example {
    key: "phone_case",
    name: "Phone case",
    about: "A case that fits because it is made from the phone. The back, the sides and the bevelled edges of the phone \
            are taken as one surface and moved outwards by a small gap. The wall of the case is then added to that \
            surface.",
    look_at: "Back left is the phone in its moved skin, shown as clear plastic. Back right is the case, turned to show \
              the inside. In front is a slice through phone and case, drawn larger: look at the gap. Change it.",
    variants: &["flat and round faces, several that meet"],
    settings: &[
        Setting::length("gap", "Gap between phone and case", 2.0, 0.5, 4.0),
        Setting::length("wall", "Wall of the case", 2.5, 1.5, 4.0),
        Setting::length("edge", "Bevel on the phone's edges", 2.5, 1.0, 3.5),
    ],
    build,
};

/// Length, width and thickness of the phone, and the radius of its corners seen from above.
const SIZE: Vec3 = Vec3::new(140.0, 70.0, 9.0);
const CORNER: f64 = 12.0;

/// The area of the skin `d` outside the phone: the flat back, two rings of bevel and the walls. Where two faces
/// meet at 45 degrees, each new one goes on by `d * tan(22.5 degrees)` until they cross. At the screen there is no
/// second face, so that border goes straight out from its bevel.
fn skin_area(d: f64, edge: f64) -> f64 {
    let on = d * (PI / 8.0).tan();
    let straight = 2.0 * (SIZE.x + SIZE.y - 4.0 * CORNER);
    let around = |out: f64| straight + 2.0 * PI * (CORNER + out);
    let inner = CORNER - edge + on;
    let flat = (SIZE.x - 2.0 * (edge - on)) * (SIZE.y - 2.0 * (edge - on)) - (4.0 - PI) * inner * inner;
    let slant = edge * SQRT_2;
    let middle = -edge / 2.0 + d / SQRT_2;
    let back = (slant + 2.0 * on) * around(middle);
    let front = (slant + on) * around(middle + on / (2.0 * SQRT_2));
    flat + back + front + (SIZE.z - 2.0 * edge + 2.0 * on) * around(d)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (gap, wall, edge) = (values.number("gap")?, values.number("wall")?, values.number("edge")?);
    let (half_x, half_y) = (SIZE.x / 2.0, SIZE.y / 2.0);

    stage.step("Phone", "A slab of 140 x 70 x 9 mm with round corners and bevelled edges. It lies on its screen.");
    let outline = rounded_rectangle(at(-half_x, -half_y), at(half_x, half_y), CORNER)?;
    let slab = raise(&mut stage.shapes, &level(0.0), &[outline], SIZE.z)?;
    let parts = topology(&stage.shapes, &slab)?;
    let level_at = |z: f64, p: Vec3| (p.z - z).abs() < 1e-6;
    let rims: Vec<u32> = (0..)
        .zip(&parts.edges)
        .filter(|(_, e)| {
            let middle = e.curve.curve.point((e.curve.start + e.curve.end) / 2.0);
            level_at(0.0, middle) || level_at(SIZE.z, middle)
        })
        .map(|(number, _)| number)
        .collect();
    let bevel = Bevel { edges: rims, size: BevelSize::Equal(edge) };
    let phone = chamfer(&mut stage.shapes, &slab, &parts, &[bevel])?;

    stage.step(
        "Skin at the gap",
        format!("All faces but the screen, moved {gap} mm outwards. Flat and round faces stay joined."),
    );
    let faces = topology(&stage.shapes, &phone)?;
    let back = not_screen(&phone, &faces);
    let skin = offset(&mut stage.shapes, &phone, &faces, &back, gap)?;
    stage.proof("Area of the skin at the gap", measure(&stage.shapes, &skin)?.area, "mm²", skin_area(gap, edge));

    stage.step("Wall", format!("The skin is thickened by {wall} mm, away from the phone. That is the case."));
    let shell = thicken(&mut stage.shapes, &skin, wall, false)?;
    // The area grows with the square of the distance at most, so Simpson's rule is exact
    let holds = [(0.0, 1.0), (0.5, 4.0), (1.0, 1.0)].map(|(s, k)| k * skin_area(gap + s * wall, edge));
    let holds = holds.iter().sum::<f64>() * wall / 6.0;
    stage.proof("Plastic in the case before the openings", measure(&stage.shapes, &shell)?.volume, "mm³", holds);
    stage.before("Case without openings", shell.clone())?;

    stage.step("Openings", "A window for the camera, a slot for the plug, sound holes and two slots for the keys.");
    let case = openings(stage, &shell)?;

    stage.step(
        "Side by side",
        "The phone in its skin, the case turned over, and a slice through both, 2.5 times as large.",
    );
    let phone_parts = phone_details(stage, &phone)?;
    let back_row = |x: f64| Matrix { origin: Vec3::new(x, 105.0, 0.0), ..Matrix::IDENTITY };
    for (name, look, part) in &phone_parts {
        let placed = moved(&mut stage.shapes, part, &back_row(-78.0))?;
        stage.show(*name, *look, placed)?;
    }
    let placed = moved(&mut stage.shapes, &skin, &back_row(-78.0))?;
    stage.show("Skin at the gap", Look::Clear, placed)?;

    let over = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, PI)?;
    let lift = Vec3::new(78.0, 105.0, SIZE.z + gap + wall);
    let turned = moved(&mut stage.shapes, &case, &Matrix { origin: lift, ..over })?;
    stage.show("Case, turned over", Look::Blue, turned)?;

    let quarter = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::Z }, FRAC_PI_2)?;
    let large = scale(Vec3::ZERO, 2.5)?;
    let pieces = [("Case, sliced", Look::Blue, &case), ("Phone, sliced", Look::Steel, &phone)];
    for (name, look, body) in pieces {
        let slice = slice(stage, body)?;
        // Stands the slice with its cut face to the front, lowest point on the table. Only flat faces can be enlarged
        // this much, and the middle of the phone has no others
        let turned = moved(&mut stage.shapes, &slice, &quarter)?;
        let grown = moved(&mut stage.shapes, &turned, &large)?;
        let place = Vec3::new(0.0, -60.0, 2.5 * (gap + wall));
        let grown = moved(&mut stage.shapes, &grown, &Matrix { origin: place, ..Matrix::IDENTITY })?;
        stage.show(name, look, grown)?;
    }
    stage.note("Outer length of the case", SIZE.x + 2.0 * (gap + wall), "mm");
    Ok(())
}

/// Every face that does not lie in the plane of the screen.
fn not_screen(phone: &Body, faces: &Topology) -> Vec<u32> {
    let on_screen = |triangle: &u32| {
        phone.mesh.triangles[*triangle as usize].iter().all(|p| phone.mesh.points[*p as usize].z.abs() < 1e-6)
    };
    let kept = (0..).zip(&faces.faces).filter(|(_, face)| !face.triangles.iter().all(on_screen));
    kept.map(|(number, _)| number).collect()
}

fn openings(stage: &mut Stage, shell: &Body) -> Result<Body> {
    let shapes = &mut stage.shapes;
    // The camera window goes through the back only
    let window = rounded_rectangle(at(24.0, -1.0), at(60.0, 29.0), 8.0)?;
    let window = raise(shapes, &level(SIZE.z - 1.0), &[window], 20.0)?;
    let plug = block(shapes, Vec3::new(60.0, -8.0, 1.5), Vec3::new(90.0, 8.0, 7.5))?;
    let mut tools = vec![window, plug];
    for y in [-21.0, -15.0, 15.0, 21.0] {
        tools.push(block(shapes, Vec3::new(60.0, y - 1.5, 2.5), Vec3::new(90.0, y + 1.5, 6.5))?);
    }
    for (from, to) in [(-30.0, -4.0), (8.0, 22.0)] {
        tools.push(block(shapes, Vec3::new(from, -50.0, 2.0), Vec3::new(to, -25.0, 7.0))?);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    cut(shapes, shell, &tools)
}

/// The phone with its camera and keys, each with a name and a look.
fn phone_details(stage: &mut Stage, phone: &Body) -> Result<Vec<(&'static str, Look, Body)>> {
    let shapes = &mut stage.shapes;
    let island = rounded_rectangle(at(28.0, 2.0), at(56.0, 26.0), 6.0)?;
    let island = raise(shapes, &level(SIZE.z), &[island], 0.6)?;
    let mut rings = Vec::new();
    let mut glass = Vec::new();
    for (x, y, r) in [(36.0, 9.0, 5.0), (36.0, 19.0, 4.0), (48.0, 14.0, 5.5)] {
        let ring = [crate::draw::circle(at(x, y), r), crate::draw::round_hole(at(x, y), r - 1.4)];
        rings.push(raise(shapes, &level(SIZE.z + 0.6), &ring, 0.7)?);
        let lens = crate::draw::circle(at(x, y), r - 1.4);
        glass.push(raise(shapes, &level(SIZE.z + 0.6), &[lens], 0.4)?);
    }
    let mut keys = Vec::new();
    for (from, to) in [(-27.0, -7.0), (10.0, 20.0)] {
        let (low, high) = (Vec3::new(from, -SIZE.y / 2.0 - 0.4, 3.2), Vec3::new(to, -SIZE.y / 2.0, 5.8));
        keys.push(block(shapes, low, high)?);
    }
    let rings: Vec<&Body> = rings.iter().collect();
    let glass: Vec<&Body> = glass.iter().collect();
    let keys: Vec<&Body> = keys.iter().collect();
    Ok(vec![
        ("Phone", Look::Steel, phone.clone()),
        ("Camera plate", Look::Black, island),
        ("Lens rings", Look::Aluminium, join(shapes, &rings)?),
        ("Lenses", Look::Black, join(shapes, &glass)?),
        ("Keys", Look::Black, join(shapes, &keys)?),
    ])
}

/// A piece of 10 mm out of the middle, across the length.
fn slice(stage: &mut Stage, body: &Body) -> Result<Body> {
    let shapes = &mut stage.shapes;
    let (far, high) = (Vec3::new(200.0, 100.0, 100.0), Vec3::new(1.0, 100.0, 100.0));
    let left = block(shapes, Vec3::new(-far.x, -far.y, -far.z), Vec3::new(-3.0, high.y, high.z))?;
    let right = block(shapes, Vec3::new(7.0, -far.y, -far.z), far)?;
    cut(shapes, body, &[&left, &right])
}
