// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A remote control in two halves, held together by screws that go into bosses inside.

use super::shared::{disc, screw};
use crate::draw::{at, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    hole::{Depth, Fit, ForScrew, Head, Hole, Mouth, for_screw, for_thread, seat},
    measure, moved,
    plastic::{Boss, BossRibs, ScrewBoss, Step, screw_boss},
};

pub(super) const EXAMPLE: Example = Example {
    key: "remote_control",
    name: "Remote control in two halves",
    about: "The case of a remote control: a back and a front that are screwed together from behind. One step makes both \
            bosses of each screw, the one in the back with a hole for the head and the one in the front with a hole for \
            the thread. A collar fits into a recess, so the halves cannot shift.",
    look_at: "The back lies in front, the front half behind it is turned over to show its inside, and the finished \
              remote stands farthest back. Look for the ribs, the rounded feet and the collars.",
    variants: &["two halves with holes, ribs and rounded foot"],
    settings: &[
        Setting::length("diameter", "Diameter of a boss", 7.5, 7.0, 8.5),
        Setting::count("ribs", "Ribs on every boss", 4, 2, 6),
        Setting::angle("slope", "Slope of the ribs", 32.0, 15.0, 45.0),
        Setting::length("foot", "Rounding at the foot", 1.0, 0.0, 1.5),
        Setting::length("gap", "Gap between the two bosses", 0.0, 0.0, 0.5),
    ],
    build,
};

/// Half the length and width, the radius of the corners, walls, and floor and ceiling.
const HALF: [f64; 2] = [62.0, 24.0];
const CORNER: f64 = 18.0;
const WALL: f64 = 1.8;
const FLOOR: f64 = 2.0;
/// Where the two halves meet, the whole height and where the lower bosses end.
const SPLIT: f64 = 10.0;
const TOP: f64 = 18.0;
const MEET: f64 = 9.0;
/// Where the two screws stand, far from the keys.
const SCREWS: [[f64; 2]; 2] = [[-46.0, -9.0], [46.0, 9.0]];
/// The collar on the front bosses and the recess for it.
const COLLAR: [f64; 2] = [5.2, 1.5];
const RECESS: [f64; 2] = [5.6, 2.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (diameter, ribs) = (values.number("diameter")?, values.count("ribs")?);
    let (slope, foot, gap) = (values.angle("slope")?, values.number("foot")?, values.number("gap")?);

    stage.step("Two shells", "A rounded back and a front with holes for the buttons, walls of 1.8 mm.");
    let back = shell(&mut stage.shapes, [0.0, SPLIT], [FLOOR, SPLIT + 1.0])?;
    let front = shell(&mut stage.shapes, [SPLIT, TOP], [SPLIT - 1.0, TOP - FLOOR])?;
    let holes = buttons(&mut stage.shapes, TOP - 4.0, TOP + 1.0, 0.2)?;
    let front = cut(&stage.shapes, &front, &holes.iter().collect::<Vec<_>>())?;
    stage.before("Back without bosses", back.clone())?;

    let head = for_screw(&ForScrew { size: "M3", fit: Fit::Normal, head: Some(Head::Socket), depth: Depth::Through })?;
    let inside = Hole { tip: None, ..for_thread("M3", Some(4.0))? };
    let post = Boss {
        foot,
        ribs: Some(BossRibs { count: ribs, thickness: 1.2, below: 2.0, slope, turn: std::f64::consts::FRAC_PI_4 }),
        ..Boss::new(diameter)
    };
    let joint = ScrewBoss {
        lower: Boss { step: Step::Recess { diameter: RECESS[0], depth: RECESS[1] }, back: Some(head), ..post },
        upper: Boss { step: Step::Collar { diameter: COLLAR[0], height: COLLAR[1] }, hole: Some(inside), ..post },
        gap,
    };
    stage.step("Two joints", "For each screw one step: a boss in the back with ribs and foot, and its mate in front.");
    let mut halves = [back.clone(), front.clone()];
    for [x, y] in SCREWS {
        let place = Frame { origin: Vec3::new(x, y, MEET), ..Frame::WORLD };
        halves = screw_boss(&mut stage.shapes, [&halves[0], &halves[1]], &place, &joint)?;
    }
    let [back, front] = halves;
    let both = echoes_kernel::intersect(&stage.shapes, &back, &front)?;
    let shared = if both.mesh.triangles.is_empty() { 0.0 } else { measure(&stage.shapes, &both)?.volume };
    stage.proof("Room that both halves want", shared, "mm³", 0.0);
    // Without ribs and rounding, the volume of one joint in the back follows from discs.
    let plain_joint = ScrewBoss { lower: Boss { foot: 0.0, ribs: None, ..joint.lower }, ..joint };
    let start = shell(&mut stage.shapes, [0.0, SPLIT], [FLOOR, SPLIT + 1.0])?;
    let spare = shell(&mut stage.shapes, [SPLIT, TOP], [SPLIT - 1.0, TOP - FLOOR])?;
    let place = Frame { origin: Vec3::new(46.0, 9.0, MEET), ..Frame::WORLD };
    let [alone, _] = screw_boss(&mut stage.shapes, [&start, &spare], &place, &plain_joint)?;
    let seat = seat("M3", Head::Socket)?;
    let Mouth::Bore { depth: deep, .. } = head.mouth else { return Err(Error::broken("a head without seat")) };
    let through = MEET - RECESS[1] - deep;
    let added = disc(diameter, MEET - FLOOR) - disc(RECESS[0], RECESS[1]) - disc(seat.diameter, deep);
    let expected = added - disc(head.diameter, through);
    let change = measure(&stage.shapes, &alone)?.volume - measure(&stage.shapes, &start)?.volume;
    stage.proof("One plain boss with its screw hole adds", change, "mm³", expected);

    stage.step("Screws and keys", "Two screws go in from behind. Coloured keys stick through the front.");
    let flip = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::new(0.0, 58.0, TOP) };
    stage.show("Back half", Look::Blue, back.clone())?;
    let turned = moved(&mut stage.shapes, &front, &flip)?;
    stage.show("Front half, turned over", Look::White, turned)?;
    let one = screw(&mut stage.shapes, "M3", Head::Socket, 8.0)?;
    let mut screws = Vec::new();
    for number in 0..SCREWS.len() {
        // They stand in a row before the back, ready to go in.
        let spot = Vec3::new(-8.0 + 16.0 * number as f64, -38.0, 11.0);
        let place = Matrix { origin: spot, ..Matrix::IDENTITY };
        screws.push(moved(&mut stage.shapes, &one, &place)?);
    }
    stage.show("Screws", Look::Steel, together(&screws)?)?;

    // The finished remote at the back.
    let away = Matrix { origin: Vec3::Y * 116.0, ..Matrix::IDENTITY };
    let shut = moved(&mut stage.shapes, &back, &away)?;
    stage.show("Finished remote, back", Look::Blue, shut)?;
    let shut = moved(&mut stage.shapes, &front, &away)?;
    stage.show("Finished remote, front", Look::White, shut)?;
    let keys = buttons(&mut stage.shapes, TOP - FLOOR, TOP + 2.0, 0.0)?;
    let (power, rest) = keys.split_at(1);
    let power = moved(&mut stage.shapes, &power[0], &away)?;
    stage.show("Power key", Look::Red, power)?;
    let rest = together(rest)?;
    let rest = moved(&mut stage.shapes, &rest, &away)?;
    stage.show("Keys", Look::Black, rest)
}

/// One half: a rounded box between two heights, hollow between two others.
fn shell(shapes: &mut Shapes, [from, to]: [f64; 2], [start, end]: [f64; 2]) -> Result<Body> {
    let [x, y] = HALF;
    let outline = rounded_rectangle(at(-x, -y), at(x, y), CORNER)?;
    let inner = rounded_rectangle(at(WALL - x, WALL - y), at(x - WALL, y - WALL), CORNER - WALL)?;
    let whole = raise(shapes, &level(from), &[outline], to - from)?;
    let hollow = raise(shapes, &level(start), &[inner], end - start)?;
    cut(shapes, &whole, &[&hollow])
}

/// The keys between two heights, the power key first. With `room` they are a little larger, to make their holes.
fn buttons(shapes: &mut Shapes, from: f64, to: f64, room: f64) -> Result<Vec<Body>> {
    let upright = |shapes: &mut Shapes, x: f64, y: f64, radius: f64| {
        rod(shapes, Vec3::new(x, y, from), Vec3::new(x, y, to), radius + room)
    };
    let mut keys = vec![upright(shapes, -48.0, 9.0, 4.0)?];
    for x in [-31.0, -20.0, -9.0, 2.0] {
        for y in [-9.0, 0.0, 9.0] {
            keys.push(upright(shapes, x, y, 3.2)?);
        }
    }
    // A ring to point with and a key in its middle.
    let ring = [crate::draw::circle(at(24.0, 0.0), 12.0 + room), round_hole(at(24.0, 0.0), 6.0 - room)];
    keys.push(raise(shapes, &level(from), &ring, to - from)?);
    keys.push(upright(shapes, 24.0, 0.0, 4.0)?);
    for y in [-13.0, -4.0] {
        keys.push(upright(shapes, 47.0, y, 3.0)?);
    }
    Ok(keys)
}
