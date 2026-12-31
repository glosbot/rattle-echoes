// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The last look at a wall: is it as thick as asked everywhere?

use super::cross::{Crossing, crossing};
use super::skin::{Exact, Skin, apart};
use super::{Moved, at, missing};
use body::Shapes;
use body::measure::{Gap, Place, Tree};
use geom::DISTANCE;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;

/// How much too thin a wall may be at the places that are measured on the exact surfaces, in millimetres. Curved edges
/// and spline surfaces are followed within a hundredth of it.
const LIMIT: f64 = 1e-5;
/// The most places that are measured from each side.
const PLACES: usize = 2000;

/// Looks whether two skins keep their distance: `asked` has the thickness of the wall behind each old face, 0 where
/// there is none. Between all facets the distance must not be smaller than that by more than the facets lie beside
/// their surfaces; at up to 2000 places on each skin, corners and middles of facets, it is measured on the exact
/// surfaces. No skin may touch itself.
///
/// Where faces ask for walls of different thickness, the thinner one counts between them. A wall ends at the rim of an
/// opening: what is nearer to each other across a rim has no wall between it.
pub(crate) fn check(shapes: &Shapes, skins: [&Moved; 2], asked: &[f64], name: &impl Fn(usize) -> String) -> Result<()> {
    for skin in skins {
        touches_itself(skin, name)?;
    }
    let mut steps: Vec<f64> = asked.iter().copied().filter(|asked| *asked > 0.0).collect();
    steps.sort_unstable_by(f64::total_cmp);
    steps.dedup();
    let exact = skins.map(|skin| Exact::new(shapes, &skin.body));
    // The room inside ends in the openings, and the rims lie there
    let rim = Skin::new(skins[1], |face| asked[face] == 0.0)?;
    let rim: &[Tree] = rim.as_ref().map_or(&[], |rim| &rim.trees);
    for least in steps {
        let [one, two] = skins.map(|skin| Skin::new(skin, |face| asked[face] >= least));
        let nothing = || Error::broken("a wall without a face");
        let (one, two) = (one?.ok_or_else(nothing)?, two?.ok_or_else(nothing)?);
        let short = |faces: [usize; 2], gap: f64, near: Vec3| {
            let [a, b] = faces.map(name);
            let gap = (gap * 1e5).round() / 1e5;
            missing(&format!("a wall of {least} mm behind {a} and {b}, which leave only {gap} mm near {}", at(near)))
        };
        // The exact place behind a facet; the facets lead beside it now and then, which counts when it seems too near
        let behind = |exact: &Exact, skin: &Skin, (near, triangle): (Vec3, u32), from: Vec3| {
            let place = exact.nearest(triangle, near, from);
            if (place - from).length() < least - LIMIT {
                return exact.nearest_beside(skin, (place, triangle), from);
            }
            (place, triangle)
        };
        // What the facets say counts when the exact faces say it too: those of a ring can lie more than `DISTANCE` beside it
        let thin = |gap: &Gap| {
            let [(_, a), (_, b)] = [one.nearest(gap.points[0]), two.nearest(gap.points[1])];
            let start = exact[0].nearest(a, gap.points[0], gap.points[0]);
            let (end, _) = behind(&exact[1], &two, (gap.points[1], b), start);
            (end - start).length() < least - LIMIT && !crosses(rim, gap.points[0], gap.points[1])
        };
        if let Some(gap) = nearest_facets([&one, &two], rim, &thin, least)? {
            let [a, b] = [(&one, gap.points[0]), (&two, gap.points[1])].map(|(skin, p)| skin.face(skin.nearest(p).1));
            return Err(short([a, b], gap.distance, gap.points[0]));
        }
        for (from, to, own, other) in [(&one, &two, &exact[0], &exact[1]), (&two, &one, &exact[1], &exact[0])] {
            for triangle in from.triangles.iter().step_by(4 * from.triangles.len() / PLACES + 1) {
                for place in own.places(*triangle) {
                    let (nearest, there) = behind(other, to, to.nearest(place), place);
                    let distance = (nearest - place).length();
                    if distance < least - LIMIT && !crosses(rim, place, nearest) {
                        return Err(short([from.face(*triangle), to.face(there)], distance, place));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Does the straight way between two places lead through the rim of an opening, or end there?
fn crosses(rim: &[Tree], from: Vec3, to: Vec3) -> bool {
    let ends = [from, to];
    let way = Tree::line(if (to - from).length() > 0.0 { &ends } else { &ends[..1] });
    way.is_some_and(|way| rim.iter().any(|rim| rim.gap(&way).distance <= 2.0 * DISTANCE))
}

/// The nearest facets of two skins when these are nearer to each other than a wall allows. `thin` tells whether what the
/// facets say is true.
fn nearest_facets(
    [one, two]: [&Skin; 2],
    rim: &[Tree],
    thin: &dyn Fn(&Gap) -> bool,
    least: f64,
) -> Result<Option<Gap>> {
    let limit = least - 2.0 * DISTANCE - LIMIT;
    let smallest = |trees: &[Tree]| {
        let all = trees.iter().flat_map(|a| two.trees.iter().filter_map(move |b| a.gap_within(b, limit)));
        all.min_by(|a, b| a.distance.total_cmp(&b.distance))
    };
    let Some(gap) = smallest(&one.trees) else { return Ok(None) };
    if thin(&gap) {
        return Ok(Some(gap));
    }
    // Something is near across a rim, or only the facets are. What lies beside a rim is asked piece by piece, the rest at
    // once, and one by one when the facets there are not to be trusted
    let mut open: Vec<(u32, [Vec3; 3])> = one.facets().collect();
    // From the nearest place of a piece the distance d grows to no more than d + x² / 2d until x mm beside it. Pieces are
    // no longer than half of that, and of those on one face with their middles in one cell of a grid that is as fine the
    // first one speaks for all: many needles can lie side by side. So their middles tell within `DISTANCE` whether a
    // wall is too thin
    let beside = (2.0 * least * DISTANCE).sqrt();
    let (small, cell) = (0.5 * beside, 0.4 * beside);
    let mut seen = BTreeSet::new();
    let mut rest = Vec::new();
    while let Some((face, facet)) = open.pop() {
        let [a, b, c] = facet;
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        if (b - a).cross(c - a).length() < 1e-12 * long * long || long == 0.0 {
            continue;
        }
        let middle = (a + b + c) / 3.0;
        // No corner is farther away from the middle than the longest side
        let near = |tree: &Tree| tree.nearest_within(middle, least + long).is_some();
        if long > small {
            // Most of a larger piece is somewhere else; asking each of the smallest ones as well would take longer
            if long > 4.0 * small || long <= 2.0 * small {
                if !rim.iter().any(near) {
                    rest.push(facet);
                    continue;
                }
                if !two.trees.iter().any(near) {
                    continue;
                }
            }
            // Across the longest side, so that the pieces do not become needles
            let k = [(b - a).length(), (c - b).length(), (a - c).length()].iter().position(|side| *side == long);
            let k = k.unwrap_or(0);
            let [a, b, c] = [facet[k], facet[(k + 1) % 3], facet[(k + 2) % 3]];
            let middle = (a + b) / 2.0;
            open.extend([(face, [a, middle, c]), (face, [middle, b, c])]);
            continue;
        }
        if !seen.insert((face, [middle.x, middle.y, middle.z].map(|x| (x / cell).floor() as i64))) {
            continue;
        }
        let (there, _) = two.nearest(middle);
        if (there - middle).length() < limit + DISTANCE
            && !crosses(rim, middle, there)
            && let Some(gap) = smallest(&[apart(&[facet])?]).filter(thin)
        {
            return Ok(Some(gap));
        }
    }
    if rest.is_empty() {
        return Ok(None);
    }
    match smallest(&[apart(&rest)?]) {
        Some(gap) if thin(&gap) => return Ok(Some(gap)),
        Some(_) => {}
        None => return Ok(None),
    }
    for facet in rest {
        if let Some(gap) = smallest(&[apart(&[facet])?]).filter(thin) {
            return Ok(Some(gap));
        }
    }
    Ok(None)
}

/// Refuses a body parts of whose skin lie on each other or have passed each other.
fn touches_itself(skin: &Moved, name: &impl Fn(usize) -> String) -> Result<()> {
    let mesh = &skin.body.mesh;
    if let Some(Crossing { triangles, place }) = crossing(mesh) {
        let [a, b] = triangles.map(|triangle| name(skin.faces[triangle as usize] as usize));
        return Err(missing(&format!(
            "a wall behind which {a} runs into {b} of the same skin, 0 mm apart near {}",
            at(place)
        )));
    }
    touches(skin, name)
}

/// Refuses a body parts of whose skin lie on each other: just below a facet there has to be material, and just above it
/// none.
pub(super) fn touches(skin: &Moved, name: &dyn Fn(usize) -> String) -> Result<()> {
    let mesh = &skin.body.mesh;
    let tree = Tree::new(mesh)?;
    // A surface body has no inside: there every face is asked for itself
    let mut faces = Vec::new();
    if !skin.body.solid {
        let last = skin.faces.iter().copied().max().unwrap_or(0) as usize;
        for number in 0..=last {
            let own = Skin::new(skin, |face| face == number)?;
            faces.extend(own.map(|own| (number, own.trees)));
        }
    }
    for (number, corners) in mesh.triangles.iter().enumerate().step_by(mesh.triangles.len() / PLACES + 1) {
        let [a, b, c] = corners.map(|corner| mesh.points[corner as usize]);
        let across = (b - a).cross(c - a);
        let long = (b - a).length().max((c - b).length()).max((a - c).length());
        // Beside a needle the next facet can be nearer than that
        let Some(normal) = across.unit().filter(|_| across.length() > FLAT * long) else { continue };
        let middle = (a + b + c) / 3.0;
        let own = skin.faces[number] as usize;
        let near = |tree: &Tree| tree.nearest_within(middle, LIMIT).is_some();
        let on_another = faces.iter().any(|(face, trees)| *face != own && trees.iter().any(near));
        let is = |way: f64| tree.place(middle + normal * way, 0.0);
        let wrong = |way: f64| is(-way) == Some(Place::Outside) || is(way) == Some(Place::Inside);
        // A tiny facet beside an edge can be folded over; two steps of the facets farther on that is over
        if on_another || wrong(LIMIT) && wrong(2.0 * DISTANCE) {
            let name = name(own);
            return Err(missing(&format!(
                "a wall behind which {name} runs into another face of the same skin, 0 mm apart near {}",
                at(middle)
            )));
        }
    }
    Ok(())
}

/// Triangles that are lower than this, in millimetres, are needles. Three neighbours on a round border make one that can
/// lie in the plane of the border instead of on the face.
const FLAT: f64 = 2.0 * DISTANCE;

/// Two skins that no input makes: earlier checks refuse every shape that is known to bring them so close.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Extrude, cuboid, extrude};
    use body::{Body, topology};
    use geom::{Curve, Frame, Segment};

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn told(shapes: &Shapes, [one, two]: [&Body; 2]) -> Option<String> {
        let skins = [one, two].map(|body| Moved::not(body, &topology(shapes, body).unwrap()));
        check(shapes, [&skins[0], &skins[1]], &[2.0; 6], &|face| format!("face {face}")).err().map(|error| error.text)
    }

    #[test]
    fn a_floor_that_is_a_hair_too_thin() {
        // A box around one that is 2 mm smaller on all sides, but lies lower
        for (lower, fits) in [(0.0, true), (1e-5 - 1e-7, true), (1e-5 + 1e-7, false), (0.1, false)] {
            let mut shapes = Shapes::default();
            let outer = cuboid(&mut shapes, &Frame::WORLD, v(40.0, 30.0, 20.0)).unwrap();
            let place = Frame { origin: v(0.0, 0.0, -lower), ..Frame::WORLD };
            let inner = cuboid(&mut shapes, &place, v(36.0, 26.0, 16.0)).unwrap();
            let text = told(&shapes, [&outer, &inner]);
            assert_eq!(text.is_none(), fits, "{lower}: {text:?}");
        }
    }

    #[test]
    fn two_ridges_that_cross_far_from_every_corner() {
        // One along x, looking up, and one along y above it, looking down. They are nearest at (13, 0)
        let ridge = |shapes: &mut Shapes, place: Frame, start: f64, end: f64| {
            let corners = [v(-10.0, -10.0, 0.0), v(10.0, -10.0, 0.0), v(0.0, 0.0, 0.0)];
            let side = |i: usize| {
                let (a, b) = (corners[i], corners[(i + 1) % 3]);
                let length = (b - a).length();
                let curve = Curve::Line { origin: a, direction: (b - a) / length };
                (i as u32, Segment { curve, start: 0.0, end: length })
            };
            let borders = [(0..3).map(side).collect()];
            extrude(shapes, &Extrude { place, borders: &borders, start, end, taper: [0.0; 2], solid: true }).unwrap()
        };
        for (gap, fits) in [(2.1, true), (2.0, true), (1.9, false), (0.5, false)] {
            let mut shapes = Shapes::default();
            let below = Frame { origin: Vec3::ZERO, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
            let below = ridge(&mut shapes, below, 0.0, 40.0);
            let above = Frame { origin: v(13.0, 0.0, gap), x: Vec3::X, y: -Vec3::Z, z: Vec3::Y };
            let above = ridge(&mut shapes, above, -15.0, 40.0);
            let text = told(&shapes, [&below, &above]);
            assert_eq!(text.is_none(), fits, "{gap}: {text:?}");
            assert!(fits || text.is_some_and(|text| text.contains(&format!("leave only {gap} mm near (13, 0"))));
        }
    }
}
