// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Offsets, middle lines and roofs.

use crate::{BAD, refused, square, untouched, v};
use num::Vec3;
use sketch::{Corners, Drawing, Ends, areas, medial_axis, offset, offset_areas, offset_both, offset_with};
use sketch::{outline_around, roof};

const ALL: &[u32] = &[0, 1, 2, 3];

#[test]
fn table() {
    let inside = v(3.0, 3.0, 0.0);
    let round = Corners::Round;
    for bad in BAD {
        let p = v(bad, 3.0, 0.0);
        untouched("distance", "offset", |d| offset(d, ALL, inside, bad));
        untouched("towards", "number", |d| offset(d, ALL, p, 1.0));
        untouched("distance with corners", "offset", |d| offset_with(d, ALL, inside, bad, round));
        untouched("one side", "offset", |d| offset_both(d, &[0, 1], inside, [bad, 1.0], round));
        untouched("towards, both", "number", |d| offset_both(d, &[0, 1], p, [1.0, 1.0], round));
        untouched("width", "wide", |d| outline_around(d, &[0, 1], inside, [bad, 1.0], round, Ends::Round));
        untouched("towards, around", "number", |d| outline_around(d, &[0, 1], p, [1.0, 1.0], round, Ends::Flat));
        refused("areas", offset_areas(&areas(&square()).unwrap(), bad, round), "offset");
        for part in 0..2 {
            let mut area = areas(&square()).unwrap().remove(0);
            if part == 0 {
                area.place.origin = v(bad, 0.0, 0.0);
            } else {
                area.place.x = v(bad, 0.0, 0.0);
            }
            refused("middle of an area somewhere", medial_axis(&area), "plane");
            refused("roof of an area somewhere", roof(&area), "plane");
            refused("offset of an area somewhere", offset_areas(&[area], 1.0, round), "plane");
        }
        let top = roof(&areas(&square()).unwrap()[0]).unwrap();
        refused("slope", top.solid(bad), "slope");
    }
    untouched("no distance", "offset", |d| offset(d, ALL, inside, 0.0));
    untouched("a side below 0", "offset", |d| offset_both(d, ALL, inside, [-1.0, 1.0], round));
    untouched("no width", "wide", |d| outline_around(d, ALL, inside, [0.0, 0.0], round, Ends::Flat));
    untouched("no curves", "hang together", |d| offset(d, &[], inside, 1.0));
    untouched("a curve twice", "twice", |d| offset(d, &[0, 0], inside, 1.0));
    untouched("no curve", "99", |d| offset(d, &[99], inside, 1.0));
    untouched("apart", "hang together", |d| offset(d, &[0, 2], inside, 1.0));
    untouched("on the curves", "", |d| offset(d, ALL, v(3.0, 0.0, 0.0), 1.0));
    assert!(offset_areas(&[], 1.0, round).unwrap().is_empty());
    let mut area = areas(&square()).unwrap().remove(0);
    area.borders.clear();
    refused("middle of nothing", medial_axis(&area), "border");
    refused("roof of nothing", roof(&area), "border");
    let top = roof(&areas(&square()).unwrap()[0]).unwrap();
    refused("flat roof", top.solid(0.0), "slope");
    refused("upright roof", top.solid(std::f64::consts::FRAC_PI_2), "slope");
    let _: (Drawing, Vec3) = (Drawing::default(), Vec3::ZERO);
}
