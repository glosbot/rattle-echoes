// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What other work on the kernel could not make thick. Each volume is compared with a formula.

use crate::inputs::*;
use crate::measured::{Folded, beside, from_areas, near, sides, steiner, thick};
use geom::SplineSurface;
use std::f64::consts::PI;

/// A whole spline surface: Steiner's formula, and the distance of each corner of a triangle.
fn spline(net: &SplineSurface, thickness: f64, symmetric: bool) {
    let (shapes, sheet) = whole(net);
    let sides = sides(thickness, symmetric);
    let made = thick(&shapes, &sheet, thickness, symmetric).expect("a thick sheet");
    near(made.volume, steiner(net, sides), 1e-6);
    let (far, _) = beside(&made, net, sides);
    assert!(far < 2e-6, "{far} mm outside of the wall");
}

/// Flat faces: the corners by the rule of `Folded`, and the volume between them.
fn folded((shapes, sheet): Sheet, thickness: f64, symmetric: bool) {
    let shape = Folded::new(&shapes, &sheet);
    let sides = sides(thickness, symmetric);
    let made = thick(&shapes, &sheet, thickness, symmetric).expect("a thick sheet");
    near(made.volume, shape.between(sides), 1e-9);
    for corner in sides.iter().flat_map(|side| shape.moved(*side)) {
        let off = made.body.mesh.points.iter().map(|p| (*p - corner).length()).fold(f64::INFINITY, f64::min);
        assert!(off < 1e-6, "no corner at {corner:?}, the next one is {off} mm away");
    }
}

/// The volume against a number, and against the areas of three copies.
fn other((shapes, sheet): Sheet, thickness: f64, symmetric: bool, volume: Option<f64>) {
    let made = thick(&shapes, &sheet, thickness, symmetric).expect("a thick sheet");
    if let Some(volume) = volume {
        near(made.volume, volume, 1e-6);
    }
    near(made.volume, from_areas(&shapes, &sheet, sides(thickness, symmetric)), 1e-6);
}

#[test]
fn a_shallow_bowl_in_three_sizes() {
    for size in [5.0, 10.0, 40.0] {
        spline(&bowl(size, size / 5.0), 1.0, false);
    }
}

#[test]
fn a_saddle_to_both_sides() {
    spline(&saddle(), 4.0, true);
}

#[test]
fn a_sail() {
    spline(&sail(), 1.1, true);
}

#[test]
fn a_bonnet_whichever_way_it_was_drawn() {
    spline(&bonnet(), 2.0, false);
    spline(&bonnet().reversed_u(), 2.0, false);
}

#[test]
fn the_deck_of_a_board() {
    spline(&deck(), -4.0, false);
}

#[test]
fn a_bottle_that_closes_in_one_direction() {
    spline(&bottle(), 1.2, false);
    spline(&bottle(), -1.2, false);
}

#[test]
fn a_corrugated_sheet() {
    spline(&corrugated(), 1.5, false);
}

#[test]
fn a_loft_of_arches() {
    spline(&arches(), -3.0, false);
    spline(&arches(), 6.0, false);
}

#[test]
fn a_roof_whose_ends_are_cut_at_a_slant() {
    for slant in [0.0, 5.0, -8.0] {
        for (thickness, symmetric) in [(2.0, false), (-2.0, false), (1.0, true)] {
            folded(roof(slant), thickness, symmetric);
        }
    }
}

#[test]
fn a_tray_with_leaning_walls() {
    folded(tray(), 2.0, false);
    folded(tray(), -2.0, false);
}

#[test]
fn a_football_with_openings() {
    folded(open_football(&[0]), 1.5, false);
    folded(open_football(&[0, 5, 20]), 1.5, false);
    folded(open_football(&[0, 5, 20]), -1.5, false);
}

#[test]
fn a_miura_fold_cut_across_its_cells() {
    for slant in [0.0, 0.3] {
        folded(miura(slant), 1.0, false);
    }
}

/// The tip of a cone at a corner of the border. In a plane through the axis the wall is a parallelogram between the
/// tips of both cones, which lie on the axis, and the two rims.
#[test]
fn a_sector_of_a_cone_with_its_tip() {
    for t in [1.2f64, -1.2] {
        let lean = PI / 3.0;
        // Radius and height of the four corners; the moved tip lies t / sin(half angle) beside the old one
        let normal = (lean.sin(), -lean.cos());
        let end = (36.0 * lean.cos(), 36.0 * lean.sin());
        let ring = [(0.0, 0.0), end, (end.0 + t * normal.0, end.1 + t * normal.1), (0.0, -t / lean.cos())];
        // Pappus: the first moment of the outline about the axis, times the angle
        let moment: f64 = (0..4)
            .map(|i| {
                let ((r, z), (s, y)) = (ring[i], ring[(i + 1) % 4]);
                (r * r + r * s + s * s) * (y - z) / 6.0
            })
            .sum();
        let (shapes, sheet) = sector();
        let made = thick(&shapes, &sheet, t, false).expect("a thick sheet");
        near(made.volume, moment.abs() * PI / 2.0, 1e-6);
    }
}

#[test]
fn a_zone_of_a_ball_that_went_on() {
    let (from, to) = (10f64.to_radians(), 48f64.to_radians() + 0.55);
    let volume = 2.0 * PI * (from.cos() - to.cos()) * (101f64.powi(3) - 99f64.powi(3)) / 3.0;
    other(shade(), 1.0, true, Some(volume));
}

#[test]
fn a_smooth_patch_in_an_oval_hole() {
    for length in [52.0, 60.0] {
        other(mirror(length), 1.0, false, None);
    }
}

#[test]
fn a_bent_pipe() {
    let length = 100.0 * PI / 2.0 + 2.0 * 130.0;
    for t in [2.0f64, 22.0] {
        let made = thick(&bend().0, &bend().1, t, false).expect("a thick pipe");
        near(made.volume, PI * ((24.0 + t).powi(2) - 24f64.powi(2)) * length, 1e-6);
    }
}

/// One flat face of a solid, its outline of lines and arcs.
#[test]
fn the_flat_lip_of_a_cover() {
    let rounded = |x: f64, y: f64, r: f64| 4.0 * x * y - (4.0 - PI) * r * r;
    let area = rounded(75.0, 37.0, 10.0) - rounded(72.5, 34.5, 7.5);
    other(lip(), 0.4, false, Some(area * 0.4));
}
