// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The areas that curves enclose, as a sketch shows them.

use crate::finder::Finder;
use crate::flat::{Flat, level};
use crate::net::{Net, Sides};
use geom::Segment;
use num::{Error, Result, Vec2};

/// Points up to this far apart count as one, in millimetres. Drawings are full of ends that nearly meet: after a rotation
/// by some 1e-13 mm, after a solver or another program by up to about this much. No real strip is that thin.
pub const TOUCH: f64 = 1e-5;

/// A flat area between curves.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    /// The outer border counter-clockwise, then the borders of its holes clockwise.
    pub borders: Vec<Border>,
    /// In square millimetres, always more than 0: the inside of the outer border without the holes.
    pub size: f64,
    /// The centre of mass.
    pub centre: Vec2,
}

/// One closed border: pieces of curves in walking order, each with the number of its curve.
pub type Border = Vec<(u32, Segment)>;

/// All areas that curves in the plane z = 0 enclose and that no curve divides further, from small to large. Areas of
/// the same size, to 8 digits, come in the order of the curves around them.
///
/// - The curves come in any order and direction. They may cross, touch, end on each other and lie on each other. The
///   number that comes with a curve comes back with its pieces; curves may share a number.
/// - Points up to 0.00001 mm apart count as one. Where curves lie on each other, the first one counts.
/// - What is so thin that no circle more than 0.00001 mm wide fits inside is no area. Where a circle fits that is
///   0.00002 mm wide, there is one. Between the two it may depend on how close by other curves end.
/// - Loose ends and single lines inside an area enclose nothing and are left out.
/// - A curve that runs straight on past the end of another one stays one piece of the border. A whole circle comes back
///   as it was given, or the other way round. So does a closed ellipse or spline.
/// - Each piece of a border begins where the one before it ends, within 1e-9 mm. Where the given curves miss each other,
///   [`closed`](crate::closed) says what happens to their ends. Where three of them meet nearly in one point, a piece of
///   less than about 0.0001 mm can come between two others.
/// - A border never goes through a point twice. Holes that touch each other or the outer border have borders of their
///   own that meet there.
pub fn enclosed(curves: &[(u32, Segment)]) -> Result<Vec<Area>> {
    let sides = vec![[0; 2]; curves.len()];
    areas_in(curves, &sides, &[], "the curves of a sketch", |finder| finder.areas(&finder.net.rings()?, |_| true))
}

/// Looks for areas in the net that curves make. `sides` belong to the curves as they run. `joints` are ends that belong
/// together also when they lie further apart than `TOUCH`: twice the place of the curve in the list, plus 1 for its end.
/// `find` returns `None` when the net contradicts itself.
pub fn areas_in<T>(
    curves: &[(u32, Segment)],
    sides: &[Sides],
    joints: &[[u32; 2]],
    what: &str,
    find: impl Fn(&Finder) -> Option<T>,
) -> Result<T> {
    let level = curves.iter().map(|(_, segment)| level(segment, TOUCH)).collect::<Result<Vec<Segment>>>()?;
    let (mut flat, mut given) = (Vec::with_capacity(level.len()), Vec::with_capacity(level.len()));
    for (i, segment) in level.iter().enumerate() {
        Flat::all(segment, &mut flat);
        given.resize(flat.len(), i as u32);
    }
    // The same ends as those of the parts.
    let end = |end: u32| {
        let curve = end / 2;
        let is_low = end.is_multiple_of(2) == (curves[curve as usize].1.start < curves[curve as usize].1.end);
        let first = given.partition_point(|&i| i < curve + !is_low as u32) as u32;
        if is_low { 2 * first } else { 2 * first - 1 }
    };
    let joints: Vec<[u32; 2]> = joints.iter().map(|joint| joint.map(end)).collect();
    let sides: Vec<Sides> = given.iter().map(|&i| sides[i as usize]).collect();
    let mut touch = TOUCH;
    // Curves that run along each other in about this distance can make it impossible to say which lies where. Then it
    // is decided more finely.
    let mut fault = "";
    while touch > 1e-10 {
        match Net::new(&flat, &sides, &joints, touch) {
            Ok(net) => {
                let finder = Finder { curves, level: &level, given: &given, net: &net, goes_on: false };
                if let Some(found) = find(&finder) {
                    return Ok(found);
                }
                fault = "the areas between them contradict each other";
            }
            Err(what) => fault = what,
        }
        touch /= 10.0;
    }
    Err(Error::broken(format!("{what}: {fault}")))
}
