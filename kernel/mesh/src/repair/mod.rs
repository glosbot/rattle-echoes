// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Finds what is wrong with a mesh from a file, and repairs it.
//!
//! | wrong | module |
//! | --- | --- |
//! | points that should be one, triangles without corners, triangles that are there twice | `points` |
//! | borders that nearly meet, points on a side that does not know them | `seams` |
//! | triangles that look the wrong way | `turn` |
//! | holes | `holes`, `fill`, and `smooth` for round skins |
//! | parts that cross each other or lie inside of each other | [`crate::unclean`] |
//! | triangles that are thinner than what they show | `thin` |

mod fill;
mod holes;
mod points;
mod seams;
mod sides;
mod smooth;
mod thin;
mod turn;

use crate::unclean::{Inside, join, six_volumes, touches};
use body::Mesh;
pub use holes::Hole;
use num::{Error, Result};
use sides::sides;

/// How a hole is closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holes {
    /// It stays open. The result is then a surface, and nothing is done about crossings.
    Leave,
    /// With as few triangles as its border needs: flat where the border is flat.
    #[default]
    Flat,
    /// With triangles as fine as those around it, which go on where the skin around the hole bends. A hole whose border
    /// is flat becomes a bulge, too, if the skin beside it leans; so it is for round skins.
    Smooth,
}

/// What a repair does. All lengths in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Repair {
    /// Points that are no farther from each other become one. 0 joins only equal ones.
    pub near: f64,
    /// Borders that lie no farther beside each other are sewn, also where one has points that the other lacks. Points on
    /// closed skins never move by it. 0 sews nothing.
    pub gap: f64,
    /// What happens to holes.
    pub holes: Holes,
    /// Only holes with a shorter border are closed. When one is left, nothing is done about crossings.
    pub longest: f64,
    /// What counts as the inside where parts overlap or lie in each other; all skins inside of it go. `None` leaves
    /// everything as it is.
    pub inside: Option<Inside>,
    /// Triangles with a smaller height go, when that does not fold the skin. 0 keeps all.
    pub thin: f64,
    /// Parts that hang together and have a smaller volume go, in mm³. 0 keeps all.
    pub crumbs: f64,
}

impl Default for Repair {
    /// Joins points up to 0.00001 mm and sews borders up to 0.001 mm apart, closes all holes flat, and leaves one skin
    /// without crossings.
    fn default() -> Repair {
        Repair {
            near: 1e-5,
            gap: 1e-3,
            holes: Holes::Flat,
            longest: f64::INFINITY,
            inside: Some(Inside::Positive),
            thin: 1e-6,
            crumbs: 0.0,
        }
    }
}

/// What a mesh has wrong with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Faults {
    /// Points in the place of another one.
    pub points: usize,
    /// Triangles that use a point twice, or whose corners lie on one line.
    pub empty: usize,
    /// Triangles that are there again, whichever way they look.
    pub doubled: usize,
    /// Triangles that look the other way than most of their part, or belong to a part that looks inwards. For a part with
    /// only one side this is 0.
    pub turned: usize,
    /// Sides with more than two triangles.
    pub crowded: usize,
    /// The borders, when all is joined and turned as it should be.
    pub holes: Vec<Hole>,
    /// Pairs of triangles that cross each other, cover each other, or touch elsewhere than in common corners and sides.
    pub crossings: usize,
}

impl Faults {
    /// Whether there is nothing to repair.
    pub fn is_clean(&self) -> bool {
        *self == Faults::default()
    }
}

/// What a repair did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Points that became one with another.
    pub joined: usize,
    /// Empty and doubled triangles that went.
    pub dropped: usize,
    /// Points of borders that were joined or put on a side of another border.
    pub sewn: usize,
    /// Triangles that were turned over.
    pub turned: usize,
    /// The holes that were closed.
    pub closed: Vec<Hole>,
    /// The holes that are still there.
    pub left: Vec<Hole>,
    /// Pairs of triangles that crossed or touched each other before they were divided.
    pub crossings: usize,
    /// Thin triangles that went, and those that had to stay.
    pub thin: [usize; 2],
    /// Parts that were too small.
    pub crumbs: usize,
}

/// Looks for all faults and changes nothing. An `Argument`: a mesh whose numbers lead nowhere.
pub fn faults(mesh: &Mesh) -> Result<Faults> {
    crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
    let mut own = mesh.clone();
    let [points, mut empty] = points::join(&mut own, 0.0);
    let line = |t: &[u32; 3]| thin::height(t.map(|p| own.points[p as usize])) == 0.0;
    empty += own.triangles.iter().filter(|t| line(t)).count();
    let doubled = points::drop_doubles(&mut own, 0.0);
    let crossings = touches(&own)?.len();
    let crowded = sides(&own).values().filter(|all| all.len() > 2).count();
    let mut turned = turn::agree(&mut own).unwrap_or(0);
    turned += turn::outwards(&mut own);
    let holes = holes::holes(&own);
    Ok(Faults { points, empty, doubled, turned, crowded, holes, crossings })
}

/// Repairs a mesh. When no hole is left the result is a solid: closed, with two triangles at each side, and looking
/// outwards; with `inside` it does not cross itself either.
///
/// The steps, in this order: points joined, empty and doubled triangles dropped, borders sewn, triangles turned, holes
/// closed, parts turned outwards, crossings resolved, thin triangles and small parts dropped. New triangles in a hole have
/// surface numbers of their own, one for each hole; all others keep theirs.
///
/// Refused: a part with only one side, and negative lengths. An `Argument`: a mesh whose numbers lead nowhere.
pub fn repair(mesh: &Mesh, how: &Repair) -> Result<(Mesh, Report)> {
    crate::sound(mesh).map_err(|what| Error::argument(format!("the mesh {what}")))?;
    let lengths = [how.near, how.gap, how.longest, how.thin, how.crumbs];
    if !lengths.iter().all(|length| *length >= 0.0) || !(how.near + how.gap + how.thin).is_finite() {
        return Err(Error::refused("a repair needs distances from 0 on"));
    }
    let mut made = mesh.clone();
    let mut report = Report::default();
    let [joined, dropped] = points::join(&mut made, how.near);
    report.joined = joined;
    report.dropped = dropped + points::drop_doubles(&mut made, how.gap);
    if how.gap > 0.0 {
        report.sewn = seams::sew(&mut made, how.gap);
        report.dropped += points::drop_doubles(&mut made, 0.0);
    }
    report.turned = turn::agree(&mut made)?;
    let (short, long): (Vec<Hole>, Vec<Hole>) =
        holes::holes(&made).into_iter().partition(|hole| how.holes != Holes::Leave && hole.length <= how.longest);
    let patches = holes::close(&mut made, &short)?;
    if how.holes == Holes::Smooth {
        for patch in &patches {
            smooth::smooth(&mut made, patch);
        }
    }
    (report.closed, report.left) = (short, long);
    report.turned += turn::outwards(&mut made);
    points::drop_unused(&mut made);
    if let Some(inside) = how.inside.filter(|_| report.left.is_empty()) {
        report.crossings = touches(&made)?.len();
        made = join(&[&made], inside)?;
    }
    if how.thin > 0.0 {
        report.thin = thin::remove(&mut made, how.thin);
    }
    if how.crumbs > 0.0 {
        report.crumbs = drop_crumbs(&mut made, how.crumbs);
    }
    points::drop_unused(&mut made);
    if report.left.is_empty() && how.inside.is_some() {
        made.check().map_err(|why| Error::broken(format!("the repaired mesh is not sound: {why}")))?;
    }
    Ok((made, report))
}

/// Drops the parts with less volume than this.
fn drop_crumbs(mesh: &mut Mesh, least: f64) -> usize {
    let parts = sides::parts(mesh, &sides(mesh));
    let mut gone = vec![false; mesh.triangles.len()];
    let mut count = 0;
    for part in parts {
        let place = |t: &u32| mesh.triangles[*t as usize].map(|corner| mesh.points[corner as usize]);
        if six_volumes(part.iter().map(place)).abs() < 6.0 * least {
            part.iter().for_each(|&t| gone[t as usize] = true);
            count += 1;
        }
    }
    points::keep(mesh, |i, _| !gone[i]);
    count
}

/// The mesh with its inside out.
pub fn reversed(mesh: &Mesh) -> Mesh {
    Mesh { triangles: mesh.triangles.iter().map(|&[a, b, c]| [a, c, b]).collect(), ..mesh.clone() }
}
