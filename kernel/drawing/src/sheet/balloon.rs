// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Balloons after ISO 6433: item numbers in circles around a view, with leaders that don't cross.

use super::builder::Sheet;
use super::fit;
use super::rect::Rect;
use crate::ink::{Anchor, Ink, Pen};
use num::{Error, Result, Vec2};

/// How a leader ends on the part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// An arrow, on an edge or outline.
    Arrow,
    /// A dot, on a face.
    Dot,
}

/// A balloon.
#[derive(Clone, Debug, PartialEq)]
pub struct Balloon {
    /// The item numbers; more than one stand side by side on one leader, the first one nearest.
    pub items: Vec<u32>,
    /// The number of pieces, written under the item number in a split circle. Only with one item.
    pub pieces: Option<u32>,
    /// The visible place of the part on the paper where the leader ends.
    pub at: Vec2,
    /// How it ends there.
    pub mark: Mark,
}

impl Balloon {
    /// A balloon with one item number.
    pub fn new(item: u32, at: Vec2, mark: Mark) -> Balloon {
        Balloon { items: vec![item], pieces: None, at, mark }
    }
}

/// How balloons are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balloons {
    /// The diameter of a circle, in millimetres.
    pub diameter: f64,
    /// The room between the view and the circles, in millimetres. It grows when a leader would run through a circle.
    pub away: f64,
    /// Whether balloons stand on lines above and below the view too, not only left and right.
    pub all_sides: bool,
}

impl Default for Balloons {
    fn default() -> Balloons {
        Balloons { diameter: 10.0, away: 12.0, all_sides: false }
    }
}

/// A balloon with its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    /// The centres of its circles, one for each item, the first one at the leader.
    pub circles: Vec<Vec2>,
    /// The end of the leader on the part.
    pub at: Vec2,
}

/// Which side of the view a balloon stands on, as the way from the view to it.
type Side = Vec2;

/// Whether two straight pieces have a place in common.
pub fn crosses(a: [Vec2; 2], b: [Vec2; 2]) -> bool {
    let (r, s) = (a[1] - a[0], b[1] - b[0]);
    let q = b[0] - a[0];
    let across = r.cross(s);
    let size = r.length() * s.length() + 1e-300;
    if across.abs() > 1e-9 * size {
        let (t, u) = (q.cross(s) / across, q.cross(r) / across);
        return (-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u);
    }
    // Side by side: common places only on one line
    if q.cross(r).abs() > 1e-9 * (r.length() + 1e-300) * (q.length() + 1.0) {
        return false;
    }
    let long = r.dot(r);
    let (t, u) = (q.dot(r) / long, (b[1] - a[0]).dot(r) / long);
    t.max(u) >= -1e-9 && t.min(u) <= 1.0 + 1e-9
}

/// Places along a line, as near as possible to the wished ones, at least `apart` from each other, within the limits.
fn spread(wished: &mut [(f64, usize)], apart: f64, low: f64, high: f64) -> Result<()> {
    if (wished.len() as f64 - 1.0) * apart > high - low + 1e-9 {
        return Err(Error::refused(format!("{} balloons don't fit side by side beside the view", wished.len())));
    }
    wished.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut next = low;
    for one in wished.iter_mut() {
        one.0 = one.0.max(next);
        next = one.0 + apart;
    }
    let mut last = high;
    for one in wished.iter_mut().rev() {
        one.0 = one.0.min(last);
        last = one.0 - apart;
    }
    Ok(())
}

/// The first place of the circles and the side, for each balloon.
fn slots(balloons: &[Balloon], view: Rect, style: &Balloons, away: f64, room: Rect) -> Result<Vec<(Vec2, Side)>> {
    let middle = view.centre();
    let half = Vec2::new(view.width().max(1e-6), view.height().max(1e-6)) / 2.0;
    let side = |p: Vec2| {
        let d = p - middle;
        let (x, y) = (d.x / half.x, d.y / half.y);
        if !style.all_sides || x.abs() >= y.abs() {
            Vec2::new(if x < 0.0 { -1.0 } else { 1.0 }, 0.0)
        } else {
            Vec2::new(0.0, if y < 0.0 { -1.0 } else { 1.0 })
        }
    };
    let off = away + style.diameter / 2.0;
    let mut found = vec![(Vec2::ZERO, Vec2::ZERO); balloons.len()];
    for way in [Vec2::new(-1.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0)] {
        let upright = way.y == 0.0;
        let along = |p: Vec2| if upright { p.y } else { p.x };
        let mut wished: Vec<(f64, usize)> =
            (0..balloons.len()).filter(|&i| side(balloons[i].at) == way).map(|i| (along(balloons[i].at), i)).collect();
        if wished.is_empty() {
            continue;
        }
        // Stacked circles above or below the view stand one above the other
        let deepest = wished.iter().map(|w| balloons[w.1].items.len()).max().unwrap_or(1);
        let apart = style.diameter + 2.0;
        let (low, high) = (along(room.low) + style.diameter / 2.0, along(room.high) - style.diameter / 2.0);
        spread(&mut wished, apart, low, high)?;
        let line = if upright {
            if way.x < 0.0 { view.low.x - off } else { view.high.x + off }
        } else if way.y < 0.0 {
            view.low.y - off
        } else {
            view.high.y + off
        };
        let reach = line + (way.x + way.y) * (style.diameter * (deepest as f64 - 0.5));
        let (near, far) = if upright { (room.low.x, room.high.x) } else { (room.low.y, room.high.y) };
        if reach < near - 1e-9 || reach > far + 1e-9 {
            return Err(Error::refused("there is no room for balloons beside the view"));
        }
        for (place, i) in wished {
            let at = if upright { Vec2::new(line, place) } else { Vec2::new(place, line) };
            found[i] = (at, way);
        }
    }
    Ok(found)
}

/// Swaps places until no two leaders cross. Each swap makes all leaders together shorter, so it comes to an end.
fn uncross(balloons: &[Balloon], slots: &mut [(Vec2, Side)]) -> Result<()> {
    let count = balloons.len();
    for _ in 0..4 * count * count + 16 {
        let mut swapped = false;
        for i in 0..count {
            for j in i + 1..count {
                if crosses([balloons[i].at, slots[i].0], [balloons[j].at, slots[j].0]) {
                    let now = (balloons[i].at - slots[i].0).length() + (balloons[j].at - slots[j].0).length();
                    let then = (balloons[i].at - slots[j].0).length() + (balloons[j].at - slots[i].0).length();
                    if then < now - 1e-9 {
                        slots.swap(i, j);
                        swapped = true;
                    }
                }
            }
        }
        if !swapped {
            return Ok(());
        }
    }
    Err(Error::limit("the leaders of the balloons could not be untangled"))
}

/// Whether all leaders are clear of each other and of the circles of the others.
fn clear(laid: &[Laid], diameter: f64) -> bool {
    let near = |p: Vec2, ends: [Vec2; 2]| {
        let way = ends[1] - ends[0];
        let t = ((p - ends[0]).dot(way) / way.dot(way).max(1e-300)).clamp(0.0, 1.0);
        (ends[0] + way * t - p).length()
    };
    laid.iter().enumerate().all(|(i, one)| {
        let leader = [one.at, one.circles[0]];
        laid.iter().enumerate().filter(|(j, _)| *j != i).all(|(_, other)| {
            !crosses(leader, [other.at, other.circles[0]])
                && other.circles.iter().all(|c| near(*c, leader) > diameter / 2.0)
        })
    })
}

/// Places balloons on lines at the sides of `view`, inside of `room`, so that no two leaders cross and no leader runs
/// through a circle. The order along the sides follows the places on the part. Refused when there is no room or two
/// balloons point to one place (stack them instead).
pub fn balloon_places(balloons: &[Balloon], view: Rect, style: &Balloons, room: Rect) -> Result<Vec<Laid>> {
    check(balloons, style)?;
    let mut away = style.away;
    for _ in 0..6 {
        let mut slots = slots(balloons, view, style, away, room)?;
        uncross(balloons, &mut slots)?;
        let laid: Vec<Laid> = balloons
            .iter()
            .zip(&slots)
            .map(|(balloon, (at, way))| {
                let circles = (0..balloon.items.len()).map(|k| *at + *way * (style.diameter * k as f64)).collect();
                Laid { circles, at: balloon.at }
            })
            .collect();
        if clear(&laid, style.diameter) {
            return Ok(laid);
        }
        away += style.diameter;
    }
    Err(Error::refused("the balloons can't be placed without a leader through a circle"))
}

fn check(balloons: &[Balloon], style: &Balloons) -> Result<()> {
    if balloons.is_empty() {
        return Err(Error::argument("no balloons"));
    }
    if !(style.diameter >= 5.0 && style.diameter.is_finite() && style.away >= 0.0 && style.away.is_finite()) {
        return Err(Error::argument("a balloon has a diameter of 5 mm or more"));
    }
    for (i, balloon) in balloons.iter().enumerate() {
        if balloon.items.is_empty() || (balloon.pieces.is_some() && balloon.items.len() > 1) {
            return Err(Error::argument("a balloon has one item with pieces, or one or more items without"));
        }
        if !(balloon.at.x.is_finite() && balloon.at.y.is_finite()) {
            return Err(Error::argument("a balloon points to a place"));
        }
        if balloons[..i].iter().any(|b| (b.at - balloon.at).length() < 1e-6) {
            return Err(Error::argument("two balloons point to one place: stack them instead"));
        }
    }
    Ok(())
}

/// The ink of laid balloons.
pub fn balloon_ink(balloons: &[Balloon], laid: &[Laid], diameter: f64) -> Result<Ink> {
    if balloons.len() != laid.len() {
        return Err(Error::argument("each balloon has one place"));
    }
    let mut ink = Ink::default();
    let radius = diameter / 2.0;
    for (balloon, place) in balloons.iter().zip(laid) {
        let Some(&first) = place.circles.first() else {
            return Err(Error::argument("a balloon without a circle"));
        };
        let towards = place.at - first;
        if towards.length() > radius {
            let way = towards / towards.length();
            ink.line(first + way * radius, place.at, Pen::Thin);
            match balloon.mark {
                Mark::Arrow => {
                    let back = place.at - way * 3.0;
                    let side = Vec2::new(-way.y, way.x) * 0.5;
                    ink.fill(&[place.at, back + side, back - side]);
                }
                Mark::Dot => ink.dot(place.at, 0.75),
            }
        }
        for (centre, item) in place.circles.iter().zip(&balloon.items) {
            ink.circle(*centre, radius, Pen::Thin);
            let text = item.to_string();
            match balloon.pieces {
                None => {
                    let height = fit::fitting("balloon", &text, diameter / 2.0, fit::SMALLEST, 0.8 * diameter)?;
                    ink.write(*centre - Vec2::new(0.0, height / 2.0), height, Anchor::Middle, text);
                }
                Some(pieces) => {
                    ink.line(*centre - Vec2::new(radius, 0.0), *centre + Vec2::new(radius, 0.0), Pen::Thin);
                    for (text, lift) in [(text, 0.6), (format!("{pieces}"), -0.6)] {
                        let height = 0.28 * diameter;
                        let room = 0.7 * diameter;
                        let height = fit::fitting("balloon", &text, height, 1.8_f64.min(height), room)?;
                        let y = if lift > 0.0 { lift } else { lift - height };
                        ink.write(*centre + Vec2::new(0.0, y), height, Anchor::Middle, text);
                    }
                }
            }
        }
    }
    Ok(ink)
}

impl Sheet {
    /// Places balloons around the box of a view that is on the sheet, clear of what else is there.
    pub fn balloons(&mut self, balloons: &[Balloon], view: Rect, style: &Balloons) -> Result<Vec<Laid>> {
        let laid = balloon_places(balloons, view, style, self.space())?;
        let radius = style.diameter / 2.0;
        let boxes: Vec<Rect> =
            laid.iter().flat_map(|l| l.circles.iter()).map(|c| Rect::spanned(*c, *c).grown(radius)).collect();
        // Another view may stand beside this one: a circle on it would be unreadable
        let own = |t: &Rect| t.overlaps(&view);
        if boxes.iter().any(|b| !self.space().contains(b) || self.taken().iter().any(|t| !own(t) && t.overlaps(b))) {
            return Err(Error::refused("a balloon would cover something else on the sheet"));
        }
        let ink = balloon_ink(balloons, &laid, style.diameter)?;
        self.taken.extend(boxes);
        self.add(ink);
        Ok(laid)
    }
}
