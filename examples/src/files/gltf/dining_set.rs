// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A dining table with chairs: the chairs are not bodies of their own, but legs, seats and slats used again and again.

use super::back::read;
use super::{Material, Model, turned};
use crate::draw::{at, block, level, raise, rod, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Matrix, Result, Vec3,
    solid::{End, cone},
    turn,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "dining_set",
    name: "Table and chairs",
    about: "A dining table and its chairs written as one GLB file with a wooden, a coloured and a steel look. The \
            file stores one chair leg, one back post, one slat and one seat; each chair is made of places of those. \
            The furniture on screen is put where the matrices read from the file say.",
    look_at: "Add chairs: the file gets more places, not more bodies. Choose another colour: only one look changes. \
              The notes count what is in the file.",
    variants: &["write"],
    settings: &[
        Setting::count("chairs", "Chairs", 6, 2, 6),
        Setting::length("table", "Length of the table", 1400.0, 1200.0, 1800.0),
        Setting::choice("colour", "Colour of the seats", &["Red", "Blue", "Green"]),
    ],
    build,
};

/// Height and width of the table, and of a chair its seat and its width.
const HIGH: f64 = 740.0;
const DEEP: f64 = 800.0;
const SEAT: f64 = 450.0;
const CHAIR: f64 = 420.0;
/// How far up the back of a chair reaches.
const BACK: f64 = 940.0;
/// How far the middle of a chair stands from the edge of the table.
const OUT: f64 = 150.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let chairs = values.count("chairs")?;
    let long = values.number("table")?;
    let choice = values.choice("colour")?;
    let mut model = Model::default();

    stage.step("Looks", format!("Oiled wood, painted {} seats and brushed steel.", choice.to_lowercase()));
    let wood = model.material(Material {
        name: "oak",
        drawn: Look::Wood,
        rgb: [0.72, 0.52, 0.3],
        opacity: 1.0,
        metalness: 0.0,
        roughness: 0.55,
    });
    let (drawn, rgb) = match choice {
        "Red" => (Look::Red, [0.7, 0.12, 0.1]),
        "Blue" => (Look::Blue, [0.12, 0.3, 0.65]),
        _ => (Look::Green, [0.15, 0.5, 0.25]),
    };
    let paint = model.material(Material { name: "paint", drawn, rgb, opacity: 1.0, metalness: 0.0, roughness: 0.35 });
    let steel = model.material(Material {
        name: "steel",
        drawn: Look::Steel,
        rgb: [0.6, 0.62, 0.65],
        opacity: 1.0,
        metalness: 1.0,
        roughness: 0.3,
    });

    stage.step("Bodies", "Each piece of the table and the chairs once, standing at the origin.");
    let shapes = &mut stage.shapes;
    let v = Vec3::new;
    let outline = rounded_rectangle(at(-long / 2.0, -DEEP / 2.0), at(long / 2.0, DEEP / 2.0), 60.0)?;
    let top = raise(shapes, &level(HIGH - 40.0), &[outline], 40.0)?;
    let foot = End { centre: Vec3::ZERO, radius: 22.0 };
    let table_leg = cone(shapes, foot, End { centre: v(0.0, 0.0, HIGH - 40.0), radius: 36.0 })?;
    let chair_leg =
        cone(shapes, End { centre: Vec3::ZERO, radius: 14.0 }, End { centre: v(0.0, 0.0, SEAT - 40.0), radius: 20.0 })?;
    let outline = rounded_rectangle(at(-CHAIR / 2.0, -CHAIR / 2.0), at(CHAIR / 2.0, CHAIR / 2.0), 40.0)?;
    let seat = raise(shapes, &level(SEAT - 40.0), &[outline], 40.0)?;
    let post = rod(shapes, v(0.0, 0.0, SEAT), v(0.0, 0.0, BACK), 17.0)?;
    let slat = block(shapes, v(-158.0, -9.0, -30.0), v(158.0, 9.0, 30.0))?;
    let (low, high) = (HIGH, HIGH + 70.0);
    let bowl =
        turned(shapes, &[(0.0, low), (70.0, low), (150.0, high), (142.0, high), (66.0, low + 6.0), (0.0, low + 6.0)])?;
    let top = model.part("Table top", top, wood);
    let table_leg = model.part("Table leg", table_leg, wood);
    let chair_leg = model.part("Chair leg", chair_leg, wood);
    let post = model.part("Back post", post, wood);
    let slat = model.part("Back slat", slat, wood);
    let seat = model.part("Seat", seat, paint);
    let bowl = model.part("Bowl", bowl, steel);

    stage.step("Places", format!("A table for {chairs}: along the long sides first, then at the ends."));
    let shift = |to: Vec3| Matrix { origin: to, ..Matrix::IDENTITY };
    let corner = |x: f64, y: f64| [(x, y), (-x, y), (-x, -y), (x, -y)];
    model.place(top, Matrix::IDENTITY);
    model.place(bowl, Matrix::IDENTITY);
    for (x, y) in corner(long / 2.0 - 80.0, DEEP / 2.0 - 80.0) {
        model.place(table_leg, shift(v(x, y, 0.0)));
    }
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    // Each place: where the chair stands and how it is turned. A chair at the origin looks along -y.
    let near = long / 4.0;
    let side = DEEP / 2.0 + OUT;
    let end = long / 2.0 + OUT;
    let places = [
        (v(-near, -side, 0.0), PI),
        (v(near, side, 0.0), 0.0),
        (v(near, -side, 0.0), PI),
        (v(-near, side, 0.0), 0.0),
        (v(end, 0.0, 0.0), -FRAC_PI_2),
        (v(-end, 0.0, 0.0), FRAC_PI_2),
    ];
    for (to, angle) in &places[..chairs as usize] {
        let chair = turn(&up, *angle)?.then(&shift(*to));
        for (x, y) in corner(CHAIR / 2.0 - 45.0, CHAIR / 2.0 - 45.0) {
            model.place(chair_leg, shift(v(x, y, 0.0)).then(&chair));
        }
        model.place(seat, chair);
        for x in [-150.0, 150.0] {
            model.place(post, shift(v(x, CHAIR / 2.0 - 30.0, 0.0)).then(&chair));
        }
        for z in [600.0, 720.0, 870.0] {
            model.place(slat, shift(v(0.0, CHAIR / 2.0 - 30.0, z)).then(&chair));
        }
    }

    stage.step("Write the GLB file", "The bodies, their looks and the places, then everything is read back.");
    let data = model.write("Table and chairs", &stage.shapes)?;
    let file = read(&data)?;
    file.proofs(stage, &model)?;
    let [low, high] = file.bounds()?;
    // Chairs at the ends stick out furthest; with two chairs the table does.
    let reach = if chairs > 4 { end + CHAIR / 2.0 } else { long / 2.0 };
    let left = if chairs > 5 { end + CHAIR / 2.0 } else { long / 2.0 };
    stage.proof("Length of the whole set in the file", high.x - low.x, "mm", reach + left);
    stage.proof("Height of the whole set in the file", high.z - low.z, "mm", BACK);

    stage.step("Show what the file holds", "Every body at the places read from the file.");
    file.show(stage, &model)
}
