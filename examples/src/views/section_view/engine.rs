// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A one cylinder engine cut through: piston, rings, pin, rod and crank, each with its own coloured cut face.

use super::cut::{sliced, wall_cut};
use crate::draw::{arc, at, block, border, circle, line, polygon, raise, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Frame, Result, Shapes, Vec3, cut, join};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "engine",
    name: "One cylinder engine, cut through",
    about: "A finned cylinder with its head, two valves, a spark plug, a piston with two rings, the crank drive and the crank case. The \
            section lays one upright plane through all of them and gives the areas of every part for itself, also where \
            a part lies inside another one.",
    look_at: "Turn the crank and the piston moves: the cut faces follow. The white pin and the blue crank pin are tubes, \
              so their areas are rings. The two black squares on each side are the piston rings in their grooves.",
    variants: &["flat areas with holes where a plane cuts bodies, exact curves"],
    settings: &[
        Setting::angle("crank", "Angle of the crank", 50.0, 0.0, 360.0),
        Setting::length("plane", "Cut in front of or behind the middle", 0.0, -2.5, 2.5),
        Setting::length("pull", "Cut faces pulled forward", 0.0, 0.0, 70.0),
    ],
    build,
};

/// Throw of the crank, length of the rod, radius of the bore.
const THROW: f64 = 22.0;
const ROD: f64 = 70.0;
const BORE: f64 = 25.0;
/// Radius of the floor of the ring grooves and height of a ring.
const GROOVE: f64 = 22.0;
const RING: f64 = 2.5;
/// Outer and inner radius of the piston pin and of the crank pin.
const PIN: (f64, f64) = (6.0, 3.2);
const CRANKPIN: (f64, f64) = (10.0, 4.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (angle, plane, pull) = (values.angle("crank")?, values.number("plane")?, values.number("pull")?);
    let place = (plane, pull);
    let pin = Vec3::new(THROW * angle.sin(), 0.0, THROW * angle.cos());
    let top = Vec3::Z * (pin.z + (ROD * ROD - pin.x * pin.x).sqrt());

    stage.step("Cylinder and head", "A bore of 50 mm with cooling fins. The head holds two valves and a spark plug.");
    let barrel = barrel(&mut stage.shapes)?;
    let head = head(&mut stage.shapes)?;
    stage.step(
        "Piston and crank drive",
        "Crank throw 22 mm, rod 70 mm. The angle of the crank sets where all of it stands.",
    );
    let piston = piston(&mut stage.shapes, top)?;
    let shapes = &mut stage.shapes;
    let rings = [ring(shapes, top.z + 12.0)?, ring(shapes, top.z + 6.0)?];
    let wrist = tube(shapes, top, PIN, 22.0)?;
    let crankpin = tube(shapes, pin, CRANKPIN, 8.5)?;
    let link = link(shapes, top, pin)?;
    let web = web(shapes, pin, angle)?;
    let case = case(shapes)?;

    stage.step("Section", "One upright plane along the middle of the cylinder. The half in front is taken away.");
    sliced(stage, "Crank case", &case, (Look::Grey, Look::Copper), place)?;
    sliced(stage, "Cylinder", &barrel, (Look::Aluminium, Look::Red), place)?;
    sliced(stage, "Head", &head, (Look::Grey, Look::Green), place)?;
    sliced(stage, "Piston", &piston, (Look::Aluminium, Look::Yellow), place)?;
    let mut soft = sliced(stage, "Upper ring", &rings[0], (Look::Black, Look::Black), place)?;
    soft += sliced(stage, "Lower ring", &rings[1], (Look::Black, Look::Black), place)?;
    let hollow = sliced(stage, "Piston pin", &wrist, (Look::Steel, Look::White), place)?;
    sliced(stage, "Connecting rod", &link, (Look::Steel, Look::Green), place)?;
    let crank = sliced(stage, "Crank pin", &crankpin, (Look::Steel, Look::Blue), place)?;
    stage.show("Crank web and shaft", Look::Grey, web)?;
    fittings(stage, place)?;
    stage.proof("Cut area of both rings", soft, "mm²", 2.0 * wall_cut(BORE, GROOVE, plane, RING));
    stage.proof("Cut area of the piston pin", hollow, "mm²", PI * (PIN.0 * PIN.0 - PIN.1 * PIN.1));
    stage.proof("Cut area of the crank pin", crank, "mm²", PI * (CRANKPIN.0 * CRANKPIN.0 - CRANKPIN.1 * CRANKPIN.1));
    stage.note("Height of the piston pin over the crank", top.z, "mm");
    Ok(())
}

/// A frame for outlines seen from the front, at y = `face`: the area is raised towards the viewer.
fn front(face: f64) -> Frame {
    Frame { origin: Vec3::Y * face, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y }
}

fn up(z: f64) -> Vec3 {
    Vec3::Z * z
}

/// A tube along y around a middle point, `half` long to each side.
fn tube(shapes: &mut Shapes, middle: Vec3, (outer, inner): (f64, f64), half: f64) -> Result<Body> {
    let whole = rod(shapes, middle - Vec3::Y * half, middle + Vec3::Y * half, outer)?;
    let bore = rod(shapes, middle - Vec3::Y * (half + 1.0), middle + Vec3::Y * (half + 1.0), inner)?;
    cut(shapes, &whole, &[&bore])
}

fn ring(shapes: &mut Shapes, low: f64) -> Result<Body> {
    let whole = rod(shapes, up(low), up(low + RING), BORE)?;
    let bore = rod(shapes, up(low - 1.0), up(low + RING + 1.0), GROOVE)?;
    cut(shapes, &whole, &[&bore])
}

fn barrel(shapes: &mut Shapes) -> Result<Body> {
    let mut parts = vec![rod(shapes, up(46.0), up(112.0), 30.0)?, rod(shapes, up(46.0), up(52.0), 40.0)?];
    for fin in 0..7 {
        let low = 59.0 + 7.5 * f64::from(fin);
        parts.push(rod(shapes, up(low), up(low + 3.0), 42.0)?);
    }
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let bore = rod(shapes, up(36.0), up(120.0), BORE)?;
    cut(shapes, &whole, &[&bore])
}

fn head(shapes: &mut Shapes) -> Result<Body> {
    let mut parts = vec![rod(shapes, up(112.0), up(136.0), 33.0)?];
    for low in [115.0, 122.0, 129.0] {
        parts.push(rod(shapes, up(low), up(low + 3.0), 42.0)?);
    }
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let mut holes = vec![rod(shapes, up(105.0), up(119.0), 22.0)?];
    for side in [-1.0, 1.0] {
        let seat = Vec3::X * (12.0 * side);
        holes.push(rod(shapes, seat + up(117.0), seat + up(131.0), 6.0)?);
        holes.push(rod(shapes, seat + up(125.0), Vec3::new(50.0 * side, 0.0, 125.0), 5.0)?);
        holes.push(rod(shapes, seat + up(128.0), seat + up(140.0), 2.5)?);
    }
    holes.push(rod(shapes, up(115.0), up(140.0), 4.5)?);
    cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())
}

/// The two valves, closed against the roof of the head, and the spark plug.
fn fittings(stage: &mut Stage, place: (f64, f64)) -> Result<()> {
    for (name, side) in [("Inlet valve", -1.0), ("Outlet valve", 1.0)] {
        let shapes = &mut stage.shapes;
        let seat = Vec3::X * (12.0 * side);
        let head = rod(shapes, seat + up(116.0), seat + up(119.0), 8.0)?;
        let stem = rod(shapes, seat + up(119.0), seat + up(148.0), 2.5)?;
        let cap = rod(shapes, seat + up(145.0), seat + up(150.0), 5.0)?;
        let valve = join(shapes, &[&head, &stem, &cap])?;
        sliced(stage, name, &valve, (Look::Steel, Look::Blue), place)?;
    }
    let shapes = &mut stage.shapes;
    let thread = rod(shapes, up(119.0), up(137.0), 4.5)?;
    let nut = rod(shapes, up(136.0), up(142.0), 7.0)?;
    let china = rod(shapes, up(142.0), up(156.0), 3.5)?;
    let tip = rod(shapes, up(156.0), up(160.0), 2.6)?;
    let plug = join(shapes, &[&thread, &nut, &china, &tip])?;
    sliced(stage, "Spark plug", &plug, (Look::White, Look::White), place)?;
    Ok(())
}

fn piston(shapes: &mut Shapes, pin: Vec3) -> Result<Body> {
    let z = pin.z;
    let whole = rod(shapes, up(z - 18.0), up(z + 18.0), BORE - 0.4)?;
    let mut inside = rod(shapes, up(z - 19.0), up(z + 10.5), 19.5)?;
    // The two bosses that carry the pin stay standing in the hollow.
    for side in [-1.0, 1.0] {
        let boss = slab(shapes, pin, (9.0, 24.0), (-9.5, 11.0), side)?;
        inside = cut(shapes, &inside, &[&boss])?;
    }
    let mut tools = vec![inside, rod(shapes, pin - Vec3::Y * 30.0, pin + Vec3::Y * 30.0, PIN.0)?];
    // Flat sides where the pin ends, so that the skirt does not rub there.
    for side in [-1.0, 1.0] {
        tools.push(slab(shapes, pin, (22.0, 30.0), (-20.0, 5.0), side)?);
    }
    for low in [z + 12.0, z + 6.0] {
        let outer = rod(shapes, up(low), up(low + RING), BORE + 2.0)?;
        let core = rod(shapes, up(low - 1.0), up(low + RING + 1.0), GROOVE)?;
        tools.push(cut(shapes, &outer, &[&core])?);
    }
    cut(shapes, &whole, &tools.iter().collect::<Vec<_>>())
}

/// A block of 19 mm width beside the pin, from one distance to another from the middle, between two heights.
fn slab(shapes: &mut Shapes, pin: Vec3, (near, far): (f64, f64), (low, high): (f64, f64), side: f64) -> Result<Body> {
    let (a, b) = (side * near, side * far);
    let corner = |y: f64, z: f64, x: f64| Vec3::new(x, y, pin.z + z);
    block(shapes, corner(a.min(b), low, -9.5), corner(a.max(b), high, 9.5))
}

/// The connecting rod: two eyes and the shank between them.
fn link(shapes: &mut Shapes, top: Vec3, pin: Vec3) -> Result<Body> {
    let along = (top - pin) * (1.0 / ROD);
    let aside = Vec3::new(along.z, 0.0, -along.x);
    let corner = |from: Vec3, side: f64| {
        let p = from + aside * side;
        at(p.x, p.z)
    };
    let (low, high) = (pin + along * 9.0, top - along * 6.0);
    let shank = polygon(&[corner(low, -5.5), corner(low, 5.5), corner(high, 4.0), corner(high, -4.0)])?;
    let parts = [
        raise(shapes, &front(3.5), &[shank], 7.0)?,
        raise(shapes, &front(8.0), &[circle(at(pin.x, pin.z), 15.0)], 16.0)?,
        raise(shapes, &front(8.0), &[circle(at(top.x, top.z), 10.0)], 16.0)?,
    ];
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let big = rod(shapes, pin - Vec3::Y * 12.0, pin + Vec3::Y * 12.0, CRANKPIN.0)?;
    let small = rod(shapes, top - Vec3::Y * 12.0, top + Vec3::Y * 12.0, PIN.0)?;
    cut(shapes, &whole, &[&big, &small])
}

/// The crank web with its counterweight and the shaft, behind the rod. The front web would be cut away as a whole.
fn web(shapes: &mut Shapes, pin: Vec3, angle: f64) -> Result<Body> {
    let out = Vec3::new(angle.sin(), 0.0, angle.cos());
    let aside = Vec3::new(angle.cos(), 0.0, -angle.sin());
    let place = |x: f64, y: f64| {
        let p = aside * x + out * y;
        at(p.x, p.z)
    };
    // A half disc opposite the pin balances the rod. In the plane of the front, angles count from x towards up.
    let turn = -angle;
    let weight = border([
        arc(at(0.0, 0.0), 30.0, turn + PI + 0.2, turn + TAU - 0.2),
        line(place(30.0 * 0.2_f64.cos(), -30.0 * 0.2_f64.sin()), place(9.0, THROW))?,
        line(place(9.0, THROW), place(-9.0, THROW))?,
        line(place(-9.0, THROW), place(-30.0 * 0.2_f64.cos(), -30.0 * 0.2_f64.sin()))?,
    ]);
    let parts = [
        raise(shapes, &front(16.0), &[weight], 7.5)?,
        raise(shapes, &front(16.0), &[circle(at(pin.x, pin.z), CRANKPIN.0 + 2.0)], 7.5)?,
        rod(shapes, Vec3::Y * 15.0, Vec3::Y * 44.0, 11.0)?,
    ];
    join(shapes, &parts.iter().collect::<Vec<_>>())
}

/// The round crank case on its foot, open towards the cylinder, with a bearing for the shaft at the back.
fn case(shapes: &mut Shapes) -> Result<Body> {
    let along = |from: f64, to: f64| (Vec3::Y * from, Vec3::Y * to);
    let drum = |shapes: &mut Shapes, (from, to): (Vec3, Vec3), radius: f64| rod(shapes, from, to, radius);
    let parts = [
        drum(shapes, along(-28.0, 28.0), 46.0)?,
        drum(shapes, along(27.0, 37.0), 17.0)?,
        block(shapes, Vec3::new(-52.0, -22.0, -54.0), Vec3::new(52.0, 22.0, -38.0))?,
    ];
    let whole = join(shapes, &parts.iter().collect::<Vec<_>>())?;
    let room = drum(shapes, along(-23.0, 23.0), 40.0)?;
    let bearing = drum(shapes, along(-40.0, 40.0), 11.0)?;
    let mouth = block(shapes, Vec3::new(-26.0, -22.0, 0.0), Vec3::new(26.0, 22.0, 60.0))?;
    cut(shapes, &whole, &[&room, &bearing, &mouth])
}
