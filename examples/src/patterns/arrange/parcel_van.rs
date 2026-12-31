// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A delivery van and its trailer, loaded with cartons of six sizes by packing boxes into two containers.

use crate::draw::{at, block, polygon, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Matrix, Result, Vec3,
    arrange::{Arrangement, Box3, Container, Packing, Poses, arrange_boxes},
    cut, join, measure, moved,
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "parcel_van",
    name: "Delivery van with a trailer",
    about: "Cartons of six sizes are packed into the cargo room of a van, and what finds no room there goes into the \
            trailer. Every carton stands on the floor or on others, nothing stands on the glassware, and between \
            neighbours a gap stays free. What finds no room waits on the road behind.",
    look_at: "The near walls are low, so that you see the load. Raise the number of cartons until the trailer fills, \
              widen the gap, or let the cartons lie on their sides.",
    variants: &["outlines or boxes packed on a plane or in a box, with a gap"],
    settings: &[
        Setting::factor("load", "Cartons, as a share of the order", 0.9, 0.6, 1.15),
        Setting::length("gap", "Gap between cartons and to the walls", 10.0, 2.0, 20.0),
        Setting::switch("lie", "Cartons may lie on their sides", false),
        Setting::switch("fragile", "Nothing stands on the glassware", true),
    ],
    build,
};

/// The inner sizes of the van and of the trailer, and where the trailer's room begins.
const VAN: Vec3 = Vec3::new(2200.0, 1400.0, 1150.0);
const TRAILER: Vec3 = Vec3::new(1400.0, 1200.0, 800.0);
const HITCH: Vec3 = Vec3::new(2750.0, 100.0, 0.0);
/// The tape: its width, the depth of the groove it lies in, and how far it goes down the ends.
const TAPE: f64 = 70.0;
const SUNK: f64 = 3.0;
const FLAP: f64 = 90.0;

/// Name, sizes, number in the order, colour, whether it has hand holes.
type Kind = (&'static str, Vec3, u32, Look, bool);
const KINDS: [Kind; 6] = [
    ("Large carton", Vec3::new(600.0, 400.0, 400.0), 12, Look::Wood, true),
    ("Medium carton", Vec3::new(400.0, 350.0, 300.0), 22, Look::Copper, false),
    ("Small carton", Vec3::new(300.0, 250.0, 200.0), 18, Look::Yellow, false),
    ("Long carton", Vec3::new(1100.0, 250.0, 200.0), 5, Look::Green, false),
    ("Deep carton", Vec3::new(500.0, 500.0, 450.0), 6, Look::Blue, true),
    ("Glassware", Vec3::new(450.0, 350.0, 300.0), 6, Look::White, false),
];
/// The half width and the radius of a hand hole, and how deep it goes.
const HOLD: (f64, f64, f64) = (40.0, 22.0, 30.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (load, gap) = (values.number("load")?, values.number("gap")?);
    let poses = if values.is_on("lie")? { Poses::All } else { Poses::Upright };
    let fragile = values.is_on("fragile")?;

    stage.step("Van and trailer", "Two cargo rooms: 2200 x 1400 x 1150 mm in the van, 1400 x 1200 x 800 mm behind it.");
    vehicles(stage)?;

    stage.step("Pack", "The cartons go into the van first; only what finds no room there goes into the trailer.");
    let boxes: Vec<Box3> = KINDS
        .iter()
        .map(|&(name, size, count, ..)| {
            let count = (f64::from(count) * load).round() as u32;
            Box3 { size, count, poses, fragile: fragile && name == "Glassware" }
        })
        .collect();
    let rooms = [VAN, TRAILER].map(|size| Container { size, count: 1, open: None });
    let packed = arrange_boxes(&boxes, &rooms, &Packing { gap, wall: gap, support: 0.75 })?;

    stage.step("Load", "Every carton gets its tape and, where it is large, hand holes, and is moved to its place.");
    cartons(stage, &packed)?;

    let van = packed.containers.iter().position(|c| c.kind == 0);
    let inside = |here: Option<usize>| packed.placed.iter().filter(|p| Some(p.container) == here).count() as f64;
    let trailer = packed.containers.iter().position(|c| c.kind == 1);
    stage.note("Cartons in the van", inside(van), "");
    stage.note("Cartons in the trailer", inside(trailer), "");
    for filled in &packed.containers {
        let name = if filled.kind == 0 { "Van filled" } else { "Trailer filled" };
        stage.note(name, 100.0 * filled.share, "");
    }
    let ordered: f64 = boxes.iter().map(|b| f64::from(b.count)).sum();
    stage.proof("Cartons placed and left", (packed.placed.len() + packed.left.len()) as f64, "", ordered);
    Ok(())
}

/// The cartons of each kind are made once, at the origin, and then moved to where the packing puts them.
fn cartons(stage: &mut Stage, packed: &Arrangement) -> Result<()> {
    let (mut tapes, mut red, mut volume, mut expected) = (Vec::new(), Vec::new(), 0.0, 0.0);
    let ground = -670.0;
    for (number, &(name, size, _, look, holds)) in KINDS.iter().enumerate() {
        let (carton, tape, formula) = carton(stage, size, holds)?;
        let mine = packed.placed.iter().filter(|p| p.item == number).map(|p| {
            let start = if packed.containers[p.container].kind == 0 { Vec3::ZERO } else { HITCH };
            (p.copy, p.place.then(&Matrix { origin: start, ..Matrix::IDENTITY }))
        });
        // What found no room waits on the ground behind the trailer.
        let left = packed.left.iter().filter(|l| l.0 == number).map(|l| {
            let spot = Vec3::new(4500.0 + f64::from(l.1 % 4) * 1150.0, number as f64 * 560.0 - 500.0, ground);
            (l.1, Matrix { origin: spot, ..Matrix::IDENTITY })
        });
        for (copy, place) in mine.chain(left).collect::<Vec<_>>() {
            let body = moved(&mut stage.shapes, &carton, &place)?;
            volume += measure(&stage.shapes, &body)?.volume;
            expected += formula;
            stage.show(format!("{name} {}", copy + 1), look, body)?;
            let strip = moved(&mut stage.shapes, &tape, &place)?;
            if name == "Glassware" { red.push(strip) } else { tapes.push(strip) }
        }
    }
    stage.show("Tape", Look::Grey, together(&tapes)?)?;
    stage.show("Tape on the glassware", Look::Red, together(&red)?)?;
    stage.proof("Volume of all cartons", volume, "mm³", expected);
    Ok(())
}

/// A carton at the origin with the groove for its tape, the tape half a millimetre below its faces, and the volume of
/// the carton by formula.
fn carton(stage: &mut Stage, size: Vec3, holds: bool) -> Result<(Body, Body, f64)> {
    let (l, w, h) = (size.x, size.y, size.z);
    let y = (w - TAPE) / 2.0;
    let whole = block(&mut stage.shapes, Vec3::ZERO, size)?;
    let top = block(&mut stage.shapes, Vec3::new(-5.0, y, h - SUNK), Vec3::new(l + 5.0, y + TAPE, h + 5.0))?;
    let front = block(&mut stage.shapes, Vec3::new(-5.0, y, h - FLAP), Vec3::new(SUNK, y + TAPE, h + 5.0))?;
    let back = block(&mut stage.shapes, Vec3::new(l - SUNK, y, h - FLAP), Vec3::new(l + 5.0, y + TAPE, h + 5.0))?;
    let mut body = cut(&stage.shapes, &whole, &[&top, &front, &back])?;
    let mut volume = l * w * h - TAPE * SUNK * (l + 2.0 * (FLAP - SUNK));
    if holds {
        let (half, r, deep) = HOLD;
        let (low, high) = (at(w / 2.0 - half - r, h - 180.0 - r), at(w / 2.0 + half + r, h - 178.0 + r));
        // A rectangle with round corners: its area is its box less the four corners.
        let area = (2.0 * (half + r)) * (2.0 * r + 2.0) - (4.0 - PI) * r * r;
        for x in [-deep, l - deep] {
            let end = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
            let slot = raise(&mut stage.shapes, &end, &[rounded_rectangle(low, high, r)?], 2.0 * deep)?;
            body = cut(&stage.shapes, &body, &[&slot])?;
            volume -= deep * area;
        }
    }
    // The tape in one piece: an upside-down U seen from the side, half a millimetre inside the faces.
    let (i, d) = (0.5, SUNK);
    let outline = [
        at(i, h - FLAP),
        at(d, h - FLAP),
        at(d, h - d),
        at(l - d, h - d),
        at(l - d, h - FLAP),
        at(l - i, h - FLAP),
        at(l - i, h - i),
        at(i, h - i),
    ];
    let side = Frame { origin: Vec3::Y * (y + TAPE), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let tape = raise(&mut stage.shapes, &side, &[polygon(&outline)?], TAPE)?;
    Ok((body, tape, volume))
}

/// Van with cab and wheels, and the trailer with its drawbar. The near walls are low, to look in.
fn vehicles(stage: &mut Stage) -> Result<()> {
    let (l, w, h) = (VAN.x, VAN.y, VAN.z);
    let floor = block(&mut stage.shapes, Vec3::new(-20.0, -30.0, -60.0), Vec3::new(l, w + 30.0, 0.0))?;
    stage.show("Van floor", Look::Grey, floor)?;
    let far = block(&mut stage.shapes, Vec3::new(-20.0, w, 0.0), Vec3::new(l, w + 30.0, h))?;
    let front = block(&mut stage.shapes, Vec3::new(-20.0, 0.0, 0.0), Vec3::new(0.0, w + 1.0, h))?;
    let sill = block(&mut stage.shapes, Vec3::new(-20.0, -30.0, 0.0), Vec3::new(l, 0.0, 120.0))?;
    let walls = join(&stage.shapes, &[&far, &front, &sill])?;
    stage.show("Van walls", Look::White, walls)?;
    // The cab, drawn from the side and drawn out across the van, with a window through both sides.
    let side = Frame { origin: Vec3::Y * (w + 30.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let shell =
        [at(-20.0, -60.0), at(-20.0, h), at(-600.0, h), at(-950.0, 700.0), at(-1250.0, 600.0), at(-1250.0, -60.0)];
    let cab = raise(&mut stage.shapes, &side, &[polygon(&shell)?], w + 60.0)?;
    let glass = [at(-120.0, 700.0), at(-120.0, h - 100.0), at(-560.0, h - 100.0), at(-830.0, 700.0)];
    let through = Frame { origin: Vec3::Y * (w + 100.0), ..side };
    let opening = raise(&mut stage.shapes, &through, &[polygon(&glass)?], w + 200.0)?;
    let cab = cut(&stage.shapes, &cab, &[&opening])?;
    stage.show("Cab", Look::Red, cab)?;
    let (x0, y0, x1, y1) = (HITCH.x, HITCH.y, HITCH.x + TRAILER.x, HITCH.y + TRAILER.y);
    let bed = block(&mut stage.shapes, Vec3::new(x0 - 30.0, y0 - 30.0, -60.0), Vec3::new(x1 + 30.0, y1 + 30.0, 0.0))?;
    let back = block(&mut stage.shapes, Vec3::new(x0 - 30.0, y1, -1.0), Vec3::new(x1 + 30.0, y1 + 30.0, 500.0))?;
    let nose = block(&mut stage.shapes, Vec3::new(x0 - 30.0, y0 - 30.0, -1.0), Vec3::new(x0, y1 + 1.0, 500.0))?;
    let low = block(&mut stage.shapes, Vec3::new(x0 - 1.0, y0 - 30.0, -1.0), Vec3::new(x1 + 30.0, y0, 120.0))?;
    let bed = join(&stage.shapes, &[&bed, &back, &nose, &low])?;
    stage.show("Trailer", Look::Aluminium, bed)?;
    let bar =
        block(&mut stage.shapes, Vec3::new(l, w / 2.0 - 40.0, -60.0), Vec3::new(x0 - 30.0, w / 2.0 + 40.0, -10.0))?;
    stage.show("Drawbar", Look::Black, bar)?;
    let (mut tyres, mut hubs) = (Vec::new(), Vec::new());
    let wheels = [(-800.0, -30.0, w + 30.0), (l - 450.0, -30.0, w + 30.0), (x0 + 800.0, y0 - 190.0, y1 + 190.0)];
    for (x, near, far) in wheels {
        for (from, towards) in [(near, 1.0), (far, -1.0)] {
            let point = |y: f64| Vec3::new(x, y, -370.0);
            tyres.push(rod(&mut stage.shapes, point(from), point(from + towards * 160.0), 300.0)?);
            hubs.push(rod(&mut stage.shapes, point(from - towards * 25.0), point(from), 130.0)?);
        }
    }
    stage.show("Tyres", Look::Black, together(&tyres)?)?;
    stage.show("Hubs", Look::Steel, together(&hubs)?)
}
