// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The last word: looks at the answer alone, not at how it was found.

use super::Arrangement;
use super::pack::{EPS, Problem, overlap};
use num::{Error, Result, Vec3};

/// Looks at every pair, every wall, every base and every matrix. A fault here is a fault of the search.
pub fn check(problem: &Problem, result: &Arrangement) -> Result<()> {
    let tolerance = 2.0 * EPS;
    let broken = |text: String| Err(Error::broken(format!("the packing is wrong: {text}")));
    let gap = [problem.inflate[0], problem.inflate[1], problem.inflate[2]];
    let parts = |v: Vec3| [v.x, v.y, v.z];
    for (number, piece) in result.placed.iter().enumerate() {
        let Some(filled) = result.containers.get(piece.container) else { return broken("no such container".into()) };
        let Some(bin) = problem.bins.iter().find(|b| b.kind == filled.kind) else { return broken("no kind".into()) };
        let (at, size) = (parts(piece.at), parts(piece.size));
        for axis in 0..3 {
            let room = bin.room[axis] - gap[axis] + problem.start[axis];
            if at[axis] < problem.start[axis] - tolerance || at[axis] + size[axis] > room + tolerance {
                return broken(format!("piece {number} leaves its container"));
            }
        }
        // The matrix takes the box at the origin exactly onto its place.
        let own = problem.items[piece.item].size;
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for corner in 0..8 {
            let c = std::array::from_fn::<f64, 3, _>(|a| if corner >> a & 1 == 1 { own[a] } else { 0.0 });
            let p = parts(piece.place.point(Vec3::new(c[0], c[1], c[2])));
            for axis in 0..3 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        if (0..3).any(|a| (low[a] - at[a]).abs() > tolerance || (high[a] - at[a] - size[a]).abs() > tolerance) {
            return broken(format!("the matrix of piece {number} goes elsewhere"));
        }
        let mut held = 0.0;
        for (other, one) in result.placed.iter().enumerate() {
            if other == number || one.container != piece.container {
                continue;
            }
            let (b, s) = (parts(one.at), parts(one.size));
            if !(0..3).any(|a| (b[a] - at[a] - size[a]).max(at[a] - b[a] - s[a]) >= gap[a] - tolerance) {
                return broken(format!("pieces {number} and {other} overlap or come too close"));
            }
            let shared = overlap(at[0], size[0], b[0], s[0]) * overlap(at[1], size[1], b[1], s[1]);
            if (b[2] + s[2] - at[2]).abs() <= tolerance && !problem.flat {
                held += shared;
                if problem.items[one.item].fragile && shared > tolerance {
                    return broken(format!("piece {number} stands on a fragile one"));
                }
            }
        }
        if problem.support > 0.0 && at[2] > tolerance && held < (problem.support - 1e-6) * size[0] * size[1] {
            return broken(format!("piece {number} rests on {held} mm2 only"));
        }
    }
    let mut names: Vec<(usize, u32)> = result.placed.iter().map(|p| (p.item, p.copy)).collect();
    names.extend(&result.left);
    names.sort_unstable();
    if names.windows(2).any(|pair| pair[0] == pair[1]) {
        return broken("a piece is there twice".into());
    }
    let total = result.placed.len() + result.left.len();
    if total != problem.total() {
        return broken("pieces are lost or doubled".into());
    }
    Ok(())
}
