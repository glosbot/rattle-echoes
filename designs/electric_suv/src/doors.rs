// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Doors, tailgate and bonnet: everything behind their skins.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{belt, body, eaves, glazing, line, sides, whole};
use crate::kit::{Car, Stage, Tag, tag};
use crate::lift::WAYS;
use crate::looks::Look;
use crate::panels::{UNDER, cut_of, side, tail_seam};
use crate::pillars::{FLANGE, PILLAR};
use crate::plan::{self, DOORS, GAP, REAR, SHELF, WHEEL};
use crate::shell::{UPPER, WALL};
use crate::skin::{Ray, meet, panel, ray, square_to};
use crate::solids::{bar, cube, less, one, push, round};
use echoes_kernel::{Result, Shapes, Vec3};

/// The inner sheet of a door lies here, outside of the pillars; its frame reaches from there to its skin.
const SHEET: (f64, f64) = (848.0, 851.0);
/// The frame ends so far inside of the outer face of the skin.
const EDGE: f64 = -8.25;
/// The card is inside of the sheet.
const CARD: (f64, f64) = (830.0, 845.0);
/// The sheets of a door begin at this height, above the sill.
const LOW: f64 = 590.0;
/// The inner sheet ends so far below the belt, where the frame of the window stands on it.
const TOP: f64 = 78.0;
/// What hangs at the sheet begins at this distance from it.
const NEAR: f64 = 0.3;

/// One door: its number, its ends along the car, and whether a wheel cuts its corner.
struct Door {
    group: u32,
    from: f64,
    to: f64,
    cut: bool,
}

impl Door {
    fn tag(&self, name: &'static str, look: Look) -> Tag {
        tag(name, look, Stage::Doors, self.group)
    }

    /// The edge of the door from the upper end in front down and around to the upper end behind, smaller by `less`, with
    /// the heights of both ends.
    fn edge(&self, less: f64, tops: (f64, f64)) -> Vec<(f64, f64, f64)> {
        let (from, to, low, soft) = (self.from + less, self.to - less, LOW + less, 24.0 - less);
        let mut found = vec![(from, tops.0, 0.0), (from, low, soft)];
        if self.cut {
            // Around the wheel it follows a circle
            let radius = UNDER + 6.0 + less;
            let end = WHEEL + (radius * radius - (REAR - to) * (REAR - to)).sqrt();
            found.extend((0..=8).map(|i| {
                let z = low + (end - low) * f64::from(i) / 8.0;
                ((REAR - (radius * radius - (z - WHEEL) * (z - WHEEL)).sqrt()).min(to), z, 0.0)
            }));
        } else {
            found.push((to, low, soft));
        }
        found.push((to, tops.1, 0.0));
        found
    }

    /// The outline of the sheet, smaller by `less` on all sides.
    fn outline(&self, less: f64) -> Drawing {
        let top = |x: f64| belt(x) - TOP - less;
        Drawing::Corners(self.edge(less, (top(self.from + less), top(self.to - less))))
    }

    /// The opening for the striker in the sheet and in the lining, near the rear edge.
    fn mouth(&self) -> Drawing {
        Drawing::rectangle((self.to - 32.0, 924.0), (self.to - 9.0, 972.0), 4.0)
    }

    /// The middle of the door along the car.
    fn middle(&self) -> f64 {
        (self.from + self.to) / 2.0
    }

    /// The middle of its loudspeaker in the side view.
    fn speaker(&self) -> Flat {
        (self.from + 150.0, 730.0)
    }
}

/// All doors.
pub fn build(car: &mut Car) -> Result<()> {
    for door in [
        Door { group: 1, from: DOORS.0 + 8.0, to: DOORS.1 - 8.0, cut: false },
        Door { group: 2, from: DOORS.1 + 8.0, to: DOORS.2 - 8.0, cut: true },
    ] {
        car.both(|car| {
            structure(car, &door)?;
            window(car, &door)?;
            inside(car, &door)
        })?;
    }
    tailgate(car)?;
    bonnet(car)
}

fn structure(car: &mut Car, door: &Door) -> Result<()> {
    // One looks at the frame through the gaps around the door
    let dark = |name| door.tag(name, Look::Frame);
    let middle = door.middle();
    let wide = if door.cut { 250.0 } else { 330.0 };
    // The sheet has an opening for the hands, and one for the loudspeaker.
    let speaker = door.speaker();
    let hands = Drawing::rectangle((middle - wide + 130.0, 800.0), (middle + wide - 60.0, 1_090.0), 40.0);
    let drawings = [door.outline(0.0), hands, Drawing::circle(speaker, 76.3), door.mouth()];
    // It is seen between the lining and the window, and so it is dark
    car.plate(door.tag("door sheet", Look::Frame), Axis::Y, &drawings, SHEET.0, SHEET.1)?;
    // The frame follows the skin with its outer edge, and is open above
    car.shape(dark("door frame"), |shapes| {
        let tops = (belt(door.from) - 80.0, belt(door.to) - 32.0);
        let mut wall = door.edge(0.0, tops);
        wall.extend(door.edge(3.0, tops).into_iter().rev());
        let rays = side((door.from - 12.0, door.to + 12.0), (LOW - 12.0, tops.1 + 12.0));
        let zone = (SHEET.1, 1_000.0);
        let wall = cut_of(shapes, sides, (EDGE, -150.0), &rays, Axis::Y, &[Drawing::Corners(wall)], zone)?;
        // A flange along its edge carries the skin
        let mut flange = door.edge(0.0, tops);
        flange.extend(door.edge(22.0, tops).into_iter().rev());
        let flange = [Drawing::Corners(flange)];
        let flange = cut_of(shapes, sides, (EDGE, EDGE - 2.5), &rays, Axis::Y, &flange, zone)?;
        let frame = one(shapes, &[wall, flange])?;
        // The glass is as long as the door: it goes down through a slot in both ends
        let way = push(shapes, Axis::X, &[WAYS[door.group as usize - 1].space()?], door.from - 5.0, door.to + 5.0)?;
        less(shapes, &frame, &[way])
    })?;
    car.shape(door.tag("door bead", Look::Rubber), |shapes| {
        let tops = (belt(door.from) - 90.0, belt(door.to) - 60.0);
        let mut bead = door.edge(13.0, tops);
        bead.extend(door.edge(20.0, tops).into_iter().rev());
        let rays = side((door.from - 12.0, door.to + 12.0), (LOW - 12.0, tops.1 + 12.0));
        let levels = (-plan::SHEET - 0.25, EDGE + 0.25);
        let bead = cut_of(shapes, sides, levels, &rays, Axis::Y, &[Drawing::Corners(bead)], (SHEET.1, 1_000.0))?;
        let way = push(shapes, Axis::X, &[WAYS[door.group as usize - 1].space()?], door.from - 5.0, door.to + 5.0)?;
        less(shapes, &bead, &[way])
    })?;
    // The bar stands behind the narrowest place of the skin
    let end = if door.cut { 2_440.0 } else { door.to - 3.0 };
    let height = CRASH_BAR.0;
    let mut out = f64::MAX;
    for i in 0..=20 {
        let x = door.from + (end - door.from) * f64::from(i) / 20.0;
        out = out.min(meet(sides, &ray(at(x, 600.0, height), Vec3::Y), -26.0)?.y);
    }
    let ends = [at(door.from + 3.0, out, height), at(end, out, height)];
    car.tube(door.tag("crash bar", Look::Frame), ends[0], ends[1], CRASH_BAR.1, 12.5)?;
    if door.cut {
        // Before the wheel it stands on the sheet
        car.shape(door.tag("crash bar foot", Look::Frame), |shapes| {
            let low = (2_392.0, SHEET.1, height - 24.0);
            let foot = cube(shapes, low, (2_432.0, out - 5.0, height + 24.0))?;
            let room = bar(shapes, ends[0], ends[1], 16.2)?;
            less(shapes, &foot, &[room])
        })?;
    }
    // Loudspeaker.
    let place = |y: f64| at(speaker.0, y, speaker.1);
    let cone =
        [(0.0, 13.0), (24.0, 13.0), (74.0, -0.5), (76.0, -0.5), (76.0, -6.0), (70.0, -6.0), (20.0, 7.0), (0.0, 7.0)];
    car.spin(door.tag("loudspeaker", Look::Black), place(SHEET.1), Vec3::Y, &Drawing::sharp(&cone))?;
    let magnet = (place(SHEET.1 + 13.0), place(SHEET.1 + 27.0));
    car.rod(door.tag("speaker magnet", Look::Magnet), magnet.0, magnet.1, (34.0, 34.0))?;
    // Latch, hinges and the striker on the pillar behind.
    let rear = door.to - 14.0;
    let beside = PILLAR.1 + NEAR;
    // The striker goes through the lining and the sheet into the latch, which holds it by its eye
    let (inner, outer, deep) = (rear - 12.0, rear - 1.0, SHEET.1 + 15.0);
    car.shape(door.tag("door latch", Look::Zinc), |shapes| {
        let block = cube(shapes, (rear - 62.0, SHEET.1 + NEAR, 880.0), (rear, SHEET.1 + 29.0, 970.0))?;
        let block = round(shapes, &block, 4.0, |_| true)?;
        let room = cube(shapes, (inner - NEAR, SHEET.1 - 9.0, 937.7), (rear + 9.0, deep + NEAR, 958.3))?;
        less(shapes, &block, &[room])
    })?;
    car.shape(door.tag("striker", Look::Steel), |shapes| {
        let foot = cube(shapes, (rear - 16.0, beside, 926.0), (rear + 1.0, CARD.0 - NEAR, 970.0))?;
        let tongue = cube(shapes, (inner, beside, 938.0), (outer, deep, 958.0))?;
        let eye = cube(shapes, (inner - 9.0, deep - 11.0, 942.5), (outer + 9.0, deep - 5.0, 953.5))?;
        let whole = one(shapes, &[foot, tongue])?;
        less(shapes, &whole, &[eye])
    })?;
    for z in [700.0, 1_060.0] {
        // In front they sit on the end of the hinge pillar, behind on the side of the middle pillar
        let low = if door.cut { (door.from - 13.0, beside, z) } else { (door.from - 9.7, SHEET.1 + 3.0, z) };
        car.block(door.tag("door hinge", Look::Black), low, (door.from - NEAR, SHEET.1 + 25.0, z + 60.0))?;
    }
    Ok(())
}

/// The drive that lifts the glass: a motor, a rail that follows the way of the glass, and the carrier on it.
fn window(car: &mut Car, door: &Door) -> Result<()> {
    let middle = door.middle();
    let near = SHEET.1 + NEAR;
    let motor = at(middle + 92.0, near, 760.0);
    car.rod(door.tag("window motor", Look::Black), motor, motor + Vec3::Y * 24.0, (30.0, 30.0))?;
    let gear = ((middle + 14.0, near, 726.0), (middle + 61.0, near + 16.0, 794.0));
    car.soft(door.tag("window gear", Look::Zinc), gear.0, gear.1, 4.0)?;
    // The carrier is fixed to the inner face of the glass at its lower edge; at the end of its way it stops over the crash bar
    let way = &WAYS[door.group as usize - 1];
    let spot = |level: f64, over: f64| -> Result<Flat> {
        let from = at(middle, 500.0, belt(middle) + over);
        meet(glazing, &ray(from, Vec3::Y), level).map(|p| (p.y, p.z))
    };
    let (low, high) = (-115.0, 3.0);
    let outline = [spot(-5.4, low)?, spot(-5.4, high)?, spot(-9.4, high)?, spot(-9.4, low)?];
    let carrier = [Drawing::sharp(&outline)];
    car.plate(door.tag("window carrier", Look::Black), Axis::X, &carrier, middle - 40.0, middle + 40.0)?;
    // The rail lies as close behind it as its way allows, with a foot on the sheet at both ends; the lower one stands
    // above the crash bar, where the carrier still holds on to the rail by most of its height
    let inner = [outline[2], outline[3]];
    let lowest = way.place(outline[3], way.down).1 + 4.0;
    let (from, to) = (lowest.max(CRASH_BAR.0 + CRASH_BAR.1 + 3.0), belt(middle) - TOP - 16.0);
    let steps = 12;
    let mut rail = Vec::new();
    for i in 0..=steps {
        let z = from + (to - from) * f64::from(i) / f64::from(steps);
        rail.extend(way.reach(&inner, z).map(|(near, _)| (near - 0.6, z)));
    }
    let thick = 3.0;
    let mut outline = rail.clone();
    outline.extend([(near, to), (near, to - thick)]);
    outline.extend(rail[1..rail.len() - 1].iter().rev().map(|(y, z)| (y - thick, *z)));
    outline.extend([(near, from + thick), (near, from)]);
    car.plate(
        door.tag("window rail", Look::Steel),
        Axis::X,
        &[Drawing::sharp(&outline)],
        middle - 12.0,
        middle + 12.0,
    )?;
    // Two cheeks on the carrier run along both sides of the rail, also while the glass is drawn in
    let face = |over: f64| -> Result<Flat> {
        let (y, z) = spot(-9.7, over)?;
        Ok((way.reach(&inner, z).map_or(y, |(near, _)| near - 1.5), z))
    };
    let (under, over) = (low + 2.0, -TOP - 20.0);
    let cheek = [spot(-9.7, under)?, spot(-9.7, over)?, face(over)?, face(under)?];
    for x in [middle - 14.3, middle + 12.3] {
        car.plate(door.tag("window guide", Look::Black), Axis::X, &[Drawing::sharp(&cheek)], x, x + 2.0)?;
    }
    Ok(())
}

/// The lining with its rest for an arm, its pocket and the switches.
/// The lining of a door: a card with soft edges, a roll below the window, a pad for the elbow, a strip of wood, the arm
/// rest with its cushion, and a pocket.
fn inside(car: &mut Car, door: &Door) -> Result<()> {
    let speaker = |radius: f64| Drawing::circle(door.speaker(), radius);
    let ((x, z), wide) = (door.speaker(), 63.0);
    // Everything on the card lies between the pillars
    let (from, to) = (door.from + if door.cut { 72.0 } else { 58.0 }, if door.cut { 2_430.0 } else { door.to - 72.0 });
    let far = if door.cut { door.to - 66.0 } else { to };
    // The dash hides the front end of the card of a front door
    let near = if door.cut { from } else { 914.0 };
    let face = |p: Vec3, y: f64| (p.y - y).abs() < 1e-6;
    car.shape(door.tag("door card", Look::Trim), |shapes| {
        let card = push(shapes, Axis::Y, &[door.outline(14.0), speaker(61.3)], CARD.0, CARD.1)?;
        let card = round(shapes, &card, 6.0, |p| face(p, CARD.0) && (p.x - x).hypot(p.z - z) > wide)?;
        // At the striker it is open to its edge
        let mouth = push(shapes, Axis::Y, &[door.mouth()], CARD.0 - 9.0, CARD.1 + 9.0)?;
        less(shapes, &card, &[mouth])
    })?;
    car.plate(door.tag("speaker cover", Look::Cloth), Axis::Y, &[speaker(61.0)], CARD.0 - 2.0, CARD.0 + 3.0)?;
    // A piece on the card with a soft edge
    let mut lay = |name, look, drawing: Drawing, deep: f64, edge: f64| {
        car.shape(door.tag(name, look), |shapes| {
            let body = push(shapes, Axis::Y, &[drawing], CARD.0 - deep, CARD.0)?;
            round(shapes, &body, edge, |p| face(p, CARD.0 - deep))
        })
    };
    let top = |x: f64| belt(x) - TOP - 22.0;
    let roll = [(from, top(from) - 62.0), (far, top(far) - 62.0), (far, top(far)), (from, top(from))];
    lay("door roll", Look::Trim, Drawing::soft(&roll, 16.0), 24.0, 12.0)?;
    // Below the roll a strip of wood, then the inner handle and the pad beside each other, then the arm rest
    let below = |less: f64, x: f64| (x, top(x) - 62.0 - less);
    let strip = [below(30.0, from), below(30.0, to), below(8.0, to), below(8.0, from)];
    lay("wood strip", Look::Wood, Drawing::soft(&strip, 7.0), 8.0, 3.0)?;
    let pad = [(near + 152.0, 934.0), (to - 16.0, 934.0), below(40.0, to - 16.0), below(40.0, near + 152.0)];
    lay("door pad", Look::Leather, Drawing::soft(&pad, 20.0), 11.0, 7.0)?;
    let handle = ((near + 18.0, CARD.0 - 18.0, 978.0), (near + 128.0, CARD.0, 1_002.0));
    car.soft(door.tag("inner handle", Look::Bright), handle.0, handle.1, 6.0)?;
    // The arm rest leans out of the card and carries a cushion with the switches of the windows before it
    let (near, end) = (near, to - 40.0);
    let rest = CARD.0 - 66.0;
    car.shape(door.tag("arm rest", Look::Trim), |shapes| {
        let side = [
            (CARD.0, 795.0, 0.0),
            (CARD.0 - 22.0, 803.0, 24.0),
            (rest, 852.0, 26.0),
            (rest, 880.0, 7.0),
            (CARD.0, 880.0, 0.0),
        ];
        let body = push(shapes, Axis::X, &[Drawing::Corners(side.to_vec())], near, end)?;
        round(shapes, &body, 9.0, |p| p.x < near + 1e-6 || p.x > end - 1e-6)
    })?;
    car.shape(door.tag("arm cushion", Look::Leather), |shapes| {
        let low = 880.2;
        let cushion = Drawing::rectangle((near + 150.0, rest + 4.0), (end - 10.0, CARD.0 - 1.0), 14.0);
        let body = push(shapes, Axis::Z, &[cushion], low, low + 11.0)?;
        round(shapes, &body, 6.0, |p| p.z > low + 10.0)
    })?;
    for i in 0..if door.cut { 1 } else { 4 } {
        let x = near + 24.0 + 28.0 * f64::from(i);
        let (low, high) = ((x, CARD.0 - 46.0, 880.0), (x + 19.0, CARD.0 - 20.0, 885.0));
        car.soft(door.tag("window switch", Look::Black), low, high, 1.5)?;
    }
    // The pocket is open above
    let (one, two) = (from + 200.0, to - 60.0);
    car.shape(door.tag("door pocket", Look::Trim), |shapes| {
        let side = |less: f64| {
            vec![
                (CARD.0, 632.0 + less, 0.0),
                (CARD.0 - 34.0 + less, 632.0 + less, 14.0),
                (CARD.0 - 46.0 + less, 724.0, 0.0),
                (CARD.0, 724.0, 0.0),
            ]
        };
        let body = push(shapes, Axis::X, &[Drawing::Corners(side(0.0))], one, two)?;
        let body = round(shapes, &body, 10.0, |p| {
            (p.x < one + 1e-6 || p.x > two - 1e-6) && p.z < 723.0 && p.y < CARD.0 - 1.0
        })?;
        let mut room = side(3.0);
        room[0].0 = CARD.0 + 5.0;
        room[2] = (CARD.0 - 46.0 + 1.7, 744.0, 0.0);
        room[3] = (CARD.0 + 5.0, 744.0, 0.0);
        let room = push(shapes, Axis::X, &[Drawing::Corners(room)], one + 11.0, two - 11.0)?;
        less(shapes, &body, &[room])
    })?;
    let seal = [door.outline(2.0), door.outline(12.0)];
    car.plate(door.tag("door seal", Look::Rubber), Axis::Y, &seal, PILLAR.1, SHEET.0)
}

/// The bar against a push from the side: its height above the ground and its radius.
const CRASH_BAR: Flat = (655.0, 16.0);

/// The inner sheet of the tailgate lies so far inside of the skin, behind the dark band and its lamps.
const TAIL_SHEET: (f64, f64) = (-38.0, -40.0);

/// A ray to the rear from a place across the car, from far enough inside for the deepest part.
fn behind(y: f64, z: f64) -> Ray {
    ray(at(3_600.0, y, z), Vec3::X)
}

/// The tailgate: everything in it is measured from the skin of the rear.
fn tailgate(car: &mut Car) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Doors, 3);
    let (low, high) = (SHELF.1 + GAP + 6.0, eaves(3_890.0) - GAP - 18.0);
    // Its outline follows the seam to the quarter panels
    let half = |z: f64, less: f64| tail_seam(z) - 10.0 - less;
    let ring = |less: f64, from: f64, to: f64, soft: (f64, f64)| {
        let right = [
            (half(from, less), from, soft.0),
            (half(1_140.0, less), 1_140.0_f64.max(from), 0.0),
            (half(to, less), to, soft.1),
        ];
        let right: Vec<_> = right.into_iter().skip(usize::from(from >= 1_140.0)).collect();
        let left = right.iter().rev().map(|(y, z, r)| (-y, *z, *r));
        Drawing::Corners(left.chain(right.iter().copied()).collect())
    };
    let whole_ring = |less: f64| ring(less, low + less, high - less, (40.0 - less, 50.0 - less));
    let zone = (3_500.0, 4_200.0);
    let rays = |u: f64, v: f64| {
        let z = low - 8.0 + (high - low + 16.0) * v;
        behind((half(z, 0.0) + 12.0) * (2.0 * u - 1.0), z)
    };
    let mut slice = |name, look, levels: (f64, f64), drawings: &[Drawing]| -> Result<()> {
        let made = cut_of(&mut car.shapes, whole, levels, &rays, Axis::X, drawings, zone)?;
        car.add(part(name, look), &made)
    };
    let window = Drawing::soft(&[(-572.0, 1_316.0), (572.0, 1_316.0), (536.0, 1_644.0), (-536.0, 1_644.0)], 30.0);
    let hands = |hand: f64| {
        let (near, far) = (hand.min(hand * 6.0), hand.max(hand * 6.0));
        Drawing::rectangle((near * 80.0, 972.0), (far * 80.0, 1_110.0), 40.0)
    };
    let sheet = [whole_ring(0.0), window, hands(1.0), hands(-1.0)];
    slice("tailgate sheet", Look::Frame, TAIL_SHEET, &sheet)?;
    // A flange carries the upper skin above the light, another one the lower edge
    let (foot, thick) = (line(4_030.0) + 18.0, 3.0);
    let upright = |less: f64| [(half(foot, less), foot, 0.0), (half(high, less), high - less, 50.0 - less)];
    let mirrored = |[one, two]: [(f64, f64, f64); 2]| [(-two.0, two.1, two.2), (-one.0, one.1, one.2)];
    let mut outline = [upright(0.0), mirrored(upright(0.0))].concat();
    let back = [upright(thick), mirrored(upright(thick))].concat();
    outline.extend(back.into_iter().rev());
    let levels = (-plan::SHEET - 0.3, TAIL_SHEET.0);
    slice("tailgate frame", Look::Frame, levels, &[Drawing::Corners(outline)])?;
    let edge = half(low, 0.0) - 42.0;
    // The striker comes up through a slot in the lower one
    for (from, to) in [(-edge, -14.0), (14.0, edge)] {
        slice("tailgate frame", Look::Frame, levels, &[Drawing::rectangle((from, low), (to, low + thick), 0.0)])?;
    }
    // The rear window is glued to the sheet
    let bead = |less: f64| {
        let corners = [(592.0, 1_296.0), (552.0, 1_664.0)]
            .map(|(y, z)| (y - less, if z < 1_400.0 { z + less } else { z - less }));
        let [(y0, z0), (y1, z1)] = corners;
        Drawing::soft(&[(-y0, z0), (y0, z0), (y1, z1), (-y1, z1)], 46.0 - less)
    };
    let around = |less: f64| {
        let corners = [(572.0 - less, 1_316.0 + less), (536.0 - less, 1_644.0 - less)];
        let [(y0, z0), (y1, z1)] = corners;
        Drawing::soft(&[(-y0, z0), (y0, z0), (y1, z1), (-y1, z1)], 30.0 - less)
    };
    slice("rear window bead", Look::Rubber, (-6.0, -37.75), &[bead(8.0), around(-0.5)])?;
    // Another rubber lies around the cut edge of the sheet
    slice("rear window edge", Look::Rubber, (-34.0, -44.2), &[around(0.3), around(4.0)])?;
    // Pads carry the dark band
    for y in [-580.0, 0.0, 580.0] {
        slice("band pad", Look::Foam, (-33.75, -37.75), &[Drawing::circle((y, 1_045.0), 14.0)])?;
    }
    let lining = ring(30.0, low + 14.0, 1_290.0, (30.0, 30.0));
    slice("tailgate lining", Look::Trim, (-40.2, -44.2), &[lining])?;
    slice("tailgate seal", Look::Rubber, (-40.2, -52.0), &[whole_ring(1.0), whole_ring(11.0)])?;
    slice("tailgate handle", Look::Black, (-44.4, -57.0), &[Drawing::rectangle((-70.0, 940.0), (70.0, 964.0), 8.0)])?;
    let latch = [Drawing::rectangle((-50.0, low + 5.0), (50.0, low + 45.0), 4.0)];
    slice("tailgate latch", Look::Zinc, (-10.0, -37.7), &latch)?;
    // The motor of the wiper stands square to the skin
    let from = behind(0.0, 1_225.0);
    let inner = meet(whole, &from, -42.0)?;
    car.shape(part("rear wiper motor", Look::Black), |shapes| {
        let body = bar(shapes, inner, inner + square_to(whole, inner) * 32.4, 30.0)?;
        let around = |u: f64, v: f64| behind(100.0 * u - 50.0, 1_175.0 + 100.0 * v);
        let sheet = panel(shapes, whole, (TAIL_SHEET.0 + 0.3, -60.0), &[], &around)?;
        less(shapes, &body, &[sheet])
    })?;
    car.shape(part("tailgate striker", Look::Black), |shapes| {
        // It is screwed to the outer face of the opening, below the seal
        let level = |z: f64| meet(whole, &behind(0.0, z), FLANGE.0).map(|p| p.x);
        let (one, two) = (level(874.0)? + 0.3, level(904.0)? + 0.3);
        let latch = meet(whole, &behind(0.0, low + 5.0), -25.0)?.x;
        let hook = Drawing::sharp(&[
            (one, 874.0),
            (one + 4.0, 874.0),
            (two + 4.0, 902.0),
            (latch + 4.0, 902.0),
            (latch + 4.0, low + 4.8),
            (latch - 4.0, low + 4.8),
            (latch - 4.0, 906.0),
            (two, 906.0),
        ]);
        push(shapes, Axis::Y, &[hook], -9.0, 9.0)
    })?;
    car.both(|car| {
        // The struts lie behind the seam to the quarter panels, outside of the seal. Each stands on the frame of the
        // opening and carries the frame of the tailgate. All of it is black, as one sees it through the seam
        let place = |z: f64, level: f64| meet(whole, &behind(half(z, 0.0) + 12.0, z), level);
        let (foot, head) = (place(1_185.0, -44.0)?, place(1_500.0, -43.0)?);
        let middle = foot + (head - foot).unit().unwrap_or(Vec3::Z) * 190.0;
        car.rod(part("tailgate strut", Look::Black), foot, middle, (6.0, 6.0))?;
        car.rod(part("strut rod", Look::Black), middle, head, (3.5, 3.5))?;
        for (z, near, levels) in [(1_176.0, 2.0, (-36.5, FLANGE.0 + 0.25)), (1_501.1, 0.25, (-12.0, -47.0))] {
            car.shape(part("strut bracket", Look::Black), |shapes| {
                let y = half(z, 0.0);
                let rays = |u: f64, v: f64| behind(y - 10.0 + 40.0 * u, z - 6.0 + 20.0 * v);
                let plate = Drawing::rectangle((y + near, z), (y + 19.0, z + 7.0), 0.0);
                cut_of(shapes, whole, levels, &rays, Axis::X, &[plate], zone)
            })?;
        }
        // Outer pads carry the parts of the band that stay with the body
        car.shape(part("band pad", Look::Foam), |shapes| {
            let rays = |u: f64, v: f64| behind(700.0 + 50.0 * u, 1_020.0 + 50.0 * v);
            let disc = [Drawing::circle((727.0, 1_045.0), 14.0)];
            cut_of(shapes, whole, (-33.75, FLANGE.0 + 0.25), &rays, Axis::X, &disc, zone)
        })?;
        // One half of the hinge is screwed to the beam over the opening, the other one lies on the frame of the tailgate
        let (x, z) = (3_825.3, high + 0.25);
        let fixed = [
            (x, 1_694.0),
            (x, 1_714.0),
            (x + 6.0, 1_714.0),
            (x + 24.0, 1_702.0),
            (x + 24.0, 1_690.0),
            (x + 12.0, 1_690.0),
        ];
        car.plate(part("tailgate hinge", Look::Black), Axis::Y, &[Drawing::sharp(&fixed)], 281.0, 299.0)?;
        let moved = [
            (x + 12.0, 1_690.0),
            (x + 12.0, 1_702.0),
            (x + 24.0, 1_702.0),
            (x + 31.0, 1_692.0),
            (x + 31.0, z + 5.0),
            (x + 43.0, z + 5.0),
            (x + 43.0, z),
            (x + 17.0, z),
            (x + 17.0, 1_684.0),
        ];
        car.plate(part("tailgate hinge", Look::Black), Axis::Y, &[Drawing::sharp(&moved)], 299.1, 317.0)?;
        let pin = at(x + 18.0, 317.0, 1_696.0);
        car.rod(part("hinge pin", Look::Black), pin, pin + Vec3::Y * 4.0, (5.0, 5.0))
    })
}

fn bonnet(car: &mut Car) -> Result<()> {
    let part = |name, look| tag(name, look, Stage::Doors, 4);
    // The inner sheet follows the skin, with four large openings.
    let rays = |u: f64, v: f64| {
        let x = -560.0 + 940.0 * v;
        ray(at(x, (736.0 - 0.09 * (430.0 - x)) * (2.0 * u - 1.0), 1_000.0), Vec3::Z)
    };
    let outline = [
        Drawing::soft(&[(-552.0, -640.0), (372.0, -716.0), (372.0, 716.0), (-552.0, 640.0)], 40.0),
        Drawing::rectangle((-470.0, 60.0), (-120.0, 560.0), 50.0),
        Drawing::rectangle((-470.0, -560.0), (-120.0, -60.0), 50.0),
        Drawing::rectangle((-60.0, 60.0), (290.0, 600.0), 50.0),
        Drawing::rectangle((-60.0, -600.0), (290.0, -60.0), 50.0),
    ];
    let made = cut_of(&mut car.shapes, body, (-22.0, -24.0), &rays, Axis::Z, &outline, (900.0, 1_300.0))?;
    car.add(part("bonnet frame", Look::Bare), &made)?;
    // Pads between the skin and the frame carry the skin
    for (x, y) in [
        (-511.0, 0.0),
        (-511.0, 300.0),
        (-511.0, -300.0),
        (-300.0, 604.0),
        (-300.0, -604.0),
        (-90.0, 0.0),
        (-90.0, 320.0),
        (-90.0, -320.0),
        (100.0, 648.0),
        (100.0, -648.0),
        (330.0, 0.0),
        (330.0, 340.0),
        (330.0, -340.0),
    ] {
        car.shape(part("bonnet pad", Look::Foam), |shapes| {
            let rays = |u: f64, v: f64| ray(at(x - 24.0 + 48.0 * v, y - 24.0 + 48.0 * u, 1_000.0), Vec3::Z);
            let disc = Drawing::circle((x, y), 16.0);
            cut_of(shapes, body, (-2.2, -21.8), &rays, Axis::Z, &[disc], (900.0, 1_300.0))
        })?;
    }
    // The latch stands on the lamp cross member, and a hook on the frame of the bonnet goes into it
    car.soft(part("bonnet latch", Look::Zinc), (-668.0, -45.0, 1_000.0), (-624.0, 45.0, 1_030.0), 4.0)?;
    let under = |shapes: &mut Shapes, (x0, y0): Flat, (x1, y1): Flat| {
        let rays = |u: f64, v: f64| ray(at(x0 + (x1 - x0) * v, y0 + (y1 - y0) * u, 1_000.0), Vec3::Z);
        panel(shapes, body, (90.0, -24.2), &[], &rays)
    };
    car.shape(part("bonnet hook", Look::Steel), |shapes| {
        let hook = Drawing::sharp(&[
            (-650.0, 1_030.1),
            (-642.0, 1_030.1),
            (-642.0, 1_078.0),
            (-526.0, 1_092.0),
            (-480.0, 1_092.0),
            (-480.0, 1_200.0),
            (-550.0, 1_200.0),
            (-550.0, 1_098.0),
            (-650.0, 1_086.0),
        ]);
        let hook = push(shapes, Axis::Y, &[hook], -9.0, 9.0)?;
        let beyond = under(shapes, (-680.0, -40.0), (-440.0, 40.0))?;
        less(shapes, &hook, &[beyond])
    })?;
    car.both(|car| {
        // The strut stands on a bracket on the upper member of the front
        let ((_, member), (foot, _)) = UPPER;
        let bracket = [
            (350.0, foot + 9.0),
            (394.0, foot + 9.0),
            (394.0, 1_066.0),
            (386.0, 1_074.0),
            (358.0, 1_074.0),
            (350.0, 1_066.0),
        ];
        car.plate(part("strut bracket", Look::Frame), Axis::Y, &[Drawing::sharp(&bracket)], member, member + 4.0)?;
        let (low, high) = (at(372.0, 690.0, 1_062.0), at(60.0, 660.0, 1_120.0));
        car.rod(
            part("strut stud", Look::Steel),
            at(372.0, member + 4.0, 1_062.0),
            at(372.0, 680.6, 1_062.0),
            (5.0, 5.0),
        )?;
        let way = (high - low).unit().unwrap_or(Vec3::Z);
        let middle = low + way * 190.0;
        car.rod(part("bonnet strut", Look::Black), low, middle, (9.0, 9.0))?;
        car.rod(part("strut rod", Look::Bright), middle, high, (4.0, 4.0))?;
        car.shape(part("strut head", Look::Steel), |shapes| {
            let head =
                push(shapes, Axis::Y, &[Drawing::rectangle((46.0, 1_108.0), (74.0, 1_230.0), 0.0)], 665.5, 669.5)?;
            let beyond = under(shapes, (20.0, 620.0), (100.0, 710.0))?;
            less(shapes, &head, &[beyond])
        })?;
        // One half of the hinge is screwed to the front wall, the other one to the frame of the bonnet
        let fixed = [(WALL, 1_050.0), (WALL, 1_098.0), (436.0, 1_140.0), (408.0, 1_140.0), (404.0, 1_122.0)];
        car.plate(
            part("bonnet hinge", Look::Steel),
            Axis::X,
            &[Drawing::rectangle((620.0, 1_050.0), (646.0, 1_098.0), 4.0)],
            WALL - 4.0,
            WALL,
        )?;
        car.shape(part("bonnet hinge", Look::Steel), |shapes| {
            let fixed = fixed.map(|(x, z)| (x.min(WALL - 4.0), z));
            push(shapes, Axis::Y, &[Drawing::sharp(&fixed)], 640.0, 646.0)
        })?;
        let pin = at(420.0, 0.0, 1_128.0);
        car.rod(part("hinge pin", Look::Bright), pin + Vec3::Y * 634.0, pin + Vec3::Y * 640.0, (9.0, 9.0))?;
        car.shape(part("bonnet hinge", Look::Steel), |shapes| {
            let moved = [
                (410.0, 1_114.0),
                (432.0, 1_116.0),
                (434.0, 1_140.0),
                (368.0, 1_176.0),
                (368.0, 1_240.0),
                (300.0, 1_240.0),
                (300.0, 1_166.0),
            ];
            let arm = push(shapes, Axis::Y, &[Drawing::sharp(&moved)], 646.1, 652.0)?;
            let beyond = under(shapes, (270.0, 600.0), (396.0, 700.0))?;
            less(shapes, &arm, &[beyond])
        })
    })
}
