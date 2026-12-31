// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A skateboard as components in components: a truck stands twice in the board, a wheel twice in each truck.

use super::scene::{Material, Model, proofs, shift, show, turned};
use super::skateboard_parts::{DECK, TRACK, UNDER, WIDE, deck, nut, truck};
use super::usd_text::read;
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Error, Matrix, Result, Vec3,
    file::{Assembly, Use, usd},
    topology, turn,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "skateboard",
    name: "Skateboard in components",
    about: "A skateboard for a film scene. The USD file keeps its build: the board has two trucks, each truck has two \
            wheels, and each wheel a tyre, two bearings and a nut. Every one of these groups has a name and a place, so \
            that somebody can turn a wheel or take a truck away. The tape on the deck is one face with its own look.",
    look_at: "Raise the deck to see the trucks below it: only the place of one group changes in the file. The notes \
              count the groups, the bodies that stand in the scene and the few meshes that are stored for them.",
    variants: &["USD out"],
    settings: &[
        Setting::length("apart", "Deck raised by", 45.0, 0.0, 90.0),
        Setting::length("wheel", "Radius of a wheel", 27.0, 25.0, 32.0),
        Setting::length("base", "Distance between the axles", 360.0, 320.0, 400.0),
        Setting::choice("colour", "Colour of the tyres", &["Yellow", "Red", "Green"]),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (apart, radius, base) = (values.number("apart")?, values.number("wheel")?, values.number("base")?);
    let (drawn, rgb) = match values.choice("colour")? {
        "Red" => (Look::Red, [0.75, 0.1, 0.08]),
        "Green" => (Look::Green, [0.15, 0.55, 0.25]),
        _ => (Look::Yellow, [0.95, 0.75, 0.15]),
    };
    let mut model = Model::default();
    let maple = model.material(Material::plain("maple", Look::Wood, [0.78, 0.58, 0.36]));
    let tape = model.material(Material { roughness: 1.0, ..Material::plain("grip tape", Look::Black, [0.03; 3]) });
    let alloy = model.material(Material::metal("cast alloy", Look::Aluminium, [0.75, 0.76, 0.78]));
    let steel = model.material(Material::metal("steel", Look::Steel, [0.6, 0.61, 0.63]));
    let rubber = model.material(Material { roughness: 0.4, ..Material::plain("tyre", drawn, rgb) });

    stage.step("The deck", format!("{WIDE} mm wide and {DECK} mm thick, with nose and tail bent up."));
    let shapes = &mut stage.shapes;
    let deck = deck(shapes)?;
    let faces = topology(shapes, &deck)?.faces;
    // The tape lies on all faces that look up
    let up = |face: &echoes_kernel::Face| {
        face.triangles.iter().all(|t| {
            let [a, b, c] = deck.mesh.triangles[*t as usize].map(|corner| deck.mesh.points[corner as usize]);
            (b - a).cross(c - a).unit().is_some_and(|n| n.z > 0.5)
        })
    };
    let taped: Vec<(u32, usize)> = (0..).zip(&faces).filter(|(_, face)| up(face)).map(|(k, _)| (k, tape)).collect();

    stage.step("Truck and wheel", "A plate with a cast hanger around the axle; a tyre, two bearings and a nut.");
    let shapes = &mut stage.shapes;
    let truck = truck(shapes)?;
    let axle = rod(shapes, Vec3::Y * -(TRACK + 27.0), Vec3::Y * (TRACK + 27.0), 4.0)?;
    // A wheel turns around z here, and its middle is the origin
    let (r, w) = (radius, 17.0);
    let tyre = [(11.2, -9.0), (r - 8.0, -9.0), (r - 5.0, -w), (r - 1.5, -w), (r, -w + 4.0), (r, w - 4.0), (r - 1.5, w)];
    let tyre = [&tyre[..], &[(r - 5.0, w), (r - 8.0, 9.0), (11.2, 9.0)]].concat();
    let tyre = turned(shapes, &tyre)?;
    let bearing = turned(shapes, &[(4.2, -3.5), (11.0, -3.5), (11.0, 3.5), (4.2, 3.5)])?;
    let nut = nut(shapes)?;

    let parts = [
        ("Deck", deck, maple),
        ("Truck", truck, alloy),
        ("Axle", axle, steel),
        ("Tyre", tyre, rubber),
        ("Bearing", bearing, steel),
        ("Nut", nut, steel),
    ];
    let [deck, truck, axle, tyre, bearing, nut] = parts.map(|(name, body, look)| model.part(name, body, look));
    model.parts[deck].faces = taped;

    stage.step("Groups in groups", "The board holds the deck and two trucks, the second one turned round.");
    let mut assembly = Assembly::new("Skateboard");
    assembly.components.extend(["Deck", "Truck", "Wheel", "Bearing"].map(String::from));
    // The place of each group in the whole scene
    let mut places = vec![Matrix::IDENTITY];
    let mut group = |name: String, component: usize, around: usize, place: Matrix| {
        places.push(place.then(&places[around]));
        assembly.uses.push(Use { name, component, around: Some(around), place });
        (assembly.uses.len() - 1, places[places.len() - 1])
    };
    let up = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
    let mut items = Vec::new();
    let (own, there) = group("Deck".into(), 1, 0, shift(0.0, 0.0, radius + UNDER + apart));
    items.push((own, deck, there));
    for (end, x, angle) in [("front", base / 2.0, 0.0), ("back", -base / 2.0, PI)] {
        let place = turn(&up, angle)?.then(&shift(x, 0.0, radius));
        let (own, there) = group(format!("Truck, {end}"), 2, 0, place);
        items.extend([(own, truck, there), (own, axle, there)]);
        for (side, y, way) in [("left", TRACK, -FRAC_PI_2), ("right", -TRACK, FRAC_PI_2)] {
            // The outer side of the wheel is its upper one while it lies
            let lying = turn(&Axis { origin: Vec3::ZERO, direction: Vec3::X }, way)?;
            let (own, there) = group(format!("Wheel, {end} {side}"), 3, own, lying.then(&shift(0.0, y, 0.0)));
            items.push((own, tyre, there));
            for (which, z) in [("inner", -5.0), ("outer", 5.0)] {
                let (seat, there) = group(format!("Bearing, {which}"), 4, own, shift(0.0, 0.0, z));
                items.push((seat, bearing, there));
            }
            items.push((own, nut, there));
        }
    }
    for (_, part, there) in &items {
        model.place(*part, *there);
    }
    assembly.items = items.iter().map(|item| item.0).collect();

    stage.step("Write the USD file", "Each group with its name and place, and each body stored once.");
    let data = usd::write_assembly(&model.scene("Skateboard", &stage.shapes), &assembly)?;
    let file = read(&data)?;
    let found = file.found()?;
    proofs(stage, &model, data.len(), &file, &found);
    let tyres: Vec<_> = found.iter().filter(|one| one.names.last().is_some_and(|name| name == "Tyre")).collect();
    let named = tyres.iter().filter(|one| one.names[1].starts_with("Truck") && one.names[2].starts_with("Wheel"));
    stage.proof("Tyres in a wheel in a truck", named.count() as f64, "", 4.0);
    let far = |a: usize, b: usize| (tyres[a].place.origin - tyres[b].place.origin).length();
    if tyres.len() != 4 {
        return Err(Error::argument("a skateboard has four wheels"));
    }
    stage.proof("From the front to the back left wheel, across", far(0, 2), "mm", base.hypot(2.0 * TRACK));

    stage.step("Show what the file holds", "Every body where the places of all groups around it bring it.");
    show(stage, &model, &found, &["Deck", "Truck", "Axle", "Tyre", "Bearing", "Nut"])?;
    let taped = found.iter().find(|one| one.names.last().is_some_and(|name| name == "Deck"));
    let taped = taped.ok_or_else(|| Error::argument("the file has no deck"))?;
    let (body, look) = (&model.parts[deck].body, &taped.looks[0]);
    let sheet = super::lighthouse::skin(body, &look.1);
    // 0.2 mm above the wood, so that one sees it
    let sheet = echoes_kernel::moved(&mut stage.shapes, &sheet, &taped.place.then(&shift(0.0, 0.0, 0.2)))?;
    stage.show("Grip tape", Look::Black, sheet)
}
