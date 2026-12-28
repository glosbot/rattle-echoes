// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The side windows, the covers over the front pillars, and what is behind the panes: seals, frames and printed borders.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::form::{belt, body, cabin, eaves, glass_half, glazing, hollow, pillar, screen, whole};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::{cut_out, door_edge, foot_edge, foot_seam, from_pillar, leaning, panel_of, within_foot};
use crate::plan::{DOORS, GAP, SHEET};
use crate::skin::{Level, Ray, ease, meet, panel, ray, shell, square_to, surface};
use crate::solids::{bar, less, push};
use echoes_kernel::{Body, Result, Shapes, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The rear edge of the last side window at a height.
pub fn glass_end(z: f64) -> f64 {
    3_500.0 - 0.2 * (z - 1_235.0)
}

/// The windscreen ends so far from the middle, its pillar begins there.
pub fn post(z: f64) -> f64 {
    glass_half(screen(800.0, z), z) - 62.0
}

/// The lower edge of the windscreen lies in the hollow behind the bonnet, whose shape it follows.
pub fn foot(y: f64) -> f64 {
    surface(body, &ray(at(screen(y, 1_205.0), y, 1_100.0), Vec3::Z)).z - 9.0 - hollow(y)
}

/// The front edge of the first side window at a height.
pub fn glass_start(z: f64) -> f64 {
    screen(post(z), z) + 90.0
}

/// The seam between the rear door and the last side window at a height.
pub fn second(z: f64) -> f64 {
    DOORS.2 - 0.03 * (z - 1_235.0)
}

/// An edge that goes up: its place along the car at a height.
type Upright = fn(f64) -> f64;

/// A side window. The first two are those of the doors, which go down into them.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// Its name.
    pub name: &'static str,
    /// Its group in the stage of the glass.
    pub group: u32,
    /// Its front and its rear edge at a height.
    edges: (Upright, Upright),
}

/// The side windows, from the front to the rear.
pub const WINDOWS: [Window; 3] = [
    Window {
        name: "front door window",
        group: 11,
        edges: (|z| glass_start(z) + leaning(GAP / 2.0), |_| DOORS.1 - GAP / 2.0),
    },
    Window { name: "rear door window", group: 12, edges: (|_| DOORS.1 + GAP / 2.0, |z| second(z) - GAP / 2.0) },
    Window { name: "rear side window", group: 13, edges: (|z| second(z) + GAP / 2.0, |z| glass_end(z) - MORE) },
];

/// Behind a pane that stands still a dark border is printed: it reaches so far from its edge, between these levels below
/// its inner face. It hides what the pane is glued to. In the pictures both faces are half a millimetre coarse, so it
/// lies so far behind the glass that it does not come through.
pub const BORDER: (f64, (f64, f64)) = (24.0, (-0.5, -0.75));
/// Such a pane is so much smaller than one that moves, and rubber fills the wider seam up to so far below its face.
pub const MORE: f64 = 2.0;
/// The outer side of that rubber, as a level of the outer form.
pub const SEAL: f64 = -1.5;

/// The lower edge of a side window lies so far above the belt.
const LOWER_EDGE: f64 = -3.0;

impl Window {
    /// Its corners in the side view, from the lower one in front around to the upper one there: smaller by `less` in
    /// front, behind and above, with the lower edge `low` over the belt.
    pub fn corners(&self, (ahead, behind, above): (f64, f64, f64), low: f64) -> [Flat; 4] {
        let ends = |up: bool, front: bool| {
            let place = |z: f64| if front { self.edges.0(z) + ahead } else { self.edges.1(z) - behind };
            let height = |x: f64| if up { eaves(x) - GAP - above } else { belt(x) + low };
            let z = height(place(height(place(1_450.0))));
            (place(z), z)
        };
        [ends(false, true), ends(false, false), ends(true, false), ends(true, true)]
    }

    /// The place on the window at a share of its length and of its height, at a level.
    pub fn spot(&self, u: f64, v: f64, level: f64) -> Result<Vec3> {
        let [a, b, c, d] = self.corners((0.0, 0.0, 0.0), LOWER_EDGE);
        let between = |a: Flat, b: Flat, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (x, z) = between(between(a, b, u), between(d, c, u), v);
        meet(glazing, &ray(at(x, 500.0, z), Vec3::Y), level)
    }

    /// A piece of the window or of something behind it, between two levels of the windows, down to `low` over the belt.
    pub fn piece(&self, shapes: &mut Shapes, levels: (f64, f64), low: f64, outline: &Drawing) -> Result<Body> {
        let whole = self.corners((0.0, 0.0, 0.0), LOWER_EDGE);
        // The net leans like the edge of the window that leans most, so that its lines stay parallel
        let base = if self.group == 13 { self.edges.1 } else { self.edges.0 };
        let wide = if self.group == 13 { whole[0].0 - whole[1].0 - 20.0 } else { whole[1].0 - whole[0].0 + 8.0 };
        let rays = |u: f64, v: f64| {
            let near = base(1_400.0) + wide * (0.5 - 0.5 * wide.signum()) + (wide.abs() + 8.0) * u;
            let z = belt(near) + low - 7.0 + (eaves(near) - belt(near) + 11.0 - low) * v;
            ray(at(near + base(z) - base(1_400.0) - 8.0 * (1.0 - u), 600.0, z), Vec3::Y)
        };
        panel_of(shapes, glazing, levels, &rays, outline)
    }
}

/// How far the foot of the cover comes out of the pillar at the windscreen.
const FLARE: f64 = 3.2;

/// The cover over the front pillar, and behind it a seal that reaches under the windscreen, the door and the window
/// beside it, so that nobody looks through the seams into the car.
fn pillar_covers(car: &mut Car, cover: Tag, seal: Tag) -> Result<()> {
    let (low, high) = (1_158.0, eaves(900.0) - GAP);
    let across = |u: f64, v: f64| from_pillar(u * FRAC_PI_2, low + (high - low) * v);
    // The foot stands in the opening of the bonnet, a seam above the cover in the hollow. Beside that the cover ends one
    // gap before the bonnet; the seal goes on below the bonnet, so that nobody can look into the gap
    let seam = foot_seam()?;
    let edge = foot_edge(&seam);
    let above = |place: &Vec3, deep: f64, beside: f64| {
        let in_hollow = place.z - deep;
        (place.x, in_hollow + (beside - in_hollow) * ease(place.x, 560.0, 580.0), 0.0)
    };
    // At the top both end `less` below the edge of the roof, which slopes. The cover leans there, so that a part of its gap
    // is width
    let above_foot = |mut foot: Vec<(f64, f64, f64)>, less: f64| {
        let (first, last) = (foot[0].1, foot[foot.len() - 1].1);
        let below_roof = |x: f64| (x, eaves(x) - less, 0.0);
        foot.extend([(1_200.0, last, 0.0), below_roof(1_200.0), below_roof(300.0), (300.0, first, 0.0)]);
        Drawing::Corners(foot)
    };
    let ends = seam.iter().zip(&edge).map(|(under, end)| above(&at(end.x, 0.0, under.z), 12.0, end.z)).collect();
    let seals = seam.iter().map(|place| above(place, 20.0, place.z - 22.0)).collect();
    // The rear edge is that of the door and the window, or `by` behind the middle of their seam. Below 1,172 mm, where the
    // frame of the door stands, it is only `foot` behind it
    let before_door = |by: f64, foot: f64| {
        let mut outline = vec![(300.0, 1_100.0, 0.0), (DOORS.0 + foot, 1_100.0, 0.0)];
        if foot < by {
            outline.extend([(DOORS.0 + foot, 1_172.0, 0.0), (DOORS.0 + by, 1_172.0, 0.0)]);
        }
        outline.extend(door_edge(by, high + 20.0));
        outline.push((300.0, high + 20.0, 0.0));
        Drawing::Corners(outline)
    };
    let side = (500.0, 1_000.0);
    // The pillar falls away into the hollow before the windscreen, while the bonnet keeps its line. The foot of the cover
    // is drawn out softly there, so that the seam stays one gap wide
    let flare = |u: f64, v: f64| {
        let height = low + (high - low) * v;
        FLARE * (1.0 - ease(u * FRAC_PI_2, 0.0, 0.4)) * (1.0 - ease(height, 1_200.0, 1_290.0))
    };
    let levels: (Level, Level) = (&flare, &|u, v| flare(u, v) - 4.0);
    let made = shell(&mut car.shapes, pillar, levels, (&[], &[]), &across)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Y, &before_door(-GAP / 2.0, -GAP / 2.0), side)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Y, &above_foot(ends, GAP - 1.0), side)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Z, &within_foot(&edge), (1_000.0, 1_900.0))?;
    car.add(cover, &made)?;
    // The net goes on straight beyond both edges of the cover
    let wider = |u: f64, v: f64| {
        let z = low - 30.0 + (high - low + 30.0) * v;
        let (along, turn) = ((u * 1.2 - 0.1).clamp(0.0, 1.0), (u * 1.2 - 1.1).max(0.0) - (0.1 - u * 1.2).max(0.0));
        let ray = from_pillar(along * FRAC_PI_2, z);
        Ray { from: ray.from + if turn > 0.0 { Vec3::X } else { Vec3::Y } * (turn * 160.0), ..ray }
    };
    // Beside the window it lies deeper, so that the glass can be drawn in before it goes down
    let level =
        |face: f64| move |_: f64, v: f64| face - 9.0 * ease(low - 30.0 + (high - low + 30.0) * v, 1_195.0, 1_240.0);
    let made = shell(&mut car.shapes, pillar, (&level(-8.0), &level(-11.0)), (&[], &[]), &wider)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Y, &before_door(14.0, 6.0), side)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Y, &above_foot(seals, 0.0), side)?;
    car.add(seal, &made)?;
    // A foam between both carries the cover, and two clips on the pillar carry the seal
    let deep = |_: f64, v: f64| -7.75 - 9.0 * ease(low + (high - low) * v, 1_195.0, 1_240.0);
    let foam = shell(&mut car.shapes, pillar, (&|u, v| flare(u, v) - 4.25, &deep), (&[], &[]), &across)?;
    let foam = cut_out(&mut car.shapes, &foam, Axis::Y, &before_door(-GAP / 2.0 - 1.5, -GAP / 2.0 - 1.5), side)?;
    let below_roof = |x: f64| (x, eaves(x) - GAP - 1.0);
    let zone = Drawing::sharp(&[(300.0, 1_240.0), (1_200.0, 1_240.0), below_roof(1_200.0), below_roof(300.0)]);
    let foam = cut_out(&mut car.shapes, &foam, Axis::Y, &zone, side)?;
    car.add(Tag { name: "pillar foam", ..seal }, &foam)?;
    let beyond = shell(&mut car.shapes, pillar, (&|_, _| 60.0, &level(-11.25)), (&[], &[]), &wider)?;
    let post_space = crate::pillars::front_post(&mut car.shapes, 0.25)?;
    for z in [1_270.0, 1_570.0] {
        car.shape(Tag { name: "pillar clip", look: Look::Black, ..seal }, |shapes| {
            // From the outer flank of the post, beside the glass
            let from = meet(pillar, &ray(at(glass_start(z) + 10.0, 500.0, z), Vec3::Y), -48.0)?;
            let clip = bar(shapes, from, from + square_to(pillar, from) * 80.0, 8.0)?;
            less(shapes, &clip, &[beyond.clone(), post_space.clone()])
        })?;
    }
    // The windscreen is glued to the seal
    let strip = |u: f64, v: f64| {
        let z = 1_245.0 + (eaves(1_020.0) - GAP - 12.0 - 1_245.0) * v;
        let y = post(z) - 14.0 + 8.0 * u;
        ray(at(screen(y, z) + 160.0, y, z), -Vec3::X)
    };
    let seal_face = |u: f64, v: f64| meet(pillar, &strip(u, v), -16.75).map_or(-16.75, cabin);
    let glue = shell(&mut car.shapes, cabin, (&|_, _| -7.0, &seal_face), (&[], &[]), &strip)?;
    car.add(Tag { name: "windscreen bead", ..seal }, &glue)
}

/// The frame of a door window stands on the inner sheet of its door and follows three edges of the glass on the inside:
/// so far from the front and the rear edge and from the upper one, and so wide.
const WINDOW_FRAME: ((f64, f64, f64), f64) = ((11.0, 12.0, 8.0), 22.0);
/// Its outer and its inner face. The glass, drawn in and on its way down, passes before it.
const FRAME_LEVELS: (f64, f64) = (-25.5, -32.4);

/// A dark seal on the frame of the body, behind the seam along the roof and behind the upright ones between the side
/// windows. It lies deep enough to let the glass of the doors be drawn in and go down.
fn window_seals(car: &mut Car) -> Result<()> {
    let (above, below) = (|x: f64| (x, eaves(x) + 8.0), |x: f64| (x, eaves(x) - GAP - 12.0));
    let front = |place: fn(f64) -> Flat| place(glass_start(place(1_080.0).1) + leaning(18.0));
    let end = 3_640.0;
    let mut outline = vec![front(above), above(end), below(end)];
    for seam in [second, |_| DOORS.1] {
        for by in [11.0, -11.0] {
            let (high, low) = (below(seam(1_700.0) + by), seam(1_250.0) + by);
            let foot = (low, belt(low) - 26.0);
            outline.extend(if by > 0.0 { [high, foot] } else { [foot, high] });
        }
    }
    outline.push(front(below));
    let rays = |u: f64, v: f64| {
        let x = 1_060.0 + (end - 1_050.0) * u;
        ray(at(x, 500.0, 1_230.0 + (above(x).1 + 2.0 - 1_230.0) * v), Vec3::Y)
    };
    // The upper corners of the glass lean in the more the deeper it goes, so the upright pieces lie behind that way, between
    // the frames of two windows. At the roof the tube of the body leaves less room
    let level = |face: f64| move |_: f64, v: f64| face + 11.0 * ease(v, 0.88, 0.95);
    let made = shell(&mut car.shapes, glazing, (&level(-28.0), &level(-31.0)), (&[], &[]), &rays)?;
    let made = cut_out(&mut car.shapes, &made, Axis::Y, &Drawing::sharp(&outline), (300.0, 1_200.0))?;
    // Along the roof it lies against the rail
    let rail = crate::pillars::rail_space(&mut car.shapes)?;
    let made = less(&car.shapes, &made, &[rail])?;
    car.add(tag("window seal", Look::Rubber, Stage::Glass, 18), &made)
}

/// The side windows lie flush in one dark band. The cover over the front pillar goes on from them to the windscreen, and
/// strips close the band below. Those of the doors stand far enough inside to let the glass pass.
pub fn windows(car: &mut Car) -> Result<()> {
    window_seals(car)?;
    let dark = |name, group| tag(name, Look::Piano, Stage::Glass, group);
    pillar_covers(car, dark("windscreen pillar cover", 18), tag("pillar seal", Look::Rubber, Stage::Glass, 18))?;
    for window in &WINDOWS {
        let outline = Drawing::sharp(&window.corners((0.0, 0.0, 0.0), LOWER_EDGE));
        let made = window.piece(&mut car.shapes, (0.0, -5.0), LOWER_EDGE, &outline)?;
        car.add(tag(window.name, Look::Glass, Stage::Glass, window.group), &made)?;
        let moves = window.group < 13;
        let ((ahead, behind, above), wide) = WINDOW_FRAME;
        // The strip fills the space between the feet of the frame
        let lean = |by: f64| if window.group == 11 { leaning(by) } else { by };
        let ends = if moves { (lean(ahead + wide) + 1.0, behind + wide + 1.0) } else { (2.0, 6.0) };
        let (levels, low) = if moves { ((-32.7, -35.7), -74.0) } else { ((-8.0, -11.0), -18.0) };
        // Its upper edge lies so high, where the foot of the frame before it still leans
        let high = belt(window.edges.0(1_250.0)) + 4.0;
        let (from, to) = (window.edges.0(high) + ends.0, window.edges.1(high) - ends.1);
        let strip = |u: f64, v: f64| {
            let x = from + (to - from) * u;
            ray(at(x, 600.0, belt(x) + low + (4.0 - low) * v), Vec3::Y)
        };
        let made = panel(&mut car.shapes, glazing, levels, &[], &strip)?;
        car.add(dark("belt strip", 31), &made)?;
        if !moves {
            // The last window is glued to its strip, and the strip to the panel below the window
            let rubber = |name| tag(name, Look::Rubber, Stage::Glass, window.group);
            let ring = |less: f64| Drawing::sharp(&window.corners((less, less, less), LOWER_EDGE + less));
            let bead = window.piece(&mut car.shapes, (-6.0, -7.75), LOWER_EDGE, &ring(3.0))?;
            let inner = push(&mut car.shapes, Axis::Y, &[ring(12.0)], 300.0, 1_200.0)?;
            let bead = less(&car.shapes, &bead, &[inner])?;
            car.add(rubber("window bead"), &bead)?;
            let (reach, (upper, lower)) = BORDER;
            let print = window.piece(&mut car.shapes, (upper - 5.0, lower - 5.0), LOWER_EDGE, &ring(0.5))?;
            let inner = Drawing::soft(&window.corners((reach, reach, reach), LOWER_EDGE + reach), 10.0);
            let inner = push(&mut car.shapes, Axis::Y, &[inner], 300.0, 1_200.0)?;
            let print = less(&car.shapes, &print, &[inner])?;
            car.add(tag("glass border", Look::Black, Stage::Glass, window.group), &print)?;
            // Behind it a rubber stands in the seam
            let [_, near, far, _] = window.corners((0.0, -0.3, 0.0), LOWER_EDGE);
            let wide = GAP + MORE - 0.6;
            let seam = Drawing::sharp(&[near, (near.0 + wide, near.1), (far.0 + wide, far.1), far]);
            let made = window.piece(&mut car.shapes, (SEAL, -5.0), LOWER_EDGE, &seam)?;
            car.add(rubber("window side seal"), &made)?;
            // Its foot goes on below the edge of the panel, so that nothing light is seen in the seam
            let (wide, low) = (wide + 12.0, 12.0);
            let foot = Drawing::sharp(&[
                (near.0 + 0.2 * low, near.1 - low),
                (near.0 + wide, near.1 - low),
                (far.0 + wide, far.1),
                far,
                near,
            ]);
            let made = window.piece(&mut car.shapes, (-5.1, -8.2), LOWER_EDGE - low, &foot)?;
            car.add(rubber("window side foot"), &made)?;
            let below = |u: f64, v: f64| {
                let x = from + 4.0 + (to - from - 8.0) * u;
                ray(at(x, 600.0, belt(x) - 17.0 + 6.0 * v), Vec3::Y)
            };
            let bead = panel(&mut car.shapes, glazing, (6.0, -7.75), &[], &below)?;
            let beyond = panel(&mut car.shapes, whole, (60.0, -SHEET - 0.25), &[], &|u, v| {
                below(1.02 * u - 0.01, 2.0 * v - 0.5)
            })?;
            let bead = less(&car.shapes, &bead, &[beyond])?;
            car.add(rubber("strip bead"), &bead)?;
        }
        if moves {
            // It stands on the upper edge of the sheet of the door
            let foot = -77.7;
            // Its front foot stands upright where the edge of the glass would leave the door
            let upright = |[low, _, _, high]: [Flat; 4], x: f64| {
                let knee = low.1 + (high.1 - low.1) * ((x - low.0) / (high.0 - low.0)).max(0.02);
                [(low.0.max(x), low.1), (low.0 + (high.0 - low.0) * (knee - low.1) / (high.1 - low.1), knee)]
            };
            let outer = window.corners((lean(ahead), behind, above), foot);
            let inner = window.corners((lean(ahead + wide), behind + wide, above + wide), foot);
            let front = if window.group == 11 { DOORS.0 + 13.0 } else { 0.0 };
            let (one, two) = (upright(outer, front), upright(inner, front + wide));
            let outline = [one[0], one[1], outer[3], outer[2], outer[1], inner[1], inner[2], inner[3], two[1], two[0]];
            let made = window.piece(&mut car.shapes, FRAME_LEVELS, foot, &Drawing::sharp(&outline))?;
            car.add(tag("window frame", Look::Black, Stage::Doors, window.group - 10), &made)?;
        }
    }
    Ok(())
}
