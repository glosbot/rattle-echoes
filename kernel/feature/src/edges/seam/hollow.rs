// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A bend of a face that is narrower than the ball: a hollow beside inner edges, a ridge beside outer ones.
//!
//! The ball cannot follow the face there. It rolls along one wall until it touches the other wall as well, and from there
//! along that one. A ball that touched each place of the bend in turn would leave a surface that crosses itself. The part
//! behind the crossing is cut off, so the rounding gets a sharp crease there. The crease begins where the ball touched
//! the other side of the edge.
//!
//! Where the bend runs straight across the way, the crease ends inside of the rounding: close to the face the rounding is
//! no wider than the bend. There the two parts of the rounding go on into each other. The border between them follows the
//! crease and then the ball to the ground of the bend.
//!
//! Where the bend runs at a slant, the crease can come out on the face. There the ball of one part touches the face. The
//! ball of the other part touches it farther away, and in between that part cuts the face.

use super::super::missing;
use super::ball::{Place, lean};
use super::band::arc;
use super::roll::{FAR, STEP, Stretch, Touch, Way, reach};
use super::track::{Track, odd};
use geom::Segment;
use num::{Error, Result, Vec3};

/// Where the ball lies no deeper than this in the walls of a bend, in millimetres, the bend counts as wide enough.
pub(super) const SLIGHT: f64 = 1e-6;

/// A rounding is refused when the way of the ball's centre from one crease to the next is shorter than this, in radii of
/// the ball.
///
/// Chosen: nothing in the shape forbids less. But Fusion refused every such rounding whose radius is known, and made every
/// other one. It made two with 1.00 and 1.13 radii between the closest creases, and refused three with 0.57, 0.56 and 0.31
/// and a fourth with less than 0.75.
const ROOM: f64 = 0.75;

/// What such a refusal says.
pub(super) const CROWDED: &str = "the ball is so wide that too little of the rounding is left between two narrow bends of a \
                                  face beside these edges";

/// The border between two parts of a rounding in a narrow bend, as one of them sees it.
#[derive(Clone, Debug)]
pub(super) struct Crease {
    /// The side of the way on which the bend is, 0 or 1.
    pub side: usize,
    /// From the place that the ball touches on the other side to where the arcs of both parts no longer cross, or to the
    /// face with the bend.
    pub ridge: Segment,
    pub onwards: Onwards,
    /// The balls between the one that touches both walls and the last one of this part, in walking order. The surface of
    /// the rounding goes on along them.
    pub hidden: Vec<Place>,
}

/// How the border of a part goes on from the end of a crease to the place that its last ball touches in the bend.
#[derive(Clone, Debug)]
pub(super) enum Onwards {
    /// The crease ends inside of the rounding. This is the way along the ball to the ground of the bend, for both parts.
    Ground(Segment),
    /// The crease ends at this place.
    Touched,
    /// The crease ends on the face, and this is where the part cuts the face.
    Cut(Segment),
}

impl Crease {
    /// The same crease on the way back, where left is right.
    pub fn turned(&self) -> Crease {
        let hidden = self.hidden.iter().rev().map(Place::turned).collect();
        Crease { side: 1 - self.side, ridge: self.ridge.clone(), onwards: self.onwards.clone(), hidden }
    }
}

/// A bend that is narrower than the ball, by the places of a stretch.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fold {
    side: usize,
    /// Where the centre turns back, and where it goes on.
    turns: [usize; 2],
    /// The way of the centre crosses itself: behind the first of these places, and before the second one.
    crossing: [usize; 2],
}

/// The balls on the way through a bend. When the bend is as wide as the ball, the centre never turns back.
pub(super) struct Through {
    pub places: Vec<Place>,
    pub fold: Option<Fold>,
    pub along: Vec3,
}

impl Way<'_, '_> {
    /// Rolls the ball on through a bend on one of the sides that are `bent`, step by step along the face there. None when
    /// it loses the faces.
    pub fn through(
        &self,
        touches: [Touch; 2],
        bent: [bool; 2],
        before: &[Place],
        along: Vec3,
    ) -> Result<Option<Through>> {
        let mut wide = None;
        for side in 0..2 {
            let Touch::Face(_) = touches[side] else { continue };
            if !bent[side] {
                continue;
            }
            let Some(through) = self.along_face(touches, side, before, along)? else { continue };
            if through.fold.is_some() {
                return Ok(Some(through));
            }
            wide = wide.or(Some(through));
        }
        Ok(wide)
    }

    fn along_face(&self, touches: [Touch; 2], side: usize, before: &[Place], along: Vec3) -> Result<Option<Through>> {
        /// The steps on the face are so much shorter than the usual ones, because a bend may be narrow.
        const SHORTER: f64 = 8.0;
        /// It comes to its end after this part of a usual step, so that it passes over nothing that lies behind one.
        const ENOUGH: f64 = 0.8;
        /// The way through a bend is not longer than this, in radii of the ball.
        const LONGEST: f64 = 6.0;
        let Some(from) = before.last() else { return Ok(None) };
        let usual = self.ring.radius * STEP;
        let mut sides = self.beside(touches, from);
        let mut places = before.to_vec();
        let (mut along, mut way) = (along, along);
        let mut turns = Vec::new();
        while places.len() < before.len() + (LONGEST * SHORTER / STEP) as usize {
            let here = places[places.len() - 1];
            let guess = here.touch[side] + way * (usual / SHORTER);
            let next = lean(&mut sides, side, guess, way, reach(self.ring));
            let Some(next) = next.filter(|next| (next.centre - here.centre).length() < FAR * usual) else {
                return Ok(None);
            };
            along = self.onwards(&next, along)?;
            let forth = (next.centre - here.centre).dot(along) > 0.0;
            let Some(ahead) = (next.touch[side] - here.touch[side]).unit() else { return Ok(None) };
            way = ahead;
            places.push(next);
            // It turns back, and then it turns forth
            if turns.len() < 2 && forth == (turns.len() == 1) {
                turns.push(places.len() - 2);
            }
            let mut fold = match turns[..] {
                [back, on] => crossed(&places, back).map(|last| Fold {
                    side,
                    turns: [back, on],
                    crossing: [last, places.len() - 1],
                }),
                _ => None,
            };
            if fold.is_some_and(|fold| deep(&places[fold.crossing[0]..], side, self.ring.radius) < SLIGHT) {
                fold = None;
                turns.clear();
            }
            if fold.is_some() || turns.is_empty() && (next.centre - from.centre).length() > ENOUGH * usual {
                return Ok(Some(Through { places: places.split_off(before.len()), fold, along }));
            }
        }
        Ok(None)
    }

    /// The parts of the stretches of a whole ring between its creases.
    pub fn creased(&self, stretches: Vec<(Stretch, Vec<Fold>)>) -> Result<Vec<Stretch>> {
        self.room(&stretches)?;
        let mut parts = Vec::new();
        for (stretch, folds) in stretches {
            parts.extend(self.parts(stretch, &folds)?);
        }
        Ok(parts)
    }

    /// Is there enough of the rounding left between two creases on the same side?
    fn room(&self, stretches: &[(Stretch, Vec<Fold>)]) -> Result<()> {
        let radius = self.ring.radius;
        let mut creases: [Vec<[f64; 2]>; 2] = [Vec::new(), Vec::new()];
        let mut whole = 0.0;
        for (stretch, folds) in stretches {
            let mut lengths = vec![whole];
            for pair in stretch.places.windows(2) {
                whole += (pair[1].centre - pair[0].centre).length();
                lengths.push(whole);
            }
            for fold in folds {
                creases[fold.side].push(fold.crossing.map(|place| lengths[place]));
            }
        }
        for creases in &creases {
            let next = creases.iter().skip(1).map(|next| next[0]).chain(creases.first().map(|first| first[0] + whole));
            for (one, next) in creases.iter().zip(next) {
                if next - one[1] < ROOM * radius {
                    return Err(Error::refused(CROWDED));
                }
            }
        }
        Ok(())
    }

    /// The parts of a stretch between its creases. A stretch without stops goes all the way around.
    fn parts(&self, stretch: Stretch, folds: &[Fold]) -> Result<Vec<Stretch>> {
        if folds.is_empty() {
            return self.divided(stretch);
        }
        let touches = stretch.touches;
        if touches.iter().any(|touch| matches!(touch, Touch::Edge(_))) {
            return Err(missing("a rounding in a narrow bend and around an edge at once"));
        }
        if folds.iter().any(|fold| fold.side != folds[0].side) {
            return Err(missing("a rounding with narrow bends on both sides"));
        }
        let places = &stretch.places;
        let mut parts: Vec<Stretch> = Vec::new();
        let mut open = Stretch { touches, places: Vec::new(), stops: [stretch.stops[0], None], creases: [None, None] };
        let mut next = 0;
        for fold in folds {
            let [last, first] = fold.crossing;
            if last < next {
                return Err(missing("a rounding with two narrow bends that are close together"));
            }
            let (balls, [there, back]) = self.crease(touches, places, *fold)?;
            open.places.extend(&places[next..=last]);
            open.places.push(balls[0]);
            open.creases[1] = Some(there);
            parts.push(open);
            open = Stretch { touches, places: vec![balls[1]], stops: [None; 2], creases: [Some(back), None] };
            next = first;
        }
        open.places.extend(&places[next..]);
        open.stops[1] = stretch.stops[1];
        if stretch.stops[0].is_none() {
            // The place where the way began is not a border
            let first = parts.remove(0);
            open.places.extend(&first.places[1..]);
            open.creases[1] = first.creases[1].clone();
        }
        parts.push(open);
        Ok(parts)
    }

    /// The ball that touches both walls of a bend, as it arrives and as it goes on, and the crease behind it, as it is
    /// seen from both parts.
    fn crease(&self, touches: [Touch; 2], places: &[Place], fold: Fold) -> Result<([Place; 2], [Crease; 2])> {
        let Fold { side, turns, crossing: [last, first] } = fold;
        let mut track = Track::new(self.sides(touches), &places[last..=first], side, self.ring);
        let ends = track.corner().ok_or_else(odd)?;
        let [Some(out), Some(behind)] = ends.map(|end| track.at(end)) else { return Err(odd()) };
        let corner = out.touch[1 - side];
        // How far the surface of each part goes on
        let (ridge, onwards, until) = if let Some(exit) = track.exit(ends)? {
            let ridge = track.ridge(ends, corner, exit.lengths[1] - exit.lengths[0], None)?;
            let (cut, end) = track.cut(&exit)?;
            let (mut onwards, mut until) = ([Onwards::Touched, Onwards::Touched], exit.lengths);
            onwards[1 - exit.part] = Onwards::Cut(cut);
            until[1 - exit.part] = end;
            (ridge, onwards, until)
        } else {
            /// Two arcs that are closer together than this part of the first distance say too little. The crease is even
            /// there.
            const CLOSEST: f64 = 0.1;
            let (ground, turn) = track.ground(turns.map(|turn| track.lengths[turn - last]))?;
            let middle = track.at(ground).ok_or_else(odd)?;
            let end = track.arc(ground).ok_or_else(odd)?.point(self.ring.radius, turn);
            let ridge = track.ridge(ends, corner, (ends[1] - ends[0]) * CLOSEST, Some(end))?;
            let arc = arc(middle.centre, [end, middle.touch[side]], self.ring.radius)?;
            (ridge, [Onwards::Ground(arc.clone()), Onwards::Ground(arc)], [ground; 2])
        };
        let [Some(there), Some(back)] = until.map(|until| track.at(until)) else { return Err(odd()) };
        let between = |from: f64, to: f64| {
            let all = places[last..=first].iter().zip(&track.lengths);
            all.filter(|(_, at)| (from..to).contains(*at)).map(|(place, _)| *place).collect::<Vec<Place>>()
        };
        let before = [between(ends[0], until[0]), vec![there]].concat();
        let after = [vec![back], between(until[1], ends[1])].concat();
        let [one, other] = onwards;
        let one = Crease { side, ridge: ridge.clone(), onwards: one, hidden: before };
        Ok(([out, behind], [one, Crease { side, ridge, onwards: other, hidden: after }]))
    }
}

/// How deep some of these balls lie in the face that others of them touch.
fn deep(places: &[Place], side: usize, radius: f64) -> f64 {
    let touched =
        |ball: &Place| places.iter().map(|other| (other.touch[side] - ball.centre).length()).fold(radius, f64::min);
    radius - places.iter().map(touched).fold(radius, f64::min)
}

/// The place behind which the last step crosses the way of the centre up to a turn, the closest one to the turn.
fn crossed(places: &[Place], turn: usize) -> Option<usize> {
    let step = |number: usize| (places[number].centre, places[number + 1].centre - places[number].centre);
    let (start, back) = step(places.len() - 2);
    (0..turn).rev().find(|number| {
        let (from, way) = step(*number);
        // The places where the two steps are closest to each other
        let across = way.cross(back);
        let size = across.dot(across);
        let between = start - from;
        let parts = [between.cross(back).dot(across) / size, between.cross(way).dot(across) / size];
        let beside = between.dot(across).abs() / size.sqrt();
        parts.iter().all(|part| (0.0..=1.0).contains(part)) && beside < 0.1 * (way.length() + back.length())
    })
}
