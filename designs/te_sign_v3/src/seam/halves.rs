// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The seam that a user chose, and the two halves that it leaves.

use super::cut::{Crossing, crossings, cut};
use super::search::{self, search};
use crate::artwork::{INCH, Size};
use crate::outline::outline;
use crate::plan::Plan;
use crate::plane::{Bounds, Line, Point, contains, distance, signed_area};
use cad::python::{hypot, round, text};
use cad::{Outside, Result, Stop};

/// The ways to lay the seam that a user can choose, see `seam`.
const MODES: [&str; 4] = ["custom", "jagged", "vertical", "horizontal"];

/// Plywood of 5 by 10 feet.
pub const SHEET: Size = Size { width: 60.0 * INCH, height: 120.0 * INCH };

/// The line on which every layer is cut.
#[derive(Clone, Debug, PartialEq)]
pub struct Seam {
    /// From corner to corner. Both ends lie outside of the sign.
    pub line: Vec<Point>,
    /// Where it comes into the sign and where it leaves it.
    pub crossings: (Point, Point),
    /// The nodes of the panel base that it goes over. There the base needs a splice. None for a straight seam.
    pub nodes: Vec<Point>,
    /// Half A, which has the lower left corner of the sign, and half B.
    pub halves: [Half; 2],
}

/// One half of the silhouette. Lengths in millimetres, rounded to 3 places.
#[derive(Clone, Debug, PartialEq)]
pub struct Half {
    /// Its corners.
    pub outline: Vec<Point>,
    /// The size of the box around it.
    pub size: Size,
    /// In square millimetres.
    pub area: f64,
    /// How much smaller than the sheet it is, at the side where that is less. Below 0 it does not fit upright.
    pub spare: f64,
    /// Whether it fits on the sheet, upright or lying.
    pub fits: bool,
}

impl Half {
    fn of(corners: &[Point]) -> Half {
        let bounds = Bounds::of(corners);
        let (width, height) = (bounds.width(), bounds.height());
        Half {
            outline: rounded(corners),
            size: Size { width: round(width, 3), height: round(height, 3) },
            area: round(signed_area(corners).abs(), 3),
            spare: round((SHEET.width - width).min(SHEET.height - height), 3),
            fits: fits(corners, 0.0),
        }
    }
}

/// Whether a piece fits on the sheet, upright or lying, when so much of the sheet is left over.
pub(super) fn fits(corners: &[Point], left_over: f64) -> bool {
    let bounds = Bounds::of(corners);
    let (short, long) = (SHEET.width - left_over + 1e-6, SHEET.height - left_over + 1e-6);
    let within = |a: f64, b: f64| a <= short && b <= long;
    within(bounds.width(), bounds.height()) || within(bounds.height(), bounds.width())
}

impl Seam {
    /// The seam for a choice of the user.
    pub fn of(outside: &dyn Outside, mode: &str, size: Size) -> Result<Seam> {
        if !MODES.contains(&mode) {
            let modes: Vec<String> = MODES.iter().map(|mode| format!("'{mode}'")).collect();
            return Err(Stop::value(format!(
                "te_sign_v3_seams.get_seam_polyline: unknown mode '{mode}'; expected one of ({})",
                modes.join(", ")
            )));
        }
        match mode {
            "custom" => custom(&Plan::read(outside)?, size),
            "jagged" => jagged(&Plan::read(outside)?, size),
            _ => straight(mode == "horizontal", size),
        }
    }

    fn new(line: Vec<Point>, crossings: (Point, Point), nodes: Vec<Point>, halves: [Vec<Point>; 2]) -> Seam {
        // A point is smaller than another one when it lies more to the left, or as far left and lower.
        let first = |half: &[Point]| {
            let corners = half.iter().map(|corner| (round(corner.0, 6), round(corner.1, 6)));
            corners.fold((f64::INFINITY, f64::INFINITY), |least, corner| if corner < least { corner } else { least })
        };
        let [one, other] = &halves;
        let halves = if first(one) <= first(other) { [one, other] } else { [other, one] };
        Seam { line, crossings, nodes, halves: halves.map(|half| Half::of(half)) }
    }
}

/// To 3 places, as the original hands polygons on.
fn rounded(corners: &[Point]) -> Vec<Point> {
    corners.iter().map(|corner| (round(corner.0, 3), round(corner.1, 3))).collect()
}

/// The way that was found through the panel base.
fn jagged(plan: &Plan, size: Size) -> Result<Seam> {
    let way = search(&plan.panel_base()?, size)?;
    let search::Way { line, nodes, ends, halves } = way;
    Ok(Seam::new(line, ends, nodes, halves.map(|half| rounded(&half))))
}

/// Straight through the middle.
fn straight(lies: bool, size: Size) -> Result<Seam> {
    /// How far the line goes on outside of the sign.
    const BEYOND: f64 = 10.0;
    let silhouette = outline(size);
    let Bounds { low, high } = Bounds::of(&silhouette);
    let (from, to) = if lies {
        let y = (low.1 + high.1) / 2.0;
        ((low.0 - BEYOND, y), (high.0 + BEYOND, y))
    } else {
        let x = (low.0 + high.0) / 2.0;
        ((x, high.1 + BEYOND), (x, low.1 - BEYOND))
    };
    let found = crossings((from, to), &silhouette);
    let [one, other] = found.as_slice() else {
        return Err(Stop::value(format!(
            "te_sign_v3_seams: straight seam crosses the outline {} time(s), expected exactly 2 (use the jagged polyline split \
             for a >2-crossing silhouette)",
            found.len()
        )));
    };
    let halves = cut(&silhouette, *one, *other, &[]);
    let is_first = distance(from, one.at) <= distance(from, other.at);
    let ends = if is_first { (one.at, other.at) } else { (other.at, one.at) };
    Ok(Seam::new(vec![from, to], ends, Vec::new(), halves))
}

/// Over the nodes that were chosen by hand.
fn custom(plan: &Plan, size: Size) -> Result<Seam> {
    let refused = |why: String| Stop::value(format!("te_sign_v3_seams: custom seam {why}"));
    // The nodes were chosen on a sign of the size that the plan has.
    let (nodes, drawn) = (plan.seam()?, plan.size()?);
    let (across, up) = (size.width / drawn.width, size.height / drawn.height);
    let nodes: Vec<Point> = nodes.into_iter().map(|(x, y)| (x * across, y * up)).collect();

    let silhouette = outline(size);
    let mut line = nodes.clone();
    let last = nodes.len() - 1;
    // The ends that were chosen lie outside already. One that does not is moved on until it does.
    if contains(&silhouette, nodes[0]) {
        line.insert(0, beyond((nodes[1], nodes[0]), &silhouette, size)?);
    }
    if contains(&silhouette, nodes[last]) {
        line.push(beyond((nodes[last - 1], nodes[last]), &silhouette, size)?);
    }

    let (entry, exit) = ends(&line, &silhouette)?;
    let within: Vec<Point> = line.iter().filter(|point| contains(&silhouette, **point)).copied().collect();
    let halves = cut(&silhouette, entry, exit, &within);
    let [corners, more] = [halves[0].len(), halves[1].len()];
    if corners < 3 || more < 3 {
        return Err(refused(format!("split is degenerate (halves have {corners} / {more} vertices)")));
    }
    let [a, b] = halves.each_ref().map(|half| signed_area(half).abs());
    if a <= 1e-6 || b <= 1e-6 {
        return Err(refused(format!("split produced an empty half (areas {a:.3} / {b:.3} mm^2)")));
    }
    let (sum, whole) = (a + b, signed_area(&silhouette).abs());
    if (sum - whole).abs() > (1e-4 * whole).max(1.0) {
        return Err(refused(format!("halves do not partition the outline (A+B={sum:.3} vs outline {whole:.3} mm^2)")));
    }
    Ok(Seam::new(line, (entry.at, exit.at), nodes, halves.map(|half| rounded(&half))))
}

/// Where the first piece of a line comes into the silhouette, and where the last one leaves it.
pub(super) fn ends(line: &[Point], silhouette: &[Point]) -> Result<(Crossing, Crossing)> {
    let last = line.len() - 1;
    let first_crossing = |piece: Line| crossings(piece, silhouette).first().copied();
    first_crossing((line[0], line[1]))
        .zip(first_crossing((line[last], line[last - 1])))
        .ok_or_else(|| Stop::value("split_polygon_by_polyline: path does not cross the outline at both ends"))
}

/// A point so far behind the end of a line that it lies outside of the sign.
fn beyond(line: Line, silhouette: &[Point], size: Size) -> Result<Point> {
    let refused = |why: String| Err(Stop::value(format!("te_sign_v3_seams: custom seam {why}")));
    let (from, end) = line;
    let length = distance(from, end);
    if length <= 1e-9 {
        return refused("has a zero-length end segment; cannot extend it across the outline".to_string());
    }
    let reach = hypot(size.width, size.height) + 100.0;
    let far = (end.0 + (end.0 - from.0) / length * reach, end.1 + (end.1 - from.1) / length * reach);
    if contains(silhouette, far) {
        let (x, y) = (text(far.0), text(far.1));
        return refused(format!(
            "end extension did not clear the outline (ext=({x}, {y})); end segment direction is degenerate for this \
             silhouette"
        ));
    }
    Ok(far)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::File;

    const PLAN: File = File(
        r#"{"design": "te_sign", "gt": {"width_mm": 1972.6272776144997, "height_mm": 2509.520076},
        "seam": {"nodes_mm": [[627.7, 674.5], [1039.7, 1217.6], [1141.9, 1614.6], [1257.1, 1756.7], [1314.8, 1840.4],
        [1422.4, 2035.5]]},
        "panel_base": ["S02", "S27", "S31", "S32", "S40", "S42", "S43", "S44", "S46", "S48", "S53", "S55", "S63", "S65",
        "S70", "S71"]}"#,
    );

    const DRAWN: Size = Size { width: 1972.6272776144997, height: 2509.520076 };
    const MEASURED: Size = Size { width: 2076.45, height: 2641.6 };

    fn near(a: Point, b: Point) -> bool {
        distance(a, b) < 1e-9
    }

    /// Corners, first corner, width, height, area and spare of a half.
    type Shape = (usize, Point, f64, f64, f64, f64);

    fn shape(half: &Half) -> Shape {
        (half.outline.len(), half.outline[0], half.size.width, half.size.height, half.area, half.spare)
    }

    // All numbers here are those of the original for the same choice.

    #[test]
    fn a_custom_seam_goes_over_the_chosen_nodes() {
        let seam = Seam::of(&PLAN, "custom", DRAWN).expect("the seam of the sign");
        assert_eq!((seam.line.len(), seam.nodes.len(), seam.line[1]), (6, 6, (1039.7, 1217.6)));
        assert!(near(seam.crossings.0, (627.7100579499526, 674.5132584286874)));
        assert!(near(seam.crossings.1, (1421.8559093501403, 2034.513456451788)));
        let a = (28, (1421.856, 2034.513), 1421.856, 1835.007, 1183453.032, 102.144);
        let b = (16, (627.71, 674.513), 1344.917, 2063.383, 1061059.926, 179.083);
        assert_eq!(seam.halves.each_ref().map(shape), [a, b]);

        // On a larger sign the nodes move with it.
        let larger = Seam::of(&PLAN, "custom", MEASURED).expect("the same seam");
        assert!(near(larger.line[1], (1094.421176011893, 1281.684171710926)));
        assert_eq!(larger.halves[0].area, 1311305.74);
    }

    #[test]
    fn a_jagged_seam_goes_over_the_fewest_nodes() {
        let seam = Seam::of(&PLAN, "jagged", DRAWN).expect("there is a way");
        let line = [
            (1255.531538426345, 2240.364046564138),
            (1255.531538426345, 1762.9668669378218),
            (1141.9010220052496, 1614.5906944),
            (1039.1239657959643, 1218.0155805546276),
            (1039.1239657959643, 181.7774876137501),
        ];
        assert!(seam.line.len() == 5 && seam.line.iter().zip(line).all(|(a, b)| near(*a, b)), "{:?}", seam.line);
        assert_eq!(seam.nodes, seam.line[1..4]);
        assert!(near(seam.crossings.1, (1039.1239657959643, 182.7774876137501)));
        let a = (26, (1255.532, 2239.364), 1255.532, 2509.52, 1396174.512, 268.468);
        let b = (16, (1039.124, 182.777), 933.503, 2064.502, 848338.451, 590.497);
        assert_eq!(seam.halves.each_ref().map(shape), [a, b]);
    }

    #[test]
    fn a_straight_seam_goes_through_the_middle() {
        let upright = Seam::of(&PLAN, "vertical", MEASURED).expect("it crosses the sign twice");
        assert!(near(upright.line[0], (1038.225, 2651.6)) && near(upright.line[1], (1038.225, -10.0)));
        let a = (21, (1038.225, 2359.954), 1038.225, 2641.6, 1267998.796, 406.4);
        let b = (15, (1038.225, 94.922), 1038.225, 2270.635, 1218996.84, 485.775);
        assert_eq!(upright.halves.each_ref().map(shape), [a, b]);

        // The upper half has the corner that lies most to the left, so it is half A. It fits only when it lies.
        let level = Seam::of(&PLAN, "horizontal", MEASURED).expect("it crosses the sign twice");
        assert!(near(level.crossings.0, (354.49781897467267, 1320.8)) && level.nodes.is_empty());
        let a = (25, (1781.21, 1320.8), 2076.45, 1320.8, 1605284.05, -552.45);
        let b = (11, (354.498, 1320.8), 1426.712, 1320.8, 881711.585, 97.288);
        assert_eq!(level.halves.each_ref().map(shape), [a, b]);
        assert!(level.halves.iter().all(|half| half.fits));
    }

    #[test]
    fn what_cannot_be_a_seam_is_refused() {
        let text = |mode, size| Seam::of(&PLAN, mode, size).expect_err("no seam").text;
        assert_eq!(
            text("curved", DRAWN),
            "te_sign_v3_seams.get_seam_polyline: unknown mode 'curved'; expected one of ('custom', 'jagged', 'vertical', \
             'horizontal')"
        );
        // A sign that is narrower than the band has no node in it.
        assert_eq!(
            text("jagged", Size { width: 500.0, height: 900.0 }),
            "te_sign_v3_seams: no legal top->bottom node path found in the fit band x in [552.45, 1524.0] mm (no strip-free \
             hop chain)"
        );
    }
}
