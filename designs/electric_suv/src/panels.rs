// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The painted panels and the cladding of the sides: what one sees of the car from outside, without the two ends of the
//! car. The side windows are in `windows.rs`, the roof and the windscreen in `top.rs`.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{arch_radius, belt, body, eaves, field, half_width, line, lip, pillar, ramp, sides, sill, whole};
use crate::kit::{Car, LEFT, MIDDLE, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{
    ARCH, ARCHES, BEAM, CHARGE_DOOR, DOORS, EDGE, FRONT, GAP, REAR, SHEET, SHELF, TAIL_HALF, TUB, WHEEL,
};
use crate::seam::{front_edge, lamp_end, light_space};
use crate::skin::{Form, Net, Ray, dome, ease, folded, lid, meet, panel, ray, surface};
use crate::solids::{less, push};
use crate::trim::{HANDLES, pocket};
use crate::windows::{glass_end, glass_start, post};
use echoes_kernel::{Body, Error, Result, Shapes, Vec3, common, mirror, moved};
use std::f64::consts::{FRAC_PI_2, PI};

/// The outer and the inner face of a painted panel.
pub const PAINTED: (f64, f64) = (0.0, -SHEET);
/// The panels reach so far below the cladding around a wheel.
pub const UNDER: f64 = EDGE - 10.0;

fn paint(name: &'static str, group: u32) -> Tag {
    tag(name, Look::Paint, Stage::Panels, group)
}

/// Rays to the side from a rectangle in the side view.
pub fn side(xs: (f64, f64), zs: (f64, f64)) -> impl Fn(f64, f64) -> Ray {
    move |u, v| ray(at(xs.0 + (xs.1 - xs.0) * u, 600.0, zs.0 + (zs.1 - zs.0) * v), Vec3::Y)
}

/// The space around a wheel, a cylinder on the right side.
pub fn arch(shapes: &mut Shapes, axle: f64, radius: f64) -> Result<Body> {
    push(shapes, Axis::Y, &[Drawing::circle((axle, WHEEL), radius)], 300.0, 1_100.0)
}

/// The front wings, and the door over the charge port in the left one.
pub fn wings(car: &mut Car) -> Result<()> {
    let made = wing(&mut car.shapes, false)?;
    car.add(paint("front wing", 13), &made)?;
    charge_door(car)
}

/// The sides behind the wings: doors, quarter panels and cladding.
pub fn sides_of(car: &mut Car) -> Result<()> {
    car.both(|car| {
        doors(car)?;
        quarter(car)?;
        cladding(car)
    })
}

/// The space below an arch over the whole width of the car, `by` higher than the arch.
pub fn below_arch(shapes: &mut Shapes, (low, more): (f64, f64), by: f64) -> Result<Body> {
    let radius = arch_radius(more) + by;
    let (top, half) = (low + more + by, 1_150.0);
    // The arc touches both sides of the corner at `half` from the middle
    let slope = half / (radius * radius - half * half).sqrt();
    let tip = top - radius + (radius * radius - half * half).sqrt() + slope * half;
    let end = |hand: f64| (hand * 1_200.0, tip - slope * 1_200.0, 0.0);
    let corners = vec![(-1_200.0, 500.0, 0.0), (1_200.0, 500.0, 0.0), end(1.0), (0.0, tip, radius), end(-1.0)];
    push(shapes, Axis::X, &[Drawing::Corners(corners)], -1_200.0, 4_500.0)
}

/// A ray from the inside of the right windscreen pillar at a height: `turn` is 0 to the front, a quarter of a circle to
/// the side.
pub fn from_pillar(turn: f64, z: f64) -> Ray {
    ray(at(glass_start(z) + 26.0, post(z) + GAP / 2.0, z), at(-turn.cos(), turn.sin(), 0.0))
}

/// A place in the seam between the bonnet and the foot of the right pillar, seen from above, and the way of the seam
/// there, forward and to the middle of the car. The seam is where a surface one gap outside of the pillar meets the body.
fn around_foot(turn: f64) -> Result<(Vec3, Vec3)> {
    let place = |turn: f64| -> Result<Vec3> {
        let mut z = 1_195.0;
        let mut place = Vec3::ZERO;
        // The body is nearly level here, so each round brings the height a hundred times nearer
        for _ in 0..4 {
            place = meet(pillar, &from_pillar(turn, z), GAP)?;
            z = meet(body, &ray(at(place.x, place.y, 1_100.0), Vec3::Z), 0.0)?.z;
        }
        Ok(at(place.x, place.y, 0.0))
    };
    let way = (place(turn - 0.02)? - place(turn + 0.02)?).unit();
    Ok((place(turn)?, way.ok_or_else(|| Error::argument("no seam at the foot of the pillar"))?))
}

/// Where two lines cross that lie in one level plane.
fn crossing((p, a): (Vec3, Vec3), (q, b): (Vec3, Vec3)) -> Vec3 {
    p + a * ((q - p).cross(b).z / a.cross(b).z)
}

/// The seam below the cover of the pillar meets the one before the door at this height, a little below the bonnet.
const FOOT: f64 = 1_177.0;

/// That seam beside the foot of the right pillar, level in the side of the body: its place at the door and its way
/// forward, seen from above.
fn beside_foot() -> Result<(Vec3, Vec3)> {
    let place = |x: f64| {
        let place = surface(sides, &ray(at(x, 600.0, FOOT), Vec3::Y));
        at(place.x, place.y, 0.0)
    };
    let (door, ahead) = (place(DOORS.0), place(DOORS.0 - 60.0));
    let way = (ahead - door).unit().ok_or_else(|| Error::argument("no seam beside the pillar"))?;
    Ok((door, way))
}

/// The corner of the seam around the foot of the right pillar, seen from above: the place at the door and the way along
/// the side, the place before the pillar and the way there, where both ways cross, and the radius of the arc between
/// them. The arc passes one gap outside of the pillar.
type Corner = ((Vec3, Vec3), (Vec3, Vec3), Vec3, f64);

/// See `Corner`.
fn foot_corner() -> Result<Corner> {
    let (door, leave) = (beside_foot()?, around_foot(0.35)?);
    let first = crossing(door, leave);
    // The ways run forward: the arc lies on the side to which both of them lead away from the crossing
    let middle = (leave.1 - door.1).unit().ok_or_else(|| Error::argument("no corner at the foot of the pillar"))?;
    let inside = first + middle * 90.0;
    let near = meet(pillar, &ray(at(inside.x, inside.y, 1_196.0), -middle), GAP)?;
    let less = (at(near.x, near.y, 0.0) - first).length();
    let half = door.1.dot(leave.1).clamp(-1.0, 1.0).acos() / 2.0;
    Ok((door, leave, first, less / (1.0 / half.cos() - 1.0)))
}

/// The edge of the bonnet around the foot of the right pillar, from before it as far as the door.
pub fn foot_seam() -> Result<Vec<Vec3>> {
    let (door, leave, first, radius) = foot_corner()?;
    let half = door.1.dot(leave.1).clamp(-1.0, 1.0).acos() / 2.0;
    let reach = radius * half.tan();
    let arc = |t: f64| {
        // Both ends of the arc lie `reach` from the crossing of the ways; between them it is a piece of a circle
        let (start, end) = (first + leave.1 * reach, first - door.1 * reach);
        let middle = (start + end) / 2.0;
        let out = (first - middle) / (first - middle).length();
        let (high, wide) = (radius * (1.0 - half.cos()), (end - start) / 2.0);
        let across = radius * half.sin() * t;
        middle + wide * t + out * ((radius * radius - across * across).sqrt() - radius + high)
    };
    let ahead = (1..=4).rev().map(|i| arc(-1.0) + leave.1 * (6.0 * f64::from(i)));
    let around = (-8..=8).map(|i| arc(f64::from(i) / 8.0));
    let beside = (1..=20).map(|i| arc(1.0) - door.1 * (3.0 * f64::from(i)));
    Ok(ahead.chain(around).chain(beside).map(|p| surface(body, &ray(at(p.x, p.y, 1_100.0), Vec3::Z))).collect())
}

/// The lower edge of the cover of the right pillar, one gap from the edge of the bonnet, place for place. Where the cover
/// rises out of the hollow the gap is level; beside the pillar both surfaces lean, and a part of it is height.
pub fn foot_edge(seam: &[Vec3]) -> Vec<Vec3> {
    let place = |i: usize| {
        let along = seam[(i + 1).min(seam.len() - 1)] - seam[i.saturating_sub(1)];
        let inward = at(along.y, -along.x, 0.0) / along.x.hypot(along.y);
        let place = |by: f64| {
            let place = seam[i] + inward * by;
            surface(pillar, &ray(at(place.x, place.y, 1_100.0), Vec3::Z))
        };
        let (mut low, mut high) = (0.0, GAP);
        for _ in 0..20 {
            let middle = (low + high) / 2.0;
            let gap = middle.hypot((place(middle).z - seam[i].z).max(0.0));
            *if gap < GAP { &mut low } else { &mut high } = middle;
        }
        place(high)
    };
    (0..seam.len()).map(place).collect()
}

/// The room for the cover of the right pillar, seen from above: what lies behind its edge. Beside the pillar the cover is
/// cut off level instead, square to its leaning side, and there this room is wider.
pub fn within_foot(edge: &[Vec3]) -> Drawing {
    let beyond = |last: Vec3, before: Vec3, far: f64| last + (last - before) * (far / (last - before).length());
    let (ahead, behind) = (beyond(edge[0], edge[1], 400.0), beyond(edge[edge.len() - 1], edge[edge.len() - 2], 900.0));
    let mut outline = vec![(behind.x, ahead.y, 0.0), (ahead.x, ahead.y, 0.0)];
    outline.extend(edge.iter().chain([&behind]).map(|p| (p.x, p.y + 6.0 * ease(p.x, 582.0, 594.0), 0.0)));
    Drawing::Corners(outline)
}

/// The room behind the bonnet, seen from above. Its front edge is one line of three arcs that go over into each other
/// without a bend: a long one before the windscreen, a shorter one, and one around the foot of the pillar at the width of
/// a seam. From there it runs level in the side of the body as far as the door.
fn behind_bonnet() -> Result<Drawing> {
    let (door, leave, first, near) = foot_corner()?;
    let turned = |a: Vec3, b: Vec3| (a.dot(b).clamp(-1.0, 1.0).acos() / 2.0).tan();
    let radius = 4_000.0_f64;
    // The long arc ends at this distance from the middle of the car: as far from the crossing with the way along the
    // pillar as the pillar itself is, so that one arc fits between them
    let end = |half: f64| {
        let ahead = (radius * radius - half * half).sqrt();
        let place = at(HOOD_END + radius - ahead, half, 0.0);
        let way = at(half / radius, ahead / radius, 0.0);
        let corner = crossing((place, way), leave);
        (place, way, corner)
    };
    let (mut low, mut high) = (300.0, 800.0);
    for _ in 0..50 {
        let half = (low + high) / 2.0;
        let (place, _, corner) = end(half);
        if (corner - place).length() > (corner - leave.0).length() { low = half } else { high = half }
    }
    let (place, way, second) = end(low);
    let wide = (second - place).length() / turned(way * -1.0, leave.1);
    let tip = place.x - way.x / way.y * place.y;
    let mut corners = Vec::new();
    for (at, bend) in [(door.0 - door.1 * 900.0, 0.0), (first, near), (second, wide)] {
        corners.push((at.x, at.y, bend));
    }
    let other: Vec<_> = corners.iter().rev().map(|(x, y, bend)| (*x, -y, *bend)).collect();
    corners.push((tip, 0.0, radius));
    corners.extend(other);
    Ok(Drawing::Corners(corners))
}

/// The seam before the front door, from below the shoulder up to the height `top`: upright as far as the foot of the
/// front pillar, and from there on with a soft bend along the front window. `by` is how far behind the middle of the
/// seam an edge lies, square to it: half of a gap for the door, as much ahead for what is before it.
pub fn door_edge(by: f64, top: f64) -> Vec<(f64, f64, f64)> {
    let x = DOORS.0 + by;
    let along = |z: f64| glass_start(z) + leaning(by);
    let bend = 1_205.0 - (along(1_205.0) - x) / lean();
    vec![(x, bend, SEAM_BEND - by), (along(top), top, 0.0)]
}

/// The seam before the front door bends with this radius at the foot of the pillar.
const SEAM_BEND: f64 = 62.0;

/// How far the front edge of the first window goes back on its way up, as a part of the way.
fn lean() -> f64 {
    (glass_start(1_400.0) - glass_start(1_200.0)) / 200.0
}

/// A distance square to that edge, measured along the car.
pub fn leaning(by: f64) -> f64 {
    by * lean().hypot(1.0)
}

/// The bonnet lies over the whole front like the lid of a box. Its edge is the line around the car: it lies on the light
/// in front, and at the sides it runs along the shoulder to the door. All seams of the side meet there in one point.
pub fn bonnet(car: &mut Car) -> Result<()> {
    // In front the net reaches farther beyond the soft edge of the raised field, so that its corner lies on calm ground
    let wide = |x: f64| 140.0 - 45.0 * ease(x, -585.0, 0.0);
    let base = |u: f64, v: f64| {
        let x = -585.0 + (DOORS.0 + 615.0) * v;
        at(x, (field(x) + wide(x)) * (2.0 * u - 1.0), line(x) + 1.0)
    };
    let made = lid(&mut car.shapes, body, PAINTED, &base, [true, true, true, false])?;
    let mut keep = front_edge(1.0, DOORS.0 - GAP / 2.0, 12.0);
    keep.extend(door_edge(-GAP / 2.0, 1_500.0));
    keep.push((-1_250.0, 1_500.0, 0.0));
    let keep = push(&mut car.shapes, Axis::Y, &[Drawing::Corners(keep)], -1_200.0, 1_200.0)?;
    let made = common(&car.shapes, &[&made, &keep])?;
    let room = push(&mut car.shapes, Axis::Z, &[behind_bonnet()?], 900.0, 1_500.0)?;
    let made = less(&car.shapes, &made, &[room])?;
    car.add(paint("bonnet", 5), &made)
}

/// The bonnet ends here in the middle of the car; to the sides its edge is bowed with a radius of four metres.
const HOOD_END: f64 = 398.0;

/// The front wing, from the lamp to the door, below the line. The left one has an opening for charging.
fn wing(shapes: &mut Shapes, charging: bool) -> Result<Body> {
    let door = DOORS.0 - GAP / 2.0;
    let rays = |u: f64, v: f64| {
        let x = -700.0 + 1_360.0 * u;
        let inner = half_width(x) - 130.0 - 190.0 * (1.0 - ease(x, -760.0, -360.0));
        ray(at(x, inner, 470.0 + (line(x) - 1.0 - 470.0) * v), Vec3::Y)
    };
    let low = SHELF.0 - 30.0;
    let front = |z: f64| (lamp_end(z) + GAP, z, 0.0);
    let mut outline = front_edge(-1.0, door, 0.0).split_off(1);
    outline.extend([(door, BEAM.1 + GAP, 0.0), (200.0, BEAM.1 + GAP, 0.0), (200.0, low, 0.0), front(low)]);
    let made = panel_of(shapes, body, PAINTED, &rays, &Drawing::Corners(outline))?;
    let mut knives = vec![arch(shapes, FRONT, UNDER)?];
    // Above the bumper it follows the arch of its edge
    let under = below_arch(shapes, ARCHES.0, GAP)?;
    let ahead = push(shapes, Axis::X, &[Drawing::rectangle((300.0, 600.0), (1_200.0, 1_000.0), 0.0)], -1_100.0, 0.0)?;
    knives.push(common(shapes, &[&under, &ahead])?);
    if charging {
        knives.push(push(shapes, Axis::Y, &[port_outline(GAP)], 800.0, 1_100.0)?);
    }
    less(shapes, &made, &knives)
}

/// Both doors of the right side.
fn doors(car: &mut Car) -> Result<()> {
    let (first, second, last) = DOORS;
    let top = |x: f64| (x, belt(x) - 9.0);
    let foot = first + GAP / 2.0;
    let sharp = |(x, z): Flat| (x, z, 0.0);
    let mut front =
        vec![(foot, BEAM.1 + GAP, 0.0), (second - GAP / 2.0, BEAM.1 + GAP, 0.0), sharp(top(second - GAP / 2.0))];
    front.extend(door_edge(GAP / 2.0, top(glass_start(top(foot).1)).1).into_iter().rev());
    let (from, to) = (second + GAP / 2.0, last - GAP / 2.0);
    let rear = [(from, BEAM.1 + GAP), (to, BEAM.1 + GAP), top(to), top(from)].map(sharp).to_vec();
    let hole = |car: &mut Car, x: f64| push(&mut car.shapes, Axis::Y, &[pocket(x, 0.0)], 800.0, 1_100.0);
    let holes = [hole(car, HANDLES[0])?, hole(car, HANDLES[1])?];
    for (name, group, xs, outline) in
        [("front door skin", 14, (first, second), front), ("rear door skin", 15, (second, last), rear)]
    {
        let rays = side((xs.0 - 50.0, xs.1 + 50.0), (470.0, belt(xs.1)));
        let made = panel_of(&mut car.shapes, sides, PAINTED, &rays, &Drawing::Corners(outline))?;
        let mut knives = vec![holes[group as usize - 14].clone()];
        if group == 15 {
            knives.push(arch(&mut car.shapes, REAR, UNDER)?);
        }
        let made = less(&car.shapes, &made, &knives)?;
        car.add(paint(name, group), &made)?;
        // A lip along the upper edge closes the gap to the glass from the inside
        let start = if group == 14 { glass_start(1_250.0) + 6.0 } else { xs.0 + 4.0 };
        let lip = |u: f64, v: f64| {
            let x = start + (xs.1 - 4.0 - start) * u;
            ray(at(x, 600.0, belt(x) - 34.0 + 20.0 * v), Vec3::Y)
        };
        let made = panel(&mut car.shapes, sides, (-SHEET - 0.3, -SHEET - 2.0), &[], &lip)?;
        car.add(tag("belt seal", Look::Rubber, Stage::Panels, group), &made)?;
    }
    gap_seals(car)
}

/// Dark seals behind the three upright gaps of the doors and behind the gap between the bonnet and the wing: nobody can
/// see the metal of the body through them.
fn gap_seals(car: &mut Car) -> Result<()> {
    let low = BEAM.1 + GAP;
    // The last one ends above the wheel, where the panels end
    let above_wheel = WHEEL + (UNDER * UNDER - (REAR - DOORS.2 - 12.0).powi(2)).sqrt() + GAP;
    for (x, from, to) in [
        (DOORS.0, low, FOOT - 16.0),
        (DOORS.1, low, belt(DOORS.1) - 14.0),
        (DOORS.2, above_wheel, belt(DOORS.2) - 20.0),
    ] {
        let rays = side((x - 12.0, x + 12.0), (from, to));
        let made = panel(&mut car.shapes, sides, (-SHEET - 3.0, -SHEET - 6.0), &[], &rays)?;
        car.add(tag("door gap seal", Look::Rubber, Stage::Panels, 0), &made)?;
    }
    let rays = |u: f64, v: f64| {
        let x = -455.0 + (DOORS.0 - 14.0 + 455.0) * u;
        // It stands on the covers around the front boot, and at its end it goes on down behind the upper seam of the charge
        // door
        let low = TUB.2.1 + 2.7 - 8.0 * ease(x, 480.0, 520.0);
        ray(at(x, 600.0, low + (line(x) + 10.0 - low) * v), Vec3::Y)
    };
    let made = panel(&mut car.shapes, body, (-SHEET - 3.0, -SHEET - 6.0), &[], &rays)?;
    car.add(tag("bonnet seal", Look::Rubber, Stage::Panels, 0), &made)
}

/// The half of the seam between the tailgate and the quarter panels, from the middle, at a height.
pub fn tail_seam(z: f64) -> f64 {
    TAIL_HALF - 0.12 * (z - 1_140.0).max(0.0)
}

/// All that lies within the tailgate, seen from the rear, and `more` beyond its seams.
pub fn within_tailgate(shapes: &mut Shapes, more: f64) -> Result<Body> {
    let right = [700.0, 1_140.0, 1_800.0].map(|z| (tail_seam(z) + more, z));
    let left = right.iter().rev().map(|(y, z)| (-y, *z));
    let outline: Vec<Flat> = right.iter().copied().chain(left).collect();
    push(shapes, Axis::X, &[Drawing::sharp(&outline)], 3_400.0, 4_300.0)
}

/// All that lies beside the tailgate, on the right (`hand` is 1) or on the left (-1), and `more` beyond its seam.
pub fn beside_tailgate(shapes: &mut Shapes, hand: f64, more: f64) -> Result<Body> {
    let seam = [1_800.0, 1_140.0, 700.0].map(|z| (tail_seam(z) + more, z));
    let mut outline = vec![(1_200.0, 700.0), (1_200.0, 1_800.0)];
    outline.extend(seam);
    if hand < 0.0 {
        outline.reverse();
    }
    let outline: Vec<Flat> = outline.iter().map(|(y, z)| (hand * y, *z)).collect();
    push(shapes, Axis::X, &[Drawing::sharp(&outline)], 3_400.0, 4_300.0)
}

/// The nets of the tailgate and of the quarter panels run past their seam, without its corner, and are cut there.
pub fn past_tail_seam(z: f64) -> f64 {
    TAIL_HALF - 0.12 * ramp(z - 1_140.0, 60.0)
}

/// The quarter panel: the side behind the rear door, the rear pillar and the corner to the tailgate, in one piece.
fn quarter(car: &mut Car) -> Result<()> {
    let start = DOORS.2 + GAP / 2.0;
    let rays = |u: f64, v: f64| {
        let z = 765.0 + (eaves(3_700.0) + 6.0 - 765.0) * v;
        let (along, turn) = dome(u, 0.0, 0.3);
        let from = past_tail_seam(z) - 125.0;
        let x = start - 50.0 + (3_760.0 - start) * along;
        ray(at(x, from + 110.0 * turn / FRAC_PI_2, z), at(turn.sin(), turn.cos(), 0.0))
    };
    let low = SHELF.1 + GAP;
    let high = |x: f64| (x, eaves(x) - GAP);
    let top = |x: f64| (x, belt(x) - 9.0);
    let glass = |z: f64| glass_end(z) + GAP;
    let outline = [
        (start, 760.0),
        (REAR, 760.0),
        (REAR, low),
        (4_300.0, low),
        high(4_300.0),
        high(glass(high(3_400.0).1)),
        (glass(1_264.0), top(glass(1_264.0)).1),
        top(start),
    ];
    let made = panel_of(&mut car.shapes, whole, PAINTED, &rays, &Drawing::sharp(&outline))?;
    let light = push(&mut car.shapes, Axis::Y, &[light_space(1.0)], 300.0, 1_200.0)?;
    let tailgate = within_tailgate(&mut car.shapes, GAP / 2.0)?;
    let knives =
        [arch(&mut car.shapes, REAR, UNDER)?, crate::ends::rear_opening(&mut car.shapes, 0.0)?, light, tailgate];
    let made = less(&car.shapes, &made, &knives)?;
    car.add(paint("quarter panel", 16), &made)
}

/// The cladding of the sill and around both wheels, with its edges turned in.
fn cladding(car: &mut Car) -> Result<()> {
    let clad = |name, group| tag(name, Look::Cladding, Stage::Cladding, group);
    let out = |u: f64, z: f64| ray(at(FRONT + 470.0 + (REAR - FRONT - 940.0) * u, 600.0, z), Vec3::Y);
    let turns = |_: Vec3| ((BEAM.2 + 42.0, 60.0), (BEAM.1 - 14.0, 12.0));
    let rays = folded(sill, 0.5 * (BEAM.1 + BEAM.2), out, turns);
    let made = panel(&mut car.shapes, sill, (0.0, -3.0), &[], &rays)?;
    let knives = [arch(&mut car.shapes, FRONT, EDGE + GAP)?, arch(&mut car.shapes, REAR, EDGE + GAP)?];
    let made = less(&car.shapes, &made, &knives)?;
    car.add(clad("sill cladding", 13), &made)?;
    for x in [700.0, 1_160.0, 1_620.0, 2_080.0, 2_380.0] {
        car.shape(Tag { name: "cladding clip", look: Look::Black, ..clad("", 13) }, |shapes| {
            let clip = Drawing::rectangle((903.2, 473.2), (940.0, 475.6), 0.0);
            let clip = push(shapes, Axis::X, &[clip], x, x + 40.0)?;
            let rays = |u: f64, v: f64| ray(at(x - 8.0 + 56.0 * u, 600.0, 466.0 + 10.5 * v), Vec3::Y);
            let beyond = panel(shapes, sill, (60.0, -3.25), &[], &rays)?;
            less(shapes, &clip, &[beyond])
        })?;
    }
    for (axle, group) in [(FRONT, 14), (REAR, 15)] {
        let ring = |u: f64, v: f64| {
            let angle = -0.18 + (PI + 0.36) * u;
            let away = at(angle.cos(), 0.0, angle.sin());
            let foot = |radius: f64, y: f64| at(axle, y, WHEEL) + away * radius;
            let bend = ARCH + 26.0;
            let edge = surface(lip, &ray(foot(bend, 600.0), Vec3::Y)).y;
            if v < 0.3 {
                ray(foot(bend, edge - 70.0 + 48.0 * v / 0.3), -away)
            } else if v < 0.6 {
                let turn = (v - 0.3) / 0.3 * FRAC_PI_2;
                ray(foot(bend, edge - 22.0), -away * turn.cos() + Vec3::Y * turn.sin())
            } else {
                ray(foot(bend + (EDGE - bend) * (v - 0.6) / 0.4, 600.0), Vec3::Y)
            }
        };
        let made = panel(&mut car.shapes, lip, (0.0, -4.55), &[], &ring)?;
        car.add(clad("wheel arch cladding", group), &made)?;
    }
    Ok(())
}

/// A part of a skin inside of an outline that is seen along an axis; more drawings are holes.
pub fn cut_of(
    shapes: &mut Shapes,
    form: Form,
    levels: (f64, f64),
    rays: Net,
    axis: Axis,
    drawings: &[Drawing],
    (from, to): (f64, f64),
) -> Result<Body> {
    let skin = panel(shapes, form, levels, &[], rays)?;
    let prism = push(shapes, axis, drawings, from, to)?;
    common(shapes, &[&skin, &prism])
}

/// A part of the right side of a skin inside of an outline in the side view.
pub fn panel_of(shapes: &mut Shapes, form: Form, levels: (f64, f64), rays: Net, outline: &Drawing) -> Result<Body> {
    cut_of(shapes, form, levels, rays, Axis::Y, std::slice::from_ref(outline), (300.0, 1_200.0))
}

/// The part of a body inside of an outline that is seen along an axis.
pub fn cut_out(shapes: &mut Shapes, body: &Body, axis: Axis, outline: &Drawing, zone: (f64, f64)) -> Result<Body> {
    let prism = push(shapes, axis, std::slice::from_ref(outline), zone.0, zone.1)?;
    common(shapes, &[body, &prism])
}

/// The door over the charge port: its outline in the side view. Its rear edge is the front edge of the door, its upper
/// edge goes on in those of the door handles, and both long edges run along the line around the car.
pub fn port_outline(more: f64) -> Drawing {
    let ((x0, z0), (x1, z1)) = CHARGE_DOOR;
    let end = if more > 0.0 { x1 + 60.0 } else { x1 };
    let along = |x: f64, z: f64| z + line(x) - line(x0);
    Drawing::Corners(vec![
        (x0 - more, along(x0, z0) - more, 14.0 + more),
        (end, along(end, z0) - more, 0.0),
        (end, along(end, z1) + more, 0.0),
        (x0 - more, along(x0, z1) + more, 14.0 + more),
    ])
}

/// The left wing has an opening for charging, with a small door in it. It is made on the right side, with all its
/// openings, and then mirrored.
fn charge_door(car: &mut Car) -> Result<()> {
    let wing = wing(&mut car.shapes, true)?;
    let ((x0, z0), (x1, z1)) = CHARGE_DOOR;
    let rays = side((x0 - 10.0, x1 + 10.0), (z0 - 10.0, z1 + 10.0));
    let door = panel_of(&mut car.shapes, body, PAINTED, &rays, &port_outline(0.0))?;
    for (name, made) in [("front wing", wing), ("charge door", door)] {
        let made = moved(&mut car.shapes, &made, &mirror(&MIDDLE)?)?;
        car.add(paint(name, LEFT + 13), &made)?;
    }
    Ok(())
}
