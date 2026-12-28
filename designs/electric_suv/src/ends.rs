// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Front and rear of the car. Both are made in the same layers: a strong beam in the colour of the body with a dark
//! body below it, a plate of metal at the bottom, and behind and above the beam one dark band from side to side. Over
//! the band one line of light lies on the line around the car and tapers into the shoulders, and from it hang the lamps, each
//! larger than the one before it on the way to the corner.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{
    body, cap, eaves, front_bumper, front_floor, line, rear_bumper, rear_floor, recess, shelf, sill_of_band, whole,
};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::{UNDER, below_arch, beside_tailgate, cut_of, past_tail_seam, within_tailgate};
use crate::plan::{ARCHES, BEAM, FRONT, GAP, RAIL, RAIL_ENDS, REAR, SHEET, SHELF, SKID, SKID_SCREWS};
use crate::plates;
use crate::seam::{lamp_end, light, light_space, tail_end, taper};
use crate::shell::{HOUSE, HOUSE_SHEET, LOCK};
use crate::skin::{BACK, End, FACE, Form, Ray, folded, meet, panel, ray, square_to, surface};
use crate::solids::{bar, bent_pipe, cube, drilled, less, one, push};
use crate::windows::{BORDER, MORE, SEAL};
use echoes_kernel::{
    Body, Result, Shapes, Vec3, common,
    solid::{End as Circle, cone},
};

/// The sizes of the lamps, which are squares. A larger one has the smaller ones in it as steps.
const SQUARES: [f64; 3] = [45.0, 70.0, 100.0];
/// The colour of a bumper lies this far before its dark lower body.
const STEP: f64 = 12.0;
/// The upper edge of the dark band lies so far below the line around the car, just under the light.
const TOP: f64 = 7.5;
/// The back of the front band goes on so far below it.
const DOWN: f64 = 26.0;
/// The air openings of the front lie in one hollow that is so deep.
const HOLLOW: f64 = 8.0;

fn trim(name: &'static str, look: Look, group: u32) -> Tag {
    tag(name, look, Stage::Trim, group)
}

/// What differs between the two ends.
struct Side {
    end: End,
    /// The bumper, alone and with its lower side.
    bumper: Form,
    floor: Form,
    /// The groups of its parts begin with this number.
    group: u32,
    /// The space between the back of the dark band and the body.
    deep: f64,
    /// The openings for towing go so far into the car.
    pocket: f64,
    /// Where the band ends on the side, at a height.
    band_end: fn(f64) -> f64,
    /// The arch below the band, as in `plan::ARCHES`, and how far above it the band begins.
    low: ((f64, f64), f64),
    axle: f64,
    light: Look,
    /// The lamps of the right side: where each begins beside the middle of the car, and its size.
    lamps: [(f64, f64); 3],
    /// The clear lens is so much smaller than the space of the band, and its lower side so much lower: the gap around it
    /// is 3 to 4 mm wide.
    lens: (f64, f64),
    /// The sensors in the bumper stand so far from the middle.
    sensors: [f64; 2],
}

const SIDES: [Side; 2] = [
    Side {
        end: FACE,
        bumper: front_bumper,
        floor: front_floor,
        group: 40,
        deep: 36.0,
        pocket: 60.0,
        band_end: lamp_end,
        low: (ARCHES.0, GAP),
        axle: FRONT,
        light: Look::Beam,
        lamps: [(518.0, SQUARES[0]), (582.0, SQUARES[1]), (674.0, SQUARES[2])],
        lens: (2.5, 3.0),
        sensors: [597.5, 812.0],
    },
    Side {
        end: BACK,
        bumper: rear_bumper,
        floor: rear_floor,
        group: 60,
        deep: 30.0,
        pocket: 34.0,
        band_end: tail_end,
        low: (ARCHES.1, 0.0),
        axle: REAR,
        light: Look::Tail,
        // The seam of the tailgate runs between the second and the third
        lamps: [(518.0, 0.86 * SQUARES[0]), (578.0, 0.86 * SQUARES[1]), (702.0, 0.86 * SQUARES[2])],
        lens: (3.0, 0.0),
        sensors: [330.0, 806.0],
    },
];

/// The dark band with its lamps, front and rear.
pub fn faces(car: &mut Car) -> Result<()> {
    SIDES.iter().try_for_each(|side| {
        band(car, side)?;
        lamps(car, side)
    })
}

/// The bumpers with their air slots, and the plates under them.
pub fn bumper_ahead(car: &mut Car) -> Result<()> {
    bumper(car, &SIDES[0])?;
    plate(car, &SIDES[0])?;
    intake(car)
}

/// The rear bumper with its plate.
pub fn bumper_behind(car: &mut Car) -> Result<()> {
    bumper(car, &SIDES[1])?;
    plate(car, &SIDES[1])
}

/// The tailgate and the spoiler over it.
pub fn back(car: &mut Car) -> Result<()> {
    tailgate(car)?;
    spoiler(car)
}

/// The space of the dark band, smaller by `less` on all sides, as a solid across the whole car.
fn opening(shapes: &mut Shapes, side: &Side, less: f64) -> Result<Body> {
    lowered(shapes, side, less, 0.0)
}

/// The same with its lower side so much lower.
fn lowered(shapes: &mut Shapes, side: &Side, less_: f64, down: f64) -> Result<Body> {
    let far = side.end.corner.0 + side.end.ahead * 700.0;
    let top = |x: f64| line(x) - TOP - less_;
    let end = |z: f64| (side.band_end)(z) + side.end.ahead * less_;
    let (arch, above) = side.low;
    let low = arch.0 - 30.0;
    let high = end(top(end(1_040.0)));
    let corners = [(end(low), low, 0.0), (far, low, 0.0), (far, top(far), 0.0), (high, top(high), 6.0)];
    let whole = push(shapes, Axis::Y, &[Drawing::Corners(corners.to_vec())], -1_200.0, 1_200.0)?;
    let below = below_arch(shapes, arch, above + less_ - down)?;
    less(shapes, &whole, &[below])
}

/// The opening for the rear lamps, for the panels around it.
pub fn rear_opening(shapes: &mut Shapes, less: f64) -> Result<Body> {
    opening(shapes, &SIDES[1], less)
}

/// A part of a dark band in its pieces, `less` smaller than their place at the seams. The front band is one piece. The
/// rear one is three: the middle one belongs to the tailgate and opens with it, the outer ones stay with the body.
fn divided(shapes: &mut Shapes, side: &Side, less: f64, part: Body) -> Result<Vec<Body>> {
    if side.end.ahead < 0.0 {
        return Ok(vec![part]);
    }
    let by = GAP / 2.0 + less;
    let places = [within_tailgate(shapes, -by)?, beside_tailgate(shapes, 1.0, by)?, beside_tailgate(shapes, -1.0, by)?];
    places.iter().map(|place| common(shapes, &[&part, place])).collect()
}

/// The dark band: a frame that closes the recess, a clear pane over all of it, its back, upright ribs, and the line of
/// light.
fn band(car: &mut Car, side: &Side) -> Result<()> {
    let end = side.end;
    let reach = (side.band_end)(980.0) - end.ahead * 60.0;
    let (low, high) = (side.low.0.0 - 10.0 - DOWN, 1_160.0);
    let rays = move |u: f64, v: f64| {
        let top = surface(body, &end.around(reach, u, high - 80.0)).x;
        end.around(reach, u, low + (line(top) - 3.0 - low) * v)
    };
    let (outer, inner) = (opening(&mut car.shapes, side, 0.5)?, opening(&mut car.shapes, side, 5.5)?);
    let shapes = &mut car.shapes;
    let block = panel(shapes, body, (-3.25, -side.deep), &[], &rays)?;
    let blocks = common(shapes, &[&block, &outer])?;
    let blocks = divided(shapes, side, 0.0, blocks)?;
    let rooms = divided(shapes, side, 5.0, inner)?;
    for (block, room) in blocks.iter().zip(rooms) {
        let ring = less(&car.shapes, block, &[room])?;
        car.add(trim("band frame", Look::Black, side.group), &ring)?;
    }
    let shapes = &mut car.shapes;
    // The clear lens closes the band flush with the paint. It lies on the frame
    let pane = panel(shapes, body, (0.0, -3.0), &[], &rays)?;
    let front = lowered(shapes, side, side.lens.0, side.lens.1)?;
    let pane = common(shapes, &[&pane, &front])?;
    for pane in divided(shapes, side, 0.0, pane)? {
        car.add(trim("band glass", Look::Lens, side.group), &pane)?;
    }
    let shapes = &mut car.shapes;
    let back = panel(shapes, body, (-side.deep - 0.4, -side.deep - 3.6), &[], &rays)?;
    // Its edge lies behind the wall of the frame, half a millimetre outside of its inner side. In front it goes on below
    // the band, behind the edge of the bumper, so that nobody can look into the car there
    let room = lowered(shapes, side, 5.0, if end.ahead < 0.0 { DOWN + 4.0 } else { 0.0 })?;
    let back = common(shapes, &[&back, &room])?;
    for back in divided(shapes, side, 0.5, back)? {
        car.add(trim("band panel", Look::Black, side.group), &back)?;
    }
    // The light lies on the line, almost flush with the panels, and tapers into the shoulder beyond the band
    let tip = taper(end.ahead).1;
    let rays = move |half: f64| {
        move |u: f64, v: f64| {
            let x = surface(body, &end.around(tip, u, 1_060.0)).x;
            end.around(tip, u, line(x) + half * (2.0 * v - 1.0))
        }
    };
    let bar = rays(8.0);
    let made = cut_of(&mut car.shapes, body, (-0.8, -13.0), &bar, Axis::Y, &[light(end.ahead)], (-1_200.0, 1_200.0))?;
    for made in divided(&mut car.shapes, side, 0.0, made)? {
        car.add(trim("light line", side.light, side.group), &made)?;
    }
    // Its carrier closes the gaps around it
    let back = rays(12.0);
    let made = panel(&mut car.shapes, body, (-13.5, -17.5), &[], &back)?;
    let made = less(&car.shapes, &made, &[outer])?;
    for made in divided(&mut car.shapes, side, 0.0, made)? {
        car.add(trim("light carrier", Look::Black, side.group), &made)?;
    }
    // The ribs stand upright between the lamps: in front as vanes, at the rear as low lines on a closed panel
    let (count, pitch, wide, proud) = if end.ahead < 0.0 { (32, 15.0, 5.0, 15.0) } else { (40, 12.0, 4.0, 1.5) };
    let top = line(end.corner.0 + end.ahead * 250.0) - TOP - 11.0;
    for i in -count..=count {
        let y = pitch * f64::from(i);
        let arch = if side.end.ahead < 0.0 { shelf(y) } else { sill_of_band(y) };
        let foot = arch + side.low.1 + 6.5;
        // Each follows the face from its foot to its top, just before the back of the band
        let heights = (0..=4).map(|k| foot + (top - foot) * f64::from(k) / 4.0);
        let place = |z: f64, y: f64| meet(body, &end.straight(y, z), 0.1 - side.deep).map(|p| p.x * end.ahead);
        let back = heights.map(|z| Ok((place(z, y - wide / 2.0)?.max(place(z, y + wide / 2.0)?) * end.ahead, z)));
        let back: Vec<Flat> = back.collect::<Result<_>>()?;
        let mut outline = back.clone();
        outline.extend(back.iter().rev().map(|(x, z)| (x + end.ahead * proud, *z)));
        let rib = trim("rib", Look::Piano, side.group);
        car.plate(rib, Axis::Y, &[Drawing::sharp(&outline)], y - wide / 2.0, y + wide / 2.0)?;
    }
    if end.ahead > 0.0 {
        // The pads of the tailgate and of its frame carry the rear one
        return Ok(());
    }
    // A dark lip behind the edge of the wing closes the gap at its ends
    car.both(|car| {
        let (low, high) = (shelf(860.0) + 2.0, line(end.corner.0) - TOP - 3.0);
        let rays = |u: f64, v: f64| {
            let z = low + (high - low) * v;
            ray(at((side.band_end)(z) - 0.2 + 14.0 * u, 600.0, z), Vec3::Y)
        };
        let lip = panel(&mut car.shapes, body, (-SHEET - 0.25, -SHEET - 2.75), &[], &rays)?;
        car.add(trim("band lip", Look::Black, side.group), &lip)
    })?;
    // Brackets on the beam behind it carry the front one
    for y in [-420.0, -220.0, 220.0, 420.0] {
        car.shape(trim("band bracket", Look::Black, side.group), |shapes| {
            let ((back, _), _) = LOCK;
            let bracket = Drawing::rectangle((-840.0, y - 16.0), (back - 0.25, y + 16.0), 0.0);
            let bracket = push(shapes, Axis::Z, &[bracket], 977.0, 981.0)?;
            let rays = |u: f64, v: f64| end.straight(y - 24.0 + 48.0 * u, 965.0 + 28.0 * v);
            let beyond = panel(shapes, body, (80.0, -side.deep - 3.75), &[], &rays)?;
            less(shapes, &bracket, &[beyond])
        })?;
    }
    Ok(())
}

/// The lamps hang from the line of light. Each is a nest of rounded squares that goes down in steps behind the lens: a
/// housing with a border of light in it, dark steps, and a lens before its reflector on the ground.
fn lamps(car: &mut Car, side: &Side) -> Result<()> {
    let end = side.end;
    let top = line(end.corner.0 + end.ahead * 190.0) - TOP - 13.0;
    let zone = if end.ahead < 0.0 { (-1_000.0, -400.0) } else { (3_600.0, 4_300.0) };
    car.both(|car| {
        // The same rays as those of the band, so that all depths agree in the corner
        let reach = (side.band_end)(980.0) - end.ahead * 60.0;
        let first = ((end.corner.0 - reach) * end.ahead).max(1.0);
        let first = 0.5 * (first - 50.0).max(0.0) / (first + 1_080.0);
        let rays = |u: f64, v: f64| end.around(reach, first + (0.46 - first) * u, top - 124.0 + 134.0 * v);
        let mut slice = |tag: Tag, levels: (f64, f64), drawings: &[Drawing]| -> Result<()> {
            let made = cut_of(&mut car.shapes, body, levels, &rays, Axis::X, drawings, zone)?;
            car.add(tag, &made)
        };
        for (i, (from, size)) in (0..).zip(side.lamps) {
            let group = side.group + 1 + i;
            let shape = |less: f64| {
                let radius = (0.2 * size - less).max(0.07 * size);
                Drawing::rectangle((from + less, top - size + less), (from + size - less, top - less), radius)
            };
            slice(trim("lamp housing", Look::Piano, group), (-3.75, -side.deep), &[shape(0.0), shape(3.0)])?;
            slice(trim("ring light", side.light, group), (-8.0, -14.0), &[shape(3.25), shape(9.25)])?;
            // Each step is as large as the next smaller lamp; the smallest one has a step of its own
            let steps = match i {
                0 => vec![11.5],
                1 => vec![(size - side.lamps[0].1) / 2.0],
                _ => vec![(size - side.lamps[1].1) / 2.0, (size - side.lamps[0].1) / 2.0],
            };
            let mut outer = 3.25;
            for (step, inner) in (0..).zip(&steps) {
                let levels = (-14.25 - 5.5 * f64::from(step), -side.deep);
                // The last one is of metal, so that its square can be seen
                let look = if inner == &steps[steps.len() - 1] { Look::Rail } else { Look::Black };
                slice(trim("lamp bezel", look, group), levels, &[shape(outer), shape(*inner)])?;
                outer = inner + 0.25;
            }
            let ground = 11.0 - side.deep;
            // Its front is dull, so that no lamp seems to be lit by what it mirrors
            slice(trim("lamp module", Look::Dull, group), (ground, ground - 3.0), &[shape(outer)])?;
            slice(trim("lamp reflector", Look::Cast, group), (ground - 7.0, -side.deep), &[shape(outer)])?;
        }
        // The turn lamp begins beside the outer lamp and ends before the edge of the band
        let height = top - 27.0;
        let (mut from, mut to) = (end.corner.0, end.corner.0 + end.ahead * 400.0);
        for _ in 0..40 {
            let middle = 0.5 * (from + to);
            let inside = body(at(middle, side.lamps[2].0 + side.lamps[2].1 + 12.0, height)) < -24.0;
            (from, to) = if inside { (middle, to) } else { (from, middle) };
        }
        let last = (side.band_end)(height) + end.ahead * 3.0;
        let turn = |u: f64, v: f64| ray(at(from + (last - from) * u, 600.0, height - 5.0 + 10.0 * v), Vec3::Y);
        let made = panel(&mut car.shapes, body, (-16.0, -24.0), &[], &turn)?;
        let room = opening(&mut car.shapes, side, 5.8)?;
        let made = common(&car.shapes, &[&made, &room])?;
        car.add(trim("turn lamp", Look::Amber, side.group + 4), &made)
    })
}

/// A height at which there is a bumper in front of every place of it.
const MIDDLE: f64 = 780.0;

/// A bumper: its beam, its dark body with the openings, and what is in them.
fn bumper(car: &mut Car, side: &Side) -> Result<()> {
    let (end, front) = (side.end, side.end.ahead < 0.0);
    // The beam goes back over the wheel as far as its upper edge meets the arch, the dark body below it less far
    let out = move |u: f64, z: f64| end.around(side.axle + end.ahead * if front { 170.0 } else { 205.0 }, u, z);
    let turns = |p: Vec3| {
        // Its upper side reaches back below the band, which stands deepest in the middle
        let high = if front { shelf(p.y) } else { SHELF.1 };
        ((BEAM.0, 0.0), (high - 27.0, 32.0 + 0.65 * recess(end.ahead, p.y)))
    };
    let mut knives = Vec::new();
    for hand in [1.0, -1.0] {
        let wheel = Drawing::circle((side.axle, crate::plan::WHEEL), UNDER);
        knives.push(push(&mut car.shapes, Axis::Y, &[wheel], 300.0 * hand, 1_200.0 * hand)?);
    }
    let zone = if front { (-1_100.0, -500.0) } else { (3_700.0, 4_300.0) };
    let mut holes = knives.clone();
    if !front {
        holes.push(push(&mut car.shapes, Axis::X, &[plates::outline(0.0)], zone.0, zone.1)?);
    }
    let rays = folded(side.bumper, MIDDLE, out, turns);
    let made = panel(&mut car.shapes, side.bumper, (0.0, -SHEET - 0.5), &[], &rays)?;
    let made = less(&car.shapes, &made, &holes)?;
    let below = if front {
        below_arch(&mut car.shapes, ARCHES.0, 0.0)?
    } else {
        push(
            &mut car.shapes,
            Axis::X,
            &[Drawing::rectangle((-1_200.0, 500.0), (1_200.0, SHELF.1), 0.0)],
            2_500.0,
            4_500.0,
        )?
    };
    let made = common(&car.shapes, &[&made, &below])?;
    let name = if front { "front bumper" } else { "rear bumper" };
    car.add(tag(name, Look::Paint, Stage::Panels, side.group + 5), &made)?;
    let turns = |_: Vec3| ((BEAM.2 + 42.0, 62.0), (BEAM.0 + 16.0, 0.0));
    let out = move |u: f64, z: f64| end.around(side.axle + end.ahead * 440.0, u, z);
    let rays = folded(side.floor, MIDDLE, out, turns);
    let made = panel(&mut car.shapes, side.floor, (-STEP, -STEP - 3.0), &[], &rays)?;
    let mut holes = knives;
    let mut openings: Vec<Drawing> = Vec::new();
    if front {
        openings.push(AIR.outline(0.0));
    } else {
        openings.extend([REFLECTOR.outline(0.0), REFLECTOR.mirrored().outline(0.0)]);
    }
    openings.extend([HOOK.outline(0.0), HOOK.mirrored().outline(0.0)]);
    openings.extend(side.sensors.into_iter().filter(|y| !in_hollow(side, *y)).flat_map(sensor_holes));
    for opening in &openings {
        holes.push(push(&mut car.shapes, Axis::X, std::slice::from_ref(opening), zone.0, zone.1)?);
    }
    for (_, bolt) in skid_bolts(side.floor, end)? {
        holes.push(bar(&mut car.shapes, bolt.from + bolt.way * 20.0, bolt.from - bolt.way * 40.0, BOLT_HOLE)?);
    }
    let made = less(&car.shapes, &made, &holes)?;
    let name = if front { "front skirt" } else { "rear skirt" };
    car.add(tag(name, Look::Cladding, Stage::Cladding, side.group + 6), &made)?;
    // Clips on its upper edge carry the painted bumper
    for middle in [0.06, 0.18, 0.30, 0.42, 0.58, 0.70, 0.82, 0.94] {
        let rays =
            |u: f64, v: f64| end.around(side.axle + end.ahead * 440.0, middle - 0.01 + 0.02 * u, 703.0 + 10.0 * v);
        let clip = panel(&mut car.shapes, side.bumper, (-SHEET - 0.75, -STEP + 0.25), &[], &rays)?;
        car.add(trim("bumper clip", Look::Black, side.group + 6), &clip)?;
    }
    // Sensors, and the eyes for towing in their pockets
    car.both(|car| {
        for y in side.sensors {
            let rays = |u: f64, v: f64| end.straight(y - 14.0 + 28.0 * u, SENSOR - 14.0 + 28.0 * v);
            let disc = Drawing::circle((y, SENSOR), 11.6);
            let face = -STEP - if in_hollow(side, y) { HOLLOW } else { 0.0 };
            let levels = (face - 1.0, face - 14.0);
            let made = cut_of(&mut car.shapes, side.floor, levels, &rays, Axis::X, &[disc], zone)?;
            car.add(trim("distance sensor", Look::Black, side.group + 7), &made)?;
        }
        frame(car, side, &HOOK, side.pocket)?;
        // A wall closes the pocket around the arm of the eye, which comes from below
        let (y0, y1) = (HOOK.low.0 - 4.0, HOOK.high.0 + 4.0);
        let rays = |u: f64, v: f64| end.straight(y0 + (y1 - y0) * u, 404.0 + 104.0 * v);
        let middle = (HOOK.low.0 + HOOK.high.0) / 2.0;
        let arm = Drawing::rectangle((middle - 12.0, 380.0), (middle + 12.0, 488.0), 0.0);
        let arm = push(&mut car.shapes, Axis::X, &[arm], zone.0, zone.1)?;
        let levels = (-STEP - side.pocket + 8.0, -STEP - side.pocket + 5.0);
        let wall = cut_of(&mut car.shapes, side.bumper, levels, &rays, Axis::X, &[HOOK.outline(4.3)], zone)?;
        let wall = less(&car.shapes, &wall, &[arm])?;
        car.add(trim("pocket wall", Look::Black, side.group + 8), &wall)?;
        car.shape(trim("tow eye", Look::Rail, side.group + 8), |shapes| tow_eye(shapes, side))
    })
}

/// Whether a sensor of this end stands in the hollow around the air openings.
fn in_hollow(side: &Side, y: f64) -> bool {
    side.end.ahead < 0.0 && y < AIR.high.0
}

/// The holes for a sensor on both sides.
fn sensor_holes(y: f64) -> [Drawing; 2] {
    [y, -y].map(|y| Drawing::circle((y, SENSOR), 12.0))
}

/// An eye for towing with its foot behind the opening: the front one stands on the side of the rail, the rear one on
/// the panel at the end of the floor.
fn tow_eye(shapes: &mut Shapes, side: &Side) -> Result<Body> {
    let (ahead, middle) = (side.end.ahead, (HOOK.low.0 + HOOK.high.0) / 2.0);
    let tip = meet(side.floor, &side.end.straight(middle, 456.0), 0.0)?.x - ahead * 4.0;
    let (neck, foot) = if ahead < 0.0 {
        // The arm rises behind the opening, for the bar to the rail runs above its frame
        let root = RAIL_ENDS.0 + 34.0;
        let neck = vec![(RAIL_ENDS.0 - 12.0, 486.0, 0.0), (RAIL_ENDS.0 - 6.0, 524.0, 0.0), (root, 524.0, 0.0)];
        (neck, cube(shapes, (RAIL_ENDS.0 - 6.0, RAIL.0.1, 484.0), (root, middle + 11.0, 524.0))?)
    } else {
        let root = RAIL_ENDS.1 + 3.0;
        let foot = cube(shapes, (root, middle - 32.0, 472.0), (root + 6.0, middle + 32.0, 500.0))?;
        (vec![(root, 486.0, 0.0)], foot)
    };
    let root = neck[neck.len() - 1].0;
    let mut outline = vec![(tip, 426.0, 26.0), (tip, 486.0, 26.0)];
    outline.extend(neck);
    outline.push((root, 440.0, 0.0));
    let hole = Drawing::circle((tip - ahead * 32.0, 456.0), 16.0);
    let arm = push(shapes, Axis::Y, &[Drawing::Corners(outline), hole], middle - 11.0, middle + 11.0)?;
    one(shapes, &[arm, foot])
}

/// The sensors in a bumper stand so high.
const SENSOR: f64 = 652.0;

/// An opening in a bumper as a rectangle in the front view.
struct Opening {
    low: Flat,
    high: Flat,
    radius: f64,
    /// The panel that it is in lies so much deeper than the dark body of the bumper.
    set: f64,
}

/// The hollow in the front bumper around the three openings for the air.
const AIR: Opening = Opening { low: (-756.0, 516.0), high: (756.0, 686.0), radius: 34.0, set: 0.0 };
/// The opening for the air to the radiator.
const INTAKE: Opening = Opening { low: (-555.0, 552.0), high: (555.0, 668.0), radius: 26.0, set: HOLLOW };
/// The upright opening before a front wheel, with a lamp in it. Its air goes through a duct to the wheel.
const VENT: Opening = Opening { low: (640.0, 534.0), high: (734.0, 668.0), radius: 20.0, set: HOLLOW };
/// The opening for an eye for towing.
const HOOK: Opening = Opening { low: (512.0, 408.0), high: (596.0, 504.0), radius: 18.0, set: 0.0 };
/// The opening for a reflector in the rear.
const REFLECTOR: Opening = Opening { low: (560.0, 586.0), high: (780.0, 616.0), radius: 10.0, set: 0.0 };

/// The hole in a front wheel house at the end of the duct from the opening before the wheel.
pub fn duct_end(shapes: &mut Shapes) -> Result<Body> {
    push(shapes, Axis::X, &[VENT.outline(16.0)], FRONT - 600.0, FRONT - 400.0)
}

impl Opening {
    fn outline(&self, less: f64) -> Drawing {
        let (low, high) = (self.low, self.high);
        Drawing::rectangle((low.0 + less, low.1 + less), (high.0 - less, high.1 - less), (self.radius - less).max(1.0))
    }

    fn mirrored(&self) -> Opening {
        Opening { low: (-self.high.0, self.low.1), high: (-self.low.0, self.high.1), ..*self }
    }
}

/// The frame of an opening goes `deep` into the car from the panel around it.
fn frame(car: &mut Car, side: &Side, opening: &Opening, deep: f64) -> Result<()> {
    let end = side.end;
    let ((y0, z0), (y1, z1)) = (opening.low, opening.high);
    let rays = move |u: f64, v: f64| end.straight(y0 - 4.0 + (y1 - y0 + 8.0) * u, z0 - 4.0 + (z1 - z0 + 8.0) * v);
    let zone = if end.ahead < 0.0 { (-1_100.0, -500.0) } else { (3_700.0, 4_300.0) };
    let drawings = [opening.outline(0.5), opening.outline(4.0)];
    let levels = (-STEP - opening.set + 3.0, -STEP - opening.set - deep);
    let made = cut_of(&mut car.shapes, side.bumper, levels, &rays, Axis::X, &drawings, zone)?;
    car.add(trim("opening frame", Look::Black, side.group + 8), &made)
}

/// What is in the openings of the front: bars and flaps for the air, lamps for fog, and the holder of the number plate.
fn intake(car: &mut Car) -> Result<()> {
    let side = &SIDES[0];
    let end = side.end;
    let group = side.group + 9;
    // One hollow in the dark body holds all three openings
    frame(car, side, &AIR, HOLLOW + 3.0)?;
    let rays = move |u: f64, v: f64| end.straight(764.0 * (2.0 * u - 1.0), 512.0 + 178.0 * v);
    let mut holes = vec![AIR.outline(4.3), INTAKE.outline(0.0), VENT.outline(0.0), VENT.mirrored().outline(0.0)];
    holes.extend(side.sensors.into_iter().filter(|y| in_hollow(side, *y)).flat_map(sensor_holes));
    let levels = (-STEP - HOLLOW, -STEP - HOLLOW - 3.0);
    let made = cut_of(&mut car.shapes, front_floor, levels, &rays, Axis::X, &holes, (-1_100.0, -500.0))?;
    car.add(trim("air panel", Look::Black, group), &made)?;
    frame(car, side, &INTAKE, 42.0)?;
    let ((y0, z0), (y1, z1)) = (INTAKE.low, INTAKE.high);
    for i in 0..5 {
        let z = z0 + 4.0 + (z1 - z0 - 8.0) * (f64::from(i) + 0.5) / 5.0;
        let half = y1 - if i == 0 || i == 4 { 9.9 } else { 4.4 };
        let rays = move |u: f64, v: f64| end.straight(half * (2.0 * u - 1.0), z - 4.0 + 8.0 * v);
        let made = panel(&mut car.shapes, front_floor, (BLADE, BLADE - 14.0), &[], &rays)?;
        car.add(trim("intake bar", Look::Black, group), &made)?;
    }
    // The flaps stand right behind the bars, before the radiator
    let deep = meet(front_floor, &end.straight(y1, 600.0), 0.0)?.x + 18.5 - BLADE;
    for i in 0..4 {
        let z = z0 + 12.5 + 24.5 * f64::from(i);
        let blade = [(deep, z - 1.5), (deep + 22.0, z + 18.0), (deep + 22.0, z + 21.5), (deep, z + 2.0)];
        car.plate(trim("air flap", Look::Black, group), Axis::Y, &[Drawing::sharp(&blade)], y0 + 18.0, y1 - 18.0)?;
    }
    // They turn between two holders on the frame of the opening
    for y in [y0 + 4.3, y1 - 17.7] {
        let holder = Drawing::rectangle((deep + 2.0, z0 + 27.0), (deep + 24.0, z1 - 27.0), 0.0);
        car.plate(trim("flap holder", Look::Black, group), Axis::Y, &[holder], y, y + 13.4)?;
    }
    // Beside the radiator a wall from its tank to the holder sends all the air through it
    car.both(|car| {
        car.shape(trim("air guide", Look::Black, group), |shapes| {
            let near = deep + 24.25;
            let wall = Drawing::rectangle((346.0, z0 + 4.5), (y1 - 4.5, z1 + 2.0), 0.0);
            let wall = push(shapes, Axis::X, &[wall], near, near + 2.5)?;
            let pad = cube(shapes, (near + 2.0, 348.0, z0 + 20.0), (RAIL_ENDS.0 - 28.25, 362.0, z1 - 8.0))?;
            one(shapes, &[wall, pad])
        })
    })?;
    plates::front(car, (z0 + z1) / 2.0, BLADE + 0.25)?;
    car.both(|car| {
        frame(car, side, &VENT, 45.0)?;
        let ((y0, z0), (y1, z1)) = (VENT.low, VENT.high);
        let rays = move |u: f64, v: f64| end.straight(y0 + (y1 - y0) * u, z0 + (z1 - z0) * v);
        let mut slice = |tag: Tag, levels: (f64, f64), drawings: &[Drawing]| -> Result<()> {
            let made = cut_of(&mut car.shapes, front_floor, levels, &rays, Axis::X, drawings, (-1_100.0, -500.0))?;
            car.add(tag, &made)
        };
        let lamp = |less: f64| {
            Drawing::rectangle((y1 - 36.0 + less, z0 + 12.0 + less), (y1 - 12.0 - less, z1 - 12.0 - less), 7.0 - less)
        };
        // It is dark as long as there is no fog, so that the front has one line of light only
        slice(trim("fog lamp housing", Look::Black, group), (BLADE, BLADE - 26.0), &[lamp(0.0), lamp(3.0)])?;
        slice(trim("fog lamp lens", Look::Lens, group), (BLADE - 2.0, BLADE - 5.0), &[lamp(3.5)])?;
        slice(trim("fog lamp reflector", Look::Rail, group), (BLADE - 16.0, BLADE - 25.0), &[lamp(3.5)])?;
        for i in 0..3 {
            let z = z0 + 42.0 + 32.0 * f64::from(i);
            let vane = Drawing::rectangle((y0 + 4.5, z - 3.0), (y1 - 36.4, z + 3.0), 0.6);
            slice(trim("vent bar", Look::Black, group), (BLADE, BLADE - 20.0), &[vane])?;
        }
        // A duct leads the air on through the wheel house, along the wheel
        car.shape(trim("air duct", Look::Black, group), |shapes| {
            let duct = [VENT.outline(4.3), VENT.outline(6.8)];
            let duct = push(shapes, Axis::X, &duct, -850.0, FRONT - 400.0)?;
            let rays =
                |u: f64, v: f64| end.straight(y0 - 10.0 + (y1 - y0 + 20.0) * u, z0 - 10.0 + (z1 - z0 + 20.0) * v);
            let beyond = panel(shapes, front_floor, (120.0, BLADE - 27.0), &[], &rays)?;
            let house = Drawing::circle((FRONT, crate::plan::WHEEL), HOUSE.0 + HOUSE_SHEET + 0.3);
            let house = push(shapes, Axis::Y, &[house], 500.0, 900.0)?;
            less(shapes, &duct, &[beyond, house])
        })
    })
}

/// The front of the blades in the openings for the air, 17 mm behind the edge of the hollow.
const BLADE: f64 = -STEP - HOLLOW - 17.0;

/// The radius of the holes for the screws M10 of a skid plate.
pub const BOLT_HOLE: f64 = 5.4;
/// Their heads lie so far below the face from which their length counts.
const SUNK: f64 = 1.0;
/// The radius of the rolled edge of a skid plate.
const ROLLED: f64 = 5.0;

/// The bolts of a skid plate, for the plate and for the skirt behind it: the place of each in the front view, and the
/// place and the direction of its head on the face of the plate.
pub fn skid_bolts(floor: Form, end: End) -> Result<Vec<(Flat, Ray)>> {
    let bolt = |(y, z): Flat| {
        let place = meet(floor, &end.straight(y, z), 0.0)?;
        let way = square_to(floor, place);
        Ok(((y, z), ray(place - way * 1.5, way)))
    };
    SKID_SCREWS.into_iter().map(bolt).collect()
}

/// The plate of metal below a bumper, with raised ribs and visible bolts, and the plate below the car behind it.
fn plate(car: &mut Car, side: &Side) -> Result<()> {
    let end = side.end;
    let name = |front, rear| if end.ahead < 0.0 { front } else { rear };
    let titanium = |name, group| tag(name, Look::Skid, Stage::Cladding, group);
    let high = 508.0;
    let out = move |u: f64, z: f64| end.straight(500.0 * (2.0 * u - 1.0), z);
    let turns = |_: Vec3| ((BEAM.2 + 42.0, 78.0), (high + 8.0, 0.0));
    let rays = folded(side.floor, MIDDLE, out, turns);
    let zone = if end.ahead < 0.0 { (-1_100.0, -500.0) } else { (3_700.0, 4_300.0) };
    // It is wider at the top
    let half = |z: f64| 478.0 - 0.325 * (high - z);
    let foot = half(280.0);
    let outline = Drawing::soft(&[(-foot, 280.0), (foot, 280.0), (half(high), high), (-half(high), high)], 24.0);
    let made = cut_of(&mut car.shapes, side.floor, (-2.0, -8.0), &rays, Axis::X, &[outline], zone)?;
    // Its edge is rolled up: from below the car up one side, over the top and down the other side
    let spot = |ray: Ray| meet(side.floor, &ray, -1.0 - ROLLED);
    let flank = |v: f64| -> Result<Vec3> {
        let near = spot(rays(0.94, v))?;
        spot(rays(0.5 + (half(near.z) - 3.0) / 1_000.0, v))
    };
    let mut path = [0.02, 0.07, 0.12, 0.17, 0.22, 0.4, 0.7].map(flank).into_iter().collect::<Result<Vec<_>>>()?;
    let mirrored: Vec<Vec3> = path.iter().rev().map(|p| at(p.x, -p.y, p.z)).collect();
    let (top, wide) = (high - 3.0, half(high) - 4.0);
    for i in 0..=8 {
        path.push(spot(end.straight(wide * (1.0 - f64::from(i) / 4.0), top))?);
    }
    path.extend(mirrored);
    let edge = bent_pipe(&mut car.shapes, &path, ROLLED, 20.0, None)?;
    let mut all = vec![made, edge];
    for i in -3..=3 {
        let y = 104.0 * f64::from(i);
        let rib = Drawing::rectangle((y - 15.0, 384.0), (y + 15.0, 478.0), 14.9);
        let flat = move |u: f64, v: f64| end.straight(y - 18.0 + 36.0 * u, 380.0 + 102.0 * v);
        all.push(cut_of(&mut car.shapes, side.floor, (4.0, -5.0), &flat, Axis::X, &[rib], zone)?);
    }
    let made = one(&car.shapes, &all)?;
    // The bolts go through the skirt to the beam behind it
    let bolts = skid_bolts(side.floor, end)?;
    let holes: Vec<(Vec3, Vec3)> =
        bolts.iter().map(|(_, bolt)| (bolt.from + bolt.way * 20.0, bolt.from - bolt.way * 20.0)).collect();
    let mut made = drilled(&mut car.shapes, &made, &holes, BOLT_HOLE)?;
    for (_, bolt) in &bolts {
        let face = |by: f64| bolt.from + bolt.way * (by - SUNK);
        let room = cone(
            &mut car.shapes,
            Circle { centre: face(-4.7), radius: BOLT_HOLE + 0.2 },
            Circle { centre: face(6.0), radius: BOLT_HOLE + 10.9 },
        )?;
        made = less(&car.shapes, &made, &[room])?;
    }
    car.add(titanium(name("front skid plate", "rear skid plate"), side.group + 10), &made)?;
    for (_, bolt) in bolts {
        let length = if end.ahead < 0.0 { 32.4 } else { 32.7 };
        let face = bolt.from - bolt.way * SUNK;
        car.sunk(trim("sunk screw M10", Look::Rail, side.group + 10), face, bolt.way, 10.0, length - SUNK)?;
    }
    let tip = meet(side.floor, &end.straight(0.0, 380.0), 0.0)?.x - end.ahead * 74.0;
    let flat = BEAM.2 + 1.7;
    let bent = [(tip, flat - 4.0), (tip - end.ahead * 130.0, SKID), (side.axle - end.ahead * 420.0, SKID)];
    let mut points: Vec<Flat> = bent.to_vec();
    points.extend(bent.iter().rev().map(|(x, z)| (*x, z + 4.0)));
    car.plate(
        tag("under plate", Look::Frame, Stage::Cladding, side.group + 11),
        Axis::Y,
        &[Drawing::sharp(&points)],
        -360.0,
        360.0,
    )
}

/// The tailgate: a lower and an upper skin with the dark band between them, the rear window, and the number plate.
fn tailgate(car: &mut Car) -> Result<()> {
    let side = &SIDES[1];
    let end = side.end;
    let group = side.group + 12;
    let paint = |name| tag(name, Look::Paint, Stage::Panels, group);
    let zone = (3_600.0, 4_300.0);
    let half = |z: f64| past_tail_seam(z) + 15.0;
    let within = within_tailgate(&mut car.shapes, -GAP / 2.0)?;
    let rays = move |u: f64, v: f64| {
        let z = SHELF.1 + GAP + 110.0 * v;
        end.straight(half(z) * (2.0 * u - 1.0), z)
    };
    let made = panel(&mut car.shapes, body, (0.0, -SHEET), &[], &rays)?;
    let band = opening(&mut car.shapes, side, 0.0)?;
    let made = less(&car.shapes, &common(&car.shapes, &[&made, &within])?, &[band])?;
    car.add(paint("tailgate lower skin"), &made)?;
    // It stands on the light, which runs along the line
    let (low, high) = (line(4_030.0) + 2.0, eaves(3_890.0) - GAP);
    let rays = move |u: f64, v: f64| {
        let z = low + (high - low) * v;
        end.straight(half(z) * (2.0 * u - 1.0), z)
    };
    let window = |less: f64| {
        let corners = [
            (-592.0 + less, 1_296.0 + less),
            (592.0 - less, 1_296.0 + less),
            (552.0 - less, 1_664.0 - less),
            (-552.0 + less, 1_664.0 - less),
        ];
        Drawing::soft(&corners, 46.0 - less)
    };
    let made = panel(&mut car.shapes, whole, (0.0, -SHEET), &[], &rays)?;
    let hole = push(&mut car.shapes, Axis::X, &[window(0.0)], zone.0, zone.1)?;
    let light = push(&mut car.shapes, Axis::Y, &[light_space(1.0)], -1_200.0, 1_200.0)?;
    let made = less(&car.shapes, &common(&car.shapes, &[&made, &within])?, &[hole, light])?;
    car.add(paint("tailgate upper skin"), &made)?;
    let glass = |u: f64, v: f64| end.straight(600.0 * (2.0 * u - 1.0), 1_290.0 + 380.0 * v);
    let edge = GAP + MORE;
    let (reach, (upper, lower)) = BORDER;
    let mut slice = |name, look, levels: (f64, f64), drawings: &[Drawing]| -> Result<()> {
        let made = cut_of(&mut car.shapes, whole, levels, &glass, Axis::X, drawings, zone)?;
        car.add(tag(name, look, Stage::Glass, 3), &made)
    };
    slice("rear window", Look::Glass, (0.0, -5.0), &[window(edge)])?;
    slice("glass border", Look::Black, (upper - 5.0, lower - 5.0), &[window(edge + 0.5), window(edge + reach)])?;
    slice("rear window seal", Look::Rubber, (SEAL, -5.0), &[window(0.3), window(edge - 0.3)])?;
    plates::rear(car)?;
    car.both(|car| {
        frame(car, side, &REFLECTOR, 14.0)?;
        let rays = |u: f64, v: f64| end.straight(556.0 + 228.0 * u, 580.0 + 42.0 * v);
        let outline = [REFLECTOR.outline(4.5)];
        let made = cut_of(&mut car.shapes, rear_floor, (-STEP - 3.0, -STEP - 12.0), &rays, Axis::X, &outline, zone)?;
        car.add(trim("reflector", Look::Tail, side.group + 8), &made)
    })
}

/// The lower side of the edge over the rear window, with the high brake light in it.
fn spoiler(car: &mut Car) -> Result<()> {
    let group = SIDES[1].group + 13;
    let edge = |y: f64| 3_957.0 - 0.000_09 * y * y;
    let half = 700.0;
    let near = |y: f64| surface(whole, &BACK.straight(y, eaves(3_890.0) - 8.0)).x + 5.0;
    let steps = 12;
    let row = |from: f64, to: f64, x: &dyn Fn(f64) -> f64| -> Vec<Flat> {
        (0..=steps).map(|i| from + (to - from) * f64::from(i) / f64::from(steps)).map(|y| (x(y), y)).collect()
    };
    let mut points = row(-half + 80.0, half - 80.0, &|y| edge(y) + 20.0);
    points.extend(row(half - 80.0, -half + 80.0, &near));
    let z = eaves(3_957.0);
    // Its rear corners are round, as the roof is there
    let last = steps as usize;
    let corners = points.iter().enumerate().map(|(i, (x, y))| (*x, *y, if i == 0 || i == last { 45.0 } else { 0.0 }));
    let outline = Drawing::Corners(corners.collect());
    // It reaches the inner side of the roof
    car.shape(trim("spoiler underside", Look::Black, group), |shapes| {
        let plate = push(shapes, Axis::Z, &[outline], z + 1.0, z + 4.0)?;
        let rays = |u: f64, v: f64| BACK.straight(730.0 * (2.0 * u - 1.0), z - 4.0 + 13.0 * v);
        let beyond = panel(shapes, cap, (60.0, -SHEET - 0.25), &[], &rays)?;
        less(shapes, &plate, &[beyond])
    })?;
    let x = (edge(0.0) + near(0.0)) / 2.0;
    let light = Drawing::rectangle((x - 7.0, -210.0), (x + 7.0, 210.0), 6.9);
    car.plate(trim("high brake light", Look::Tail, group), Axis::Z, &[light], z - 5.0, z + 0.5)
}
