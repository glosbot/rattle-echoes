// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outside of the car as formulas: each says for a place how far it is outside of a form, below zero inside.
//!
//! One line goes once around the car, straight in the side view: in front and in the rear it is light, along the sides
//! the edge of the shoulder. `line` is its height, and all of the body is drawn from it.

use crate::plan::{ARCH, ARCHES, BEAM, BELT, FLARE, FRONT, NOSE, REAR, SHELF, SIDE, TAIL, TAIL_HALF, WHEEL};
use echoes_kernel::Vec3;

/// A form: how far a place is outside of it, below zero inside.
pub type Form = fn(Vec3) -> f64;

/// The larger of two numbers, with a soft change between them: what two forms share, with a round edge.
pub fn soft(a: f64, b: f64, size: f64) -> f64 {
    a.max(b) + size * (-(a - b).abs() / size).exp().ln_1p()
}

/// The smaller of two numbers, with a soft change between them: two forms made one, with a round corner.
pub fn united(a: f64, b: f64, size: f64) -> f64 {
    -soft(-a, -b, size)
}

/// How far `x` is beyond `from`, as a part of `length`, to the power of three: its bend begins at zero, too.
fn bend(x: f64, from: f64, length: f64) -> f64 {
    ((x - from) / length).max(0.0).powi(3)
}

/// A number that goes softly from 0 to 1 between two places. Its slope and its bend are zero at both ends, so that no
/// reflection breaks where it begins.
pub fn ease(x: f64, from: f64, to: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}

/// The same with one more slope that is zero at both ends, for an edge in the middle of a large calm surface.
fn glide(x: f64, from: f64, to: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t.powi(4) * (35.0 - 84.0 * t + 70.0 * t * t - 20.0 * t.powi(3))
}

/// 0 below zero and `x` above, with a soft change between them.
pub fn ramp(x: f64, size: f64) -> f64 {
    x.max(0.0) + size * (-(x / size).abs()).exp().ln_1p()
}

/// The height of the line around the car: the middle of the light in front, the seam of the bonnet and the edge of the
/// shoulder at the sides, the middle of the light in the rear.
pub fn line(x: f64) -> f64 {
    1_068.0 + 0.0175 * x
}

/// The height at which the side windows begin.
pub fn belt(x: f64) -> f64 {
    BELT + 0.0195 * x
}

/// The height at which the windows end and the roof begins.
pub fn eaves(x: f64) -> f64 {
    1_722.0 - 0.011 * (x - 1_000.0)
}

/// Half of the width at the shoulder.
pub fn half_width(x: f64) -> f64 {
    SIDE - 52.0 * bend(-x, -600.0, 1_450.0) - 44.0 * bend(x, 2_600.0, 1_480.0)
}

/// How far a place is from the axis of the nearer wheel, in the side view.
pub fn wheel_distance(p: Vec3) -> f64 {
    let near = |axle: f64| (p.x - axle).hypot(p.z - WHEEL);
    near(FRONT).min(near(REAR))
}

/// How much wider than the calm side the body is at its wheels. The wings are widest at the openings and round away from
/// them; towards the doors they grow slowly out of the calm surface, without an edge and without a turn. Behind the
/// front wheel they take 640 mm for that, before the rear one 720 mm. `below` is half of the width of the calm side.
fn wing(p: Vec3, below: f64) -> f64 {
    let (axle, inward, long) = if p.x < 1_530.0 { (FRONT, 1.0, 640.0) } else { (REAR, -1.0, 720.0) };
    let (ahead, up) = ((p.x - axle) * inward, p.z - WHEEL);
    let far = ahead.hypot(up).max(1.0);
    let away = ramp(far - ARCH + 16.0, 6.0) - 20.0;
    let round = ramp(FLARE - 0.15 * away - 0.000_95 * away * away - below, 17.0);
    let slow = (FLARE - SIDE + 13.0) * (1.0 - away / long).max(0.0).powi(3);
    round + (slow - round) * ease(ahead / far, 0.15, 0.65)
}

/// Half of the width of the body at the sides. `above` is that of the surface over the line; below the line it is one
/// broad surface that comes out of the shade of the shoulder and is slightly convex as far as the sill. The shade is
/// half as deep at the wheels, so that the wings have no hollow before them. They begin below the line, so that its edge
/// runs past the wheels as crisp as everywhere.
fn width(p: Vec3, above: f64) -> f64 {
    let up = p.z - line(p.x);
    let wheel = 1.0 - ease((p.x - FRONT).abs().min((p.x - REAR).abs()), 60.0, 760.0);
    let shade = 24.0 * (1.0 - 0.5 * wheel) * (1.0 - (up.min(300.0) / 70.0).exp());
    let below = half_width(p.x) - shade - 0.071 * up - 0.000_11 * up * up;
    let below = below + wing(p, below) * ease(-up, 0.0, 205.0);
    -soft(-above, -below, 2.0) - 0.34 * ramp(530.0 - p.z, 22.0)
}

/// Half of the width of the shoulder above the line, a slope that catches the light.
fn shoulder(p: Vec3) -> f64 {
    let up = p.z - line(p.x);
    half_width(p.x) - 0.5 * up - 0.000_4 * up * up
}

/// The sides of the body.
pub fn sides(p: Vec3) -> f64 {
    (p.y.abs() - width(p, shoulder(p))) * 0.95
}

/// How far front and rear are drawn back towards the corners.
fn bow(y: f64) -> f64 {
    let part = (y / 1_000.0).powi(2);
    120.0 * part + 80.0 * part * part
}

/// How deep face and tail stand behind their bumpers at the front (`ahead` is -1) and at the rear. No deeper: with `bow`
/// the face must turn only one way, more and more towards the corner. The setback fades out there: in front where the
/// lamps end, in the rear at the seams of the tailgate, so that the bumper lies flush with the quarter panels all around
/// the corner.
pub fn recess(ahead: f64, y: f64) -> f64 {
    let (deep, half) = if ahead < 0.0 { (30.0, 885.0) } else { (16.0, TAIL_HALF) };
    deep * (1.0 - (y / half).powi(2)).max(0.0).powi(3)
}

/// The place of the front along the car: one surface, slightly convex from its lower edge to the light.
fn nose(p: Vec3) -> f64 {
    NOSE + bow(p.y) + 0.000_4 * (p.z - 790.0).powi(2)
}

/// The place of the rear along the car, in the same way.
fn stern(p: Vec3) -> f64 {
    TAIL - 0.85 * bow(p.y) - 0.000_3 * (p.z - 790.0).powi(2)
}

/// Half of the width of the raised field on the bonnet, up to the middle of its soft edge: the edge runs from the lamps
/// to the foot of the front pillar, and there it stops spreading.
pub fn field(x: f64) -> f64 {
    476.0 + 0.21 * (x + 800.0 - ramp(x - 430.0, 30.0))
}

/// The bonnet: long and level, with a raised field in the middle whose soft edges run from the lamps to the rear and
/// fade out there, where the sides come up to the height of the field. Its rear edge is one calm curve that way.
fn bonnet(x: f64, y: f64) -> f64 {
    let base = 1_104.0 + 102.0 * ease(x, -1_350.0, 650.0) - 0.000_04 * y * y + 170.0 * ease(x, 640.0, 820.0);
    let (edge, soft) = (field(x), 50.0 + 20.0 * ease(x, -300.0, 300.0));
    let low = glide(y.abs(), edge - soft, edge + soft) * (1.0 - ease(x, -330.0, 330.0));
    base + 19.0 * (1.0 - low) * ease(x, -900.0, -400.0)
}

/// The body without its bumpers: the face stands behind the front bumper, the tail before the rear one.
pub fn body(p: Vec3) -> f64 {
    let front = nose(p) + recess(-1.0, p.y) - p.x;
    let up = p.z - line(p.x);
    let behind = p.x - stern(p) + recess(1.0, p.y);
    let rear = soft(behind, behind + 0.45 * up + 0.000_4 * up * up, 2.0);
    let around = soft(soft(front, rear, 20.0), sides(p), 74.0);
    // The edge of the bonnet runs out sharper at the windscreen, where the door goes on without it
    let edge = 15.0 - 13.0 * ease(p.x, 150.0, 600.0);
    soft(around, (p.z - bonnet(p.x, p.y)) * 0.99, edge)
}

/// So much deeper is the hollow before the windscreen in the middle than at its ends: the wipers lie in it, below the edge
/// of the bonnet.
pub fn hollow(y: f64) -> f64 {
    22.0 * (1.0 - ease(y.abs(), 615.0, 730.0))
}

/// What lies below the rear edge of the bonnet: the body with a rounder shoulder than its own, which is nearly sharp there.
pub fn cowl(p: Vec3) -> f64 {
    soft(p.z - bonnet(p.x, p.y), sides(p), 45.0)
}

/// The height of an arch over the whole width of the car: a piece of a circle.
fn arched((low, more): (f64, f64), y: f64) -> f64 {
    let radius = arch_radius(more);
    low + more - radius + (radius * radius - y * y).sqrt()
}

/// The radius of an arch that is so much higher in the middle than one metre beside it.
pub fn arch_radius(more: f64) -> f64 {
    (1_000.0 * 1_000.0 + more * more) / (2.0 * more)
}

/// The upper edge of the front bumper: one arch, so that the face is lower at its lamps than in the middle.
pub fn shelf(y: f64) -> f64 {
    arched(ARCHES.0, y)
}

/// The lower edge of the dark band in the rear, an arch of the same kind.
pub fn sill_of_band(y: f64) -> f64 {
    arched(ARCHES.1, y)
}

/// Where the top of the front bumper is round: a shelf before the face. At the sides the bumper lies flush with the
/// wing, so its surface goes on beyond its edge, and it is cut off there.
pub fn front_rim(p: Vec3) -> f64 {
    shelf(p.y) - 1.0 + 70.0 * ease(p.x, -800.0, -680.0)
}

/// The same at the rear bumper.
pub fn rear_rim(p: Vec3) -> f64 {
    SHELF.1 - 1.0 + 70.0 * ease(p.y.abs(), TAIL_HALF - 340.0, TAIL_HALF - 10.0)
}

/// The front bumper: a beam before the face, with a shelf on top.
pub fn front_bumper(p: Vec3) -> f64 {
    let around = soft(soft(nose(p) - p.x, sides(p), 74.0), p.x - 100.0, 20.0);
    soft(around, p.z - front_rim(p), 9.0)
}

/// The rear bumper.
pub fn rear_bumper(p: Vec3) -> f64 {
    let around = soft(soft(p.x - stern(p), sides(p), 74.0), 2_900.0 - p.x, 20.0);
    soft(around, p.z - rear_rim(p), 9.0)
}

/// The front bumper with its lower side.
pub fn front_floor(p: Vec3) -> f64 {
    soft(front_bumper(p), BEAM.2 - p.z, 14.0)
}

/// The rear bumper with its lower side.
pub fn rear_floor(p: Vec3) -> f64 {
    soft(rear_bumper(p), BEAM.2 - p.z, 14.0)
}

/// The cladding of a sill: it stands on the sides and is turned in at both edges.
pub fn sill(p: Vec3) -> f64 {
    soft(soft(sides(p) - 6.0, BEAM.2 - p.z, 14.0), p.z - BEAM.1, 5.0)
}

/// The cladding around a wheel: it stands on the body and is turned into the opening.
pub fn lip(p: Vec3) -> f64 {
    soft(body(p) - 5.0, ARCH - wheel_distance(p), 6.0)
}

/// The place of the windscreen at a height.
pub fn screen(y: f64, z: f64) -> f64 {
    455.0 + (z - 1_205.0) * 0.92 + 0.000_13 * y * y
}

/// The height of the roof.
pub fn roof(x: f64, y: f64) -> f64 {
    1_818.0 - 0.000_08 * y * y - 30.0 * ((x - 1_750.0) / 2_100.0).powi(2) - 14.0 * bend(x, 2_900.0, 1_000.0)
}

/// Half of the width between the side windows.
pub fn glass_half(x: f64, z: f64) -> f64 {
    let up = z - belt(x) + 30.0;
    half_width(x) - 87.0 - 0.2 * up - 24.0 * bend(up, 0.0, 600.0)
}

/// The side windows alone, without the soft corners to the windscreen and the roof.
pub fn flank(p: Vec3) -> f64 {
    (p.y.abs() - glass_half(p.x, p.z)) * 0.975
}

/// The upper body around windscreen and side windows; `rear` is how far a place is behind its end, `side` how far
/// outside of its flank. The corner beside the windscreen is sharper at its foot, so that it has run out where the door
/// begins and the cover of the pillar lies flush with the door.
fn upper(p: Vec3, rear: f64, side: f64) -> f64 {
    let front = (screen(p.y, p.z) - p.x) * 0.735;
    let corner = 18.0 + 20.0 * ease(p.z, 1_190.0, 1_400.0);
    let around = soft(soft(front, rear, 20.0), side, corner);
    soft(around, p.z - roof(p.x, p.y), 30.0)
}

/// The place of the rear window along the car.
fn pane(p: Vec3) -> f64 {
    3_975.0 - (p.z - 1_235.0) * 0.2 - 0.000_07 * p.y * p.y
}

/// How far a place is behind the rear window.
fn behind(p: Vec3) -> f64 {
    (p.x - pane(p)) * 0.975
}

/// The windscreen and its pillars, which grow out of the shoulder: below the belt they are as wide as the body.
pub fn pillar(p: Vec3) -> f64 {
    upper(p, behind(p), united(flank(p), sides(p), 3.0))
}

/// The upper body: windscreen, side windows, roof and rear window.
pub fn cabin(p: Vec3) -> f64 {
    upper(p, behind(p), flank(p))
}

/// The roof: the upper body with an edge over the rear window.
pub fn cap(p: Vec3) -> f64 {
    upper(p, p.x - (3_966.0 - 0.000_09 * p.y * p.y), flank(p))
}

/// The body behind the rear door with its pillar, roof and tail, as one surface: the shoulder runs out softly into the
/// plane of the side windows, the tail into that of the rear window, and one corner goes up all the way, rounder at its
/// foot. The planes of the windows lie `back` further inside while they form the shoulder.
fn rear(p: Vec3, back: f64) -> f64 {
    let up = p.z - line(p.x);
    let on_line = Vec3::new(p.x, p.y, line(p.x));
    let calm = 1.0 - ease(up, 0.0, 360.0);
    // The doors are a little round above the line. Behind them that runs out, so that the foot is only hollow
    let round = 0.000_4 * (1.0 - ease(p.x, 2_700.0, 3_250.0));
    // Two surfaces lift each other where they go over into each other. At the line nothing may be left of that, for
    // there the body goes on below
    let joined = |form: &dyn Fn(Vec3) -> f64, plane: &dyn Fn(Vec3) -> f64, slope: f64, size: f64| {
        let lift = soft(form(on_line), plane(on_line), size) - form(on_line);
        soft(form(p) - slope * up - round * up * up, plane(p), size) - lift * calm
    };
    let turn = 2.0 + 22.0 * ease(p.x, 2_700.0, 3_600.0);
    let side = joined(&|p| half_width(p.x), &|p| glass_half(p.x, p.z) - back, 0.5, turn);
    // Beside the glass the plane of the rear window is bowed forward like the tail, so that it stays inside of that
    let around = |p: Vec3| pane(p) - 50.0 * bend(p.y.abs(), 600.0, 300.0);
    let tail = |p: Vec3| stern(p) - recess(1.0, p.y);
    let end = joined(&tail, &around, 0.45, 24.0);
    // Below the line the tail is that of the body; above it that surface is led away from the window
    let end = -soft(-end, -tail(p) - ramp(up - 30.0, 4.0), 2.0);
    let corner = 74.0 - 36.0 * ease(up, 0.0, 360.0);
    soft(soft(p.x - end, (p.y.abs() - width(p, side)) * 0.95, corner), p.z - roof(p.x, p.y), 30.0)
}

/// Body and cabin in one behind the rear door. Beside the door the shoulder goes on like that of the door, which ends
/// below its window.
pub fn whole(p: Vec3) -> f64 {
    rear(p, 7.0 * (1.0 - ease(p.x, 2_700.0, 3_300.0)))
}

/// The side windows: flush with the rear pillar behind, and with each other from the rear door on forward.
pub fn glazing(p: Vec3) -> f64 {
    let flush = ease(p.x, 2_672.0, 2_760.0);
    let cabin = cabin(p);
    if flush > 0.0 { cabin + (rear(p, 0.0) - cabin) * flush } else { cabin }
}
