// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The whole of a body: nothing wrong, taken apart, moved.

use crate::good::{all, back, back_near, count};
use crate::harm::{apart, shift};
use body::heal::Kind;
use num::Vec3;

#[test]
fn a_good_body_stays() {
    for (name, good) in all() {
        let healed = back(name, &good, &good, 0.01);
        assert!(healed.changes.iter().all(|c| c.finding.kind == Kind::Seam), "{name}: {:?}", healed.changes);
    }
}

#[test]
fn faces_that_share_nothing() {
    for (name, good) in all() {
        let healed = back(name, &apart(&good), &good, 0.01);
        assert!(count(&healed, Kind::Unsewn) > 0);
        assert!(healed.moved() < 1e-6, "{name}: {}", healed.moved());
    }
}

/// Every outline lies up to 0.05 mm beside its place, each to another side. The surfaces are right, so everything comes
/// back.
#[test]
fn outlines_beside_their_places() {
    for (name, good) in all() {
        let mut broken = apart(&good);
        for face in 0..broken.faces.len() {
            let turn = face as f64 * 2.4;
            shift(&mut broken, face, Vec3::new(turn.cos(), turn.sin(), (turn * 1.7).sin()) * 0.03);
        }
        back_near(name, &broken, &good, 0.2, 1e-7);
    }
}
