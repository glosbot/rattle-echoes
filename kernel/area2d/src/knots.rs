// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines that run into themselves or into each other.

use crate::enclosed::{TOUCH, areas_in};
use crate::finder::Finder;
use crate::groups::Groups;
use crate::net::Ring;
use crate::{Border, OPEN};
use num::{Error, Result, Vec2};

/// Refuses closed borders that are not those of an area, and says why and where: they cross themselves or each other,
/// run back along themselves, or one lies on the wrong side of another one.
///
/// The outer border and its holes run in opposite directions, whichever of them counter-clockwise. Where borders touch
/// in single points, the area is sound. Points up to 0.00001 mm apart count as one.
pub fn check_area(borders: &[Border]) -> Result<()> {
    check(borders, |finder| {
        let rings = finder.net.rings()?;
        let rounds = finder.rounds(&rings)?;
        let is_thin = |ring: &Ring| finder.net.is_thin(&ring.steps, ring.area, ring.length, TOUCH);
        let wide = rings.iter().zip(&rounds).filter(|(ring, _)| !is_thin(ring));
        let (low, high) = wide.fold((0, 0), |(low, high), (_, [count, _])| (low.min(*count), high.max(*count)));
        let knots = Knots::of(finder);
        Some(match (knots.along, knots.across) {
            (Some(at), _) => Some(format!("runs along itself or another one near {}", words(at))),
            _ if high - low < 2 => None,
            (None, Some(at)) => Some(format!("crosses itself or another one near {}", words(at))),
            (None, None) => Some("lies on the wrong side of another one".to_string()),
        })
    })
}

/// Refuses outlines, open or closed, that meet themselves or each other anywhere but at the ends of two pieces, and
/// says where. Points up to 0.00001 mm apart count as one.
pub fn check_lines(outlines: &[Border]) -> Result<()> {
    check(outlines, |finder| {
        let knots = Knots::of(finder);
        let along = knots.along.map(|at| format!("runs along itself or another one near {}", words(at)));
        Some(along.or(knots.across.map(|at| format!("crosses or touches itself or another one near {}", words(at)))))
    })
}

fn words(at: Vec2) -> String {
    // Without a minus before a zero.
    let round = |x: f64| (x * 1e3).round() / 1e3 + 0.0;
    format!("({}, {})", round(at.x), round(at.y))
}

fn check(borders: &[Border], find: impl Fn(&Finder) -> Option<Option<String>>) -> Result<()> {
    let (mut curves, mut sides, mut joints) = (Vec::new(), Vec::new(), Vec::new());
    for border in borders {
        let (Some((_, first)), Some((_, last))) = (border.first(), border.last()) else { continue };
        let from = 2 * curves.len() as u32;
        let count = 2 * border.len() as u32;
        let is_open = (first.start_point() - last.end_point()).length() > OPEN;
        let ends = (0..count - 2 * is_open as u32).step_by(2);
        joints.extend(ends.map(|i| [from + i + 1, from + (i + 2) % count]));
        sides.extend(border.iter().map(|(_, piece)| [if piece.start < piece.end { 1 } else { -1 }, 0]));
        curves.extend_from_slice(border);
    }
    match areas_in(&curves, &sides, &joints, "the outlines", find)? {
        Some(fault) => Err(Error::refused(format!("an outline {fault}"))),
        None => Ok(()),
    }
}

/// Where outlines meet in other ways than two ends that meet.
struct Knots {
    /// A place where one runs along another one.
    along: Option<Vec2>,
    /// A place from which more than two ways lead.
    across: Option<Vec2>,
}

/// Places that hang together by pieces that lie on each other.
#[derive(Clone, Copy, Default)]
struct Cluster {
    places: usize,
    /// How many of them are ends of whole curves.
    ends: usize,
    doubles: usize,
    /// The pieces that lead away from it.
    ways: usize,
}

impl Knots {
    fn of(finder: &Finder) -> Knots {
        let net = finder.net;
        let mut groups = Groups::new(net.places);
        for (places, _) in net.all.iter().filter(|(_, is_double)| *is_double) {
            groups.join(places[0], places[1]);
        }
        let mut clusters = vec![Cluster::default(); net.places];
        for &(places, is_double) in &net.all {
            if is_double {
                clusters[groups.of(places[0]) as usize].doubles += 1;
            } else {
                places.iter().for_each(|&place| clusters[groups.of(place) as usize].ways += 1);
            }
        }
        // A spline has several curves in the net; only its own ends count.
        let given = finder.given;
        let is_first = |curve: usize| curve == 0 || given[curve - 1] != given[curve];
        let is_last = |curve: usize| curve + 1 == given.len() || given[curve + 1] != given[curve];
        let stops: Vec<(u32, u32, Vec2)> = net.stops().collect();
        let mut seen = vec![(false, false); net.places];
        for (i, &(curve, place, _)) in stops.iter().enumerate() {
            let begins = i == 0 || stops[i - 1].0 != curve;
            let ends = i + 1 == stops.len() || stops[i + 1].0 != curve;
            let is_end = begins && is_first(curve as usize) || ends && is_last(curve as usize);
            let (known, known_end) = std::mem::replace(&mut seen[place as usize], (true, is_end));
            seen[place as usize].1 |= known_end;
            let cluster = &mut clusters[groups.of(place) as usize];
            cluster.places += !known as usize;
            cluster.ends += (is_end && !known_end) as usize;
        }
        // Two curves that run into each other in a sharp corner lie on each other only next to it: there is one end, and
        // the pieces do not lead around anything.
        let mut find = |is_knot: fn(&Cluster) -> bool| {
            let mut places = stops.iter().filter(|(_, place, _)| is_knot(&clusters[groups.of(*place) as usize]));
            places.next().map(|(.., at)| *at)
        };
        Knots { along: find(|c| c.doubles > 0 && (c.ends > 1 || c.doubles >= c.places)), across: find(|c| c.ways > 2) }
    }
}
