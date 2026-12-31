// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Places on a ball that lie well away from the borders of a face, for a face that covers almost all of it.

use num::Vec3;

/// So many points of a border are tried.
const TRIED: usize = 48;
/// The shortest steps aside from a border are a five hundredth of the radius, the longest the radius itself.
const STEPS: i32 = 36;
/// So many places are given back at most.
const BEST: usize = 24;

/// Directions from the middle of a ball to places in the narrow gaps beside closed borders. Each border is a row of points
/// around the middle. The places on one side of the borders and those on the other take turns, the farthest from all
/// borders first.
pub fn away_from(borders: &[Vec<Vec3>]) -> Vec<Vec3> {
    let borders: Vec<Vec<Vec3>> =
        borders.iter().map(|border| border.iter().filter_map(|p| p.unit()).collect()).collect();
    let near = |way: Vec3| {
        let points = borders.iter().flatten();
        points.map(|p| (*p - way).length()).fold(f64::INFINITY, f64::min)
    };
    let mut found: [Vec<(f64, Vec3)>; 2] = [Vec::new(), Vec::new()];
    for border in borders.iter().filter(|border| border.len() > 2) {
        let count = border.len();
        for i in (0..count).step_by(count.div_ceil(TRIED)) {
            let (p, next) = (border[i], border[(i + 1) % count]);
            let middle = (p + next) / 2.0;
            let Some(aside) = middle.cross(next - p).unit() else { continue };
            for (found, side) in found.iter_mut().zip([aside, -aside]) {
                let mut best: Option<(f64, Vec3)> = None;
                // From short steps to long ones, until the border on the other side of the gap comes near
                for step in (0..STEPS).rev() {
                    let Some(way) = (middle + side * (-6.2 * f64::from(step) / f64::from(STEPS)).exp()).unit() else {
                        continue;
                    };
                    let far = near(way);
                    if best.is_some_and(|(best, _)| far < best) {
                        break;
                    }
                    best = Some((far, way));
                }
                found.extend(best);
            }
        }
    }
    for side in &mut found {
        side.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let [left, right] = found;
    (0..BEST / 2).flat_map(|i| [left.get(i), right.get(i)]).flatten().map(|(_, way)| *way).collect()
}
