// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::sheet::*;
use drawing::notes::*;
use drawing::{Ink, Pen, arc, line};
use num::{Fault, Vec2};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn plain() -> Label {
    Label::default()
}

fn horizontal(a: Vec2, b: Vec2, through: Vec2) -> Ink {
    linear(a, b, Direction::Horizontal, through, &plain(), &Style::default()).unwrap()
}

#[track_caller]
fn argument<T: std::fmt::Debug>(result: num::Result<T>) {
    assert_eq!(result.unwrap_err().fault, Fault::Argument);
}

#[test]
fn linear_dimension_between_two_points() {
    let ink = horizontal(v(0.0, 0.0), v(40.0, 0.0), v(20.0, 10.0));
    assert_eq!(texts(&ink), ["40"]);
    // Extension lines from 1 mm over the point to 2 mm over the dimension line
    assert!(has_line(&ink, v(0.0, 1.0), v(0.0, 12.0), Pen::Thin));
    assert!(has_line(&ink, v(40.0, 1.0), v(40.0, 12.0), Pen::Thin));
    assert!(has_line(&ink, v(0.0, 10.0), v(40.0, 10.0), Pen::Thin));
    let mut heads = arrows(&ink);
    heads.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    assert!(near(heads[0].0, v(0.0, 10.0)) && near(heads[0].1, v(-1.0, 0.0)));
    assert!(near(heads[1].0, v(40.0, 10.0)) && near(heads[1].1, v(1.0, 0.0)));
    // The number stands above the middle of the line, 1 mm over it
    let number = word(&ink, "40");
    assert!((number.at.y - 11.0).abs() < 1e-9 && number.angle.abs() < 1e-12);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn a_dimension_below_the_part_reaches_down() {
    let ink = horizontal(v(0.0, 5.0), v(30.0, 8.0), v(0.0, -5.0));
    assert!(has_line(&ink, v(0.0, 4.0), v(0.0, -7.0), Pen::Thin));
    assert!(has_line(&ink, v(30.0, 7.0), v(30.0, -7.0), Pen::Thin));
    assert_eq!(texts(&ink), ["30"]);
}

#[test]
fn vertical_words_are_read_from_the_right() {
    let ink =
        linear(v(0.0, 0.0), v(0.0, 25.0), Direction::Vertical, v(-10.0, 0.0), &plain(), &Style::default()).unwrap();
    let number = word(&ink, "25");
    assert!((number.angle - FRAC_PI_2).abs() < 1e-9);
    // Above the line for a reader from the right is to its left
    assert!(number.at.x < -10.5);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn an_aligned_dimension_measures_the_slant() {
    let ink =
        linear(v(0.0, 0.0), v(30.0, 40.0), Direction::Aligned, v(-8.0, 6.0), &plain(), &Style::default()).unwrap();
    assert_eq!(texts(&ink), ["50"]);
    // atan(40/30)
    assert!((word(&ink, "50").angle - (4f64 / 3.0).atan()).abs() < 1e-9);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn a_direction_of_its_own() {
    // The line from (0,0) to (10,0) seen along 60 degrees is 5 long
    let way = Direction::Angle(PI / 3.0);
    let ink = linear(v(0.0, 0.0), v(10.0, 0.0), way, v(0.0, 20.0), &plain(), &Style::default()).unwrap();
    assert_eq!(texts(&ink), ["5"]);
}

#[test]
fn the_scale_of_a_view_gives_the_size_of_the_part() {
    let style = Style::default().scaled(2.0);
    let ink = linear(v(0.0, 0.0), v(40.0, 0.0), Direction::Horizontal, v(0.0, 9.0), &plain(), &style).unwrap();
    assert_eq!(texts(&ink), ["20"]);
    let small = Style::default().scaled(0.1);
    let ink = linear(v(0.0, 0.0), v(40.0, 0.0), Direction::Horizontal, v(0.0, 9.0), &plain(), &small).unwrap();
    assert_eq!(texts(&ink), ["400"]);
}

#[test]
fn no_room_for_words_and_arrows() {
    // 3 mm: neither the two arrows of 3.5 nor the number (2.45 wide, with 1 of room) fit
    let ink = horizontal(v(0.0, 0.0), v(3.0, 0.0), v(0.0, 10.0));
    let heads = arrows(&ink);
    // Outside, pointing inwards
    assert!(heads.iter().any(|h| near(h.0, v(0.0, 10.0)) && near(h.1, v(1.0, 0.0))));
    assert!(heads.iter().any(|h| near(h.0, v(3.0, 10.0)) && near(h.1, v(-1.0, 0.0))));
    // The line goes 7 past both ends, and the number stands beyond the right one
    assert!(word(&ink, "3").at.x > 6.0);
    assert!(has_line(&ink, v(-7.0, 10.0), v(10.0, 10.0), Pen::Thin));
    assert_eq!(crossed(&ink), None);
}

#[test]
fn words_move_out_while_arrows_stay_inside() {
    // 10 mm holds two arrows, not the words "10 ±0.05" (8 signs of 2.45 mm)
    let label = Label { tolerance: Tolerance::Symmetric(0.05), ..plain() };
    let ink = linear(v(0.0, 0.0), v(10.0, 0.0), Direction::Horizontal, v(0.0, 8.0), &label, &Style::default()).unwrap();
    assert!(word(&ink, "10 ±0.05").at.x >= 10.0);
    assert!(arrows(&ink).iter().any(|h| near(h.0, v(10.0, 8.0)) && near(h.1, v(1.0, 0.0))));
    assert_eq!(crossed(&ink), None);
}

#[test]
fn tiny_huge_and_far_away() {
    let tiny = horizontal(v(0.0, 0.0), v(0.001, 0.0), v(0.0, 5.0));
    assert_eq!(texts(&tiny), ["0"]);
    let style = Style { decimals: 3, ..Style::default() };
    let tiny = linear(v(0.0, 0.0), v(0.001, 0.0), Direction::Horizontal, v(0.0, 5.0), &plain(), &style).unwrap();
    assert_eq!(texts(&tiny), ["0.001"]);
    assert_eq!(texts(&horizontal(v(0.0, 0.0), v(1e6, 0.0), v(0.0, 5.0))), ["1000000"]);
    let far = horizontal(v(1e8, 1e8), v(1e8 + 12.5, 1e8), v(1e8, 1e8 + 9.0));
    assert_eq!(texts(&far), ["12.5"]);
}

#[test]
fn wrong_input_of_a_linear_dimension() {
    let style = Style::default();
    let at = v(0.0, 9.0);
    // Equal points, no distance in the direction, numbers that are none, a style that cannot be drawn
    argument(linear(v(1.0, 1.0), v(1.0, 1.0), Direction::Aligned, at, &plain(), &style));
    argument(linear(v(0.0, 0.0), v(0.0, 5.0), Direction::Horizontal, at, &plain(), &style));
    argument(linear(v(f64::NAN, 0.0), v(1.0, 0.0), Direction::Horizontal, at, &plain(), &style));
    argument(linear(v(0.0, 0.0), v(2e9, 0.0), Direction::Horizontal, at, &plain(), &style));
    argument(linear(v(0.0, 0.0), v(1.0, 0.0), Direction::Angle(f64::INFINITY), at, &plain(), &style));
    let bad = Style { height: 0.0, ..style };
    argument(linear(v(0.0, 0.0), v(1.0, 0.0), Direction::Horizontal, at, &plain(), &bad));
    argument(linear(v(0.0, 0.0), v(1.0, 0.0), Direction::Horizontal, at, &plain(), &style.scaled(-1.0)));
}

#[test]
fn chain_of_three_on_one_line() {
    let points = [v(0.0, 0.0), v(20.0, 5.0), v(35.0, 0.0), v(70.0, 2.0)];
    let ink = chain(&points, Direction::Horizontal, v(0.0, 12.0), &plain(), &Style::default()).unwrap();
    assert_eq!(texts(&ink), ["20", "15", "35"]);
    assert_eq!(arrows(&ink).len(), 6);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn a_chain_with_short_steps_uses_dots_and_raises_words() {
    let points = [v(0.0, 0.0), v(30.0, 0.0), v(33.0, 0.0), v(36.0, 0.0), v(60.0, 0.0)];
    let ink = chain(&points, Direction::Horizontal, v(0.0, 10.0), &plain(), &Style::default()).unwrap();
    assert_eq!(texts(&ink), ["30", "3", "3", "24"]);
    // Dots at the three inner ends of the short steps: fills of one arc
    assert!(ink.fills.iter().filter(|f| f.borders[0].len() == 1).count() >= 4);
    // The two words of 3 mm are 3 mm apart, narrower than the words and their room: the second stands higher
    let threes: Vec<f64> = ink.words.iter().filter(|w| w.text == "3").map(|w| w.at.y).collect();
    assert!(threes[1] > threes[0] + 3.5);
    assert_eq!(crossed(&ink), None);
}

#[test]
fn a_chain_sorts_its_points_and_refuses_doubles() {
    let style = Style::default();
    let back = [v(50.0, 0.0), v(0.0, 0.0), v(20.0, 0.0)];
    let ink = chain(&back, Direction::Horizontal, v(0.0, 9.0), &plain(), &style).unwrap();
    assert_eq!(texts(&ink), ["20", "30"]);
    argument(chain(&[v(0.0, 0.0), v(0.0, 3.0)], Direction::Horizontal, v(0.0, 9.0), &plain(), &style));
    argument(chain(&[v(0.0, 0.0)], Direction::Horizontal, v(0.0, 9.0), &plain(), &style));
}

#[test]
fn baseline_stacks_the_dimensions() {
    let points = [v(60.0, 0.0), v(20.0, 0.0), v(45.0, 0.0)];
    let ink = baseline(v(0.0, 0.0), &points, Direction::Horizontal, v(0.0, 10.0), &plain(), &Style::default()).unwrap();
    // The shortest is nearest to the part, the next ones 8 mm farther
    assert_eq!(texts(&ink), ["20", "45", "60"]);
    assert!(has_line(&ink, v(0.0, 10.0), v(20.0, 10.0), Pen::Thin));
    assert!(has_line(&ink, v(0.0, 18.0), v(45.0, 18.0), Pen::Thin));
    assert!(has_line(&ink, v(0.0, 26.0), v(60.0, 26.0), Pen::Thin));
    // One extension line at the base up to the last dimension
    assert!(has_line(&ink, v(0.0, 1.0), v(0.0, 28.0), Pen::Thin));
    assert_eq!(crossed(&ink), None);
}

#[test]
fn baseline_downwards_and_refusals() {
    let style = Style::default();
    let points = [v(10.0, 0.0), v(30.0, 0.0)];
    let ink = baseline(v(0.0, 0.0), &points, Direction::Horizontal, v(0.0, -10.0), &plain(), &style).unwrap();
    assert!(has_line(&ink, v(0.0, -18.0), v(30.0, -18.0), Pen::Thin));
    argument(baseline(v(0.0, 0.0), &[], Direction::Horizontal, v(0.0, 9.0), &plain(), &style));
    let twice = [v(10.0, 0.0), v(10.0, 5.0)];
    argument(baseline(v(0.0, 0.0), &twice, Direction::Horizontal, v(0.0, 9.0), &plain(), &style));
    argument(baseline(v(0.0, 0.0), &[v(0.0, 5.0)], Direction::Horizontal, v(0.0, 9.0), &plain(), &style));
}

#[test]
fn ordinate_from_an_origin() {
    let points = [v(10.0, 0.0), v(25.0, 0.0), v(60.0, 0.0), v(-15.0, 0.0)];
    let ink = ordinate(v(0.0, 0.0), &points, Direction::Horizontal, v(0.0, 8.0), &Style::default()).unwrap();
    assert_eq!(texts(&ink), ["-15", "0", "10", "25", "60"]);
    // An arrow at each point, away from the origin
    let heads = arrows(&ink);
    assert_eq!(heads.len(), 4);
    assert!(heads.iter().any(|h| near(h.0, v(-15.0, 8.0)) && near(h.1, v(-1.0, 0.0))));
    assert!(heads.iter().any(|h| near(h.0, v(60.0, 8.0)) && near(h.1, v(1.0, 0.0))));
    // Vertical words above the dimension line
    assert!(ink.words.iter().all(|w| (w.angle - FRAC_PI_2).abs() < 1e-9 && w.at.y > 8.0));
    assert_eq!(crossed(&ink), None);
}

#[test]
fn ordinate_values_that_would_touch_are_moved() {
    let points = [v(20.0, 0.0), v(21.0, 0.0), v(22.0, 0.0)];
    let ink = ordinate(v(0.0, 0.0), &points, Direction::Horizontal, v(0.0, 8.0), &Style::default()).unwrap();
    let mut places: Vec<f64> = ink.words.iter().filter(|w| w.text != "0").map(|w| w.at.x).collect();
    places.sort_by(f64::total_cmp);
    assert!(places.windows(2).all(|two| two[1] - two[0] > 4.0), "{places:?}");
    assert_eq!(crossed(&ink), None);
    argument(ordinate(v(0.0, 0.0), &[v(0.0, 4.0)], Direction::Horizontal, v(0.0, 8.0), &Style::default()));
    argument(ordinate(v(0.0, 0.0), &[v(3.0, 0.0), v(3.0, 4.0)], Direction::Horizontal, v(0.0, 8.0), &Style::default()));
}

#[test]
fn half_dimension_at_a_symmetry_axis() {
    let axis = [v(0.0, -10.0), v(0.0, 40.0)];
    let ink = symmetrical(v(-20.0, 0.0), axis, v(0.0, 30.0), &plain(), &Style::default()).unwrap();
    // Twice the 20 from the axis, one arrow, the line past the axis
    assert_eq!(texts(&ink), ["40"]);
    let heads = arrows(&ink);
    assert_eq!(heads.len(), 1);
    assert!(near(heads[0].0, v(-20.0, 30.0)) && near(heads[0].1, v(-1.0, 0.0)));
    assert!(ink.strokes.iter().any(|s| ends(&s.curve).iter().any(|p| near(*p, v(3.5, 30.0)))));
    assert_eq!(crossed(&ink), None);
    argument(symmetrical(v(0.0, 3.0), axis, v(0.0, 30.0), &plain(), &Style::default()));
    argument(symmetrical(v(1.0, 3.0), [v(0.0, 0.0); 2], v(0.0, 30.0), &plain(), &Style::default()));
}

#[test]
fn angle_of_a_corner_and_the_reflex_one() {
    let style = Style::default();
    let (o, a, b) = (v(0.0, 0.0), v(30.0, 0.0), v(30.0, 30.0));
    let inner = angular(o, a, b, v(20.0, 8.0), &plain(), &style).unwrap();
    assert_eq!(texts(&inner), ["45°"]);
    let outer = angular(o, a, b, v(-20.0, -8.0), &plain(), &style).unwrap();
    assert_eq!(texts(&outer), ["315°"]);
    assert_eq!(crossed(&inner), None);
    assert_eq!(crossed(&outer), None);
    // The radius of the arc is the distance of the point: sqrt(464); it passes both sides, so no extension lines
    assert_eq!(inner.strokes.len(), 1);
    // A radius past the sides draws them on from 1 mm after their ends
    let wide = angular(o, a, b, v(50.0, 10.0), &plain(), &style).unwrap();
    assert!(has_line(&wide, v(31.0, 0.0), v(2600f64.sqrt() + 2.0, 0.0), Pen::Thin));
}

#[test]
fn angle_of_two_lines_in_each_sector() {
    let style = Style::default();
    let flat = line(v(-20.0, 0.0), v(20.0, 0.0)).unwrap();
    let slant = line(v(-10.0, -17.320508075688775), v(10.0, 17.320508075688775)).unwrap();
    for (at, expected) in [(v(12.0, 4.0), "60°"), (v(-3.0, 14.0), "120°"), (v(-12.0, -4.0), "60°")] {
        let ink = angle_between(&flat, &slant, at, &plain(), &style).unwrap();
        assert_eq!(texts(&ink), [expected], "at {at:?}");
        assert_eq!(crossed(&ink), None);
    }
}

#[test]
fn angles_at_the_limits() {
    let style = Style::default();
    let flat = line(v(0.0, 0.0), v(10.0, 0.0)).unwrap();
    let beside = line(v(0.0, 4.0), v(10.0, 4.0)).unwrap();
    argument(angle_between(&flat, &beside, v(5.0, 2.0), &plain(), &style));
    argument(angle_between(&flat, &arc(v(0.0, 0.0), 2.0, 0.0, 1.0), v(5.0, 2.0), &plain(), &style));
    argument(angular(v(0.0, 0.0), v(5.0, 0.0), v(9.0, 0.0), v(3.0, 3.0), &plain(), &style));
    argument(angular(v(0.0, 0.0), v(0.0, 0.0), v(9.0, 0.0), v(3.0, 3.0), &plain(), &style));
    argument(angular(v(0.0, 0.0), v(9.0, 0.0), v(0.0, 9.0), v(0.0, 0.0), &plain(), &style));
    // A tiny angle has no room: arrows outside, words past the end
    let tiny = angular(v(0.0, 0.0), v(30.0, 0.0), v(30.0, 0.3), v(25.0, 0.1), &plain(), &style).unwrap();
    assert_eq!(texts(&tiny), ["0.57°"]);
    assert_eq!(crossed(&tiny), None);
    // A tolerance in degrees, and no fit for an angle
    let label = Label { tolerance: Tolerance::Symmetric(0.5), ..plain() };
    let ink = angular(v(0.0, 0.0), v(30.0, 0.0), v(0.0, 30.0), v(20.0, 20.0), &label, &style).unwrap();
    assert_eq!(texts(&ink), ["90° ±0.5°"]);
    let fit = Label { tolerance: Tolerance::Fit("H7".to_string()), ..plain() };
    argument(angular(v(0.0, 0.0), v(30.0, 0.0), v(0.0, 30.0), v(20.0, 20.0), &fit, &style));
}

#[test]
fn length_of_an_arc() {
    let style = Style::default();
    let quarter = arc(v(0.0, 0.0), 20.0, 0.0, FRAC_PI_2);
    let ink = arc_length(&quarter, v(22.0, 22.0), &plain(), &style).unwrap();
    // 20 · π / 2 = 31.4159
    assert_eq!(texts(&ink), ["⌒31.42"]);
    // Radial extension lines from 1 mm outside of the arc
    let radius = (2.0 * 22.0f64 * 22.0).sqrt();
    assert!(has_line(&ink, v(21.0, 0.0), v(radius + 2.0, 0.0), Pen::Thin));
    assert!(has_line(&ink, v(0.0, 21.0), v(0.0, radius + 2.0), Pen::Thin));
    assert_eq!(crossed(&ink), None);
    // The same piece walked backwards is as long
    let back = arc(v(0.0, 0.0), 20.0, FRAC_PI_2, 0.0);
    assert_eq!(texts(&arc_length(&back, v(22.0, 22.0), &plain(), &style).unwrap()), ["⌒31.42"]);
    argument(arc_length(&line(v(0.0, 0.0), v(1.0, 0.0)).unwrap(), v(5.0, 5.0), &plain(), &style));
    argument(arc_length(&quarter, v(0.0, 0.0), &plain(), &style));
}

#[test]
fn radius_inside_and_outside() {
    let style = Style::default();
    let circle = arc(v(0.0, 0.0), 25.0, 0.0, TAU);
    let inside = radius(&circle, v(10.0, 10.0), &plain(), &style).unwrap();
    assert_eq!(texts(&inside), ["R25"]);
    let tip = v(25.0 / 2f64.sqrt(), 25.0 / 2f64.sqrt());
    assert!(has_line(&inside, v(0.0, 0.0), tip, Pen::Thin));
    assert!(near(arrows(&inside)[0].0, tip));
    let outside = radius(&circle, v(40.0, 20.0), &plain(), &style).unwrap();
    assert!(arrows(&outside)[0].1.dot(v(40.0, 20.0)) < 0.0, "the arrow points to the centre");
    assert_eq!(crossed(&inside), None);
    assert_eq!(crossed(&outside), None);
    // A small fillet: no room inside
    let small = radius(&arc(v(0.0, 0.0), 2.0, 0.0, FRAC_PI_2), v(0.5, 0.5), &plain(), &style).unwrap();
    assert_eq!(texts(&small), ["R2"]);
    assert_eq!(crossed(&small), None);
}

#[test]
fn radius_beyond_the_piece_carries_the_arc_on() {
    let piece = arc(v(0.0, 0.0), 30.0, 0.0, 0.5);
    let ink = radius(&piece, v(0.0, 45.0), &plain(), &Style::default()).unwrap();
    // One thin arc from the end of the piece to the arrow at 90 degrees
    assert!(ink.strokes.iter().any(|s| {
        let [a, b] = ends(&s.curve);
        near(a, v(30.0 * 0.5f64.cos(), 30.0 * 0.5f64.sin())) && b.x < 0.0
    }));
    argument(radius(&line(v(0.0, 0.0), v(1.0, 0.0)).unwrap(), v(5.0, 5.0), &plain(), &Style::default()));
}

#[test]
fn diameters() {
    let style = Style::default();
    let circle = arc(v(10.0, 10.0), 20.0, 0.0, TAU);
    let across = diameter(&circle, v(20.0, 12.0), &plain(), &style).unwrap();
    assert_eq!(texts(&across), ["⌀40"]);
    assert_eq!(arrows(&across).len(), 2);
    assert_eq!(crossed(&across), None);
    let outside = diameter(&circle, v(45.0, 40.0), &plain(), &style).unwrap();
    assert_eq!(arrows(&outside).len(), 1);
    assert_eq!(crossed(&outside), None);
    let beside = diameter_linear(&circle, Direction::Horizontal, v(10.0, 40.0), &plain(), &style).unwrap();
    assert_eq!(texts(&beside), ["⌀40"]);
    assert!(has_line(&beside, v(-10.0, 40.0), v(30.0, 40.0), Pen::Thin));
    let ball = Label { prefix: "S".to_string(), count: 2, ..plain() };
    assert_eq!(texts(&diameter(&circle, v(45.0, 40.0), &ball, &style).unwrap()), ["2x S⌀40"]);
    argument(diameter_linear(&circle, Direction::Aligned, v(0.0, 0.0), &plain(), &style));
}

#[test]
fn chamfers() {
    let style = Style::default();
    let (a, b) = (v(0.0, 0.0), v(2.5, 2.5));
    let short = chamfer(a, b, 0.0, true, v(10.0, 12.0), &plain(), &style).unwrap();
    assert_eq!(texts(&short), ["C2.5"]);
    assert!(near(arrows(&short)[0].0, v(1.25, 1.25)));
    let long = chamfer(a, b, 0.0, false, v(10.0, 12.0), &plain(), &style).unwrap();
    assert_eq!(texts(&long), ["2.5 x 45°"]);
    // 30 degrees against the axis: along 5.196, across 3
    let steep = chamfer(a, v(27f64.sqrt(), 3.0), 0.0, false, v(10.0, 12.0), &plain(), &style).unwrap();
    assert_eq!(texts(&steep), ["5.2 x 30°"]);
    let refused = chamfer(a, v(27f64.sqrt(), 3.0), 0.0, true, v(10.0, 12.0), &plain(), &style);
    assert_eq!(refused.unwrap_err().fault, Fault::Refused);
    argument(chamfer(a, v(2.0, 0.0), 0.0, false, v(10.0, 12.0), &plain(), &style));
    assert_eq!(crossed(&short), None);
}

#[test]
fn dimensions_that_measure_themselves() {
    let style = Style::default();
    let whole = arc(v(0.0, 0.0), 10.0, 0.0, TAU);
    assert_eq!(texts(&measured(&[&whole], v(30.0, 10.0), &plain(), &style).unwrap()), ["⌀20"]);
    let part = arc(v(0.0, 0.0), 10.0, 0.0, 1.0);
    assert_eq!(texts(&measured(&[&part], v(30.0, 10.0), &plain(), &style).unwrap()), ["R10"]);
    let one = line(v(0.0, 0.0), v(30.0, 40.0)).unwrap();
    assert_eq!(texts(&measured(&[&one], v(30.0, 10.0), &plain(), &style).unwrap()), ["50"]);
    let a = line(v(0.0, 0.0), v(40.0, 0.0)).unwrap();
    let b = line(v(5.0, 18.0), v(35.0, 18.0)).unwrap();
    let apart = measured(&[&a, &b], v(20.0, 9.0), &plain(), &style).unwrap();
    assert_eq!(texts(&apart), ["18"]);
    assert!(has_line(&apart, v(20.0, 0.0), v(20.0, 18.0), Pen::Thin));
    let c = line(v(0.0, 0.0), v(0.0, 30.0)).unwrap();
    assert_eq!(texts(&measured(&[&a, &c], v(10.0, 10.0), &plain(), &style).unwrap()), ["90°"]);
    let three = measured(&[&a, &b, &c], v(1.0, 1.0), &plain(), &style);
    assert!(matches!(three.unwrap_err().fault, Fault::Missing));
}

#[test]
fn ends_of_other_kinds() {
    for head in [Head::Open, Head::Dot, Head::Oblique, Head::None] {
        let style = Style { head, ..Style::default() };
        let ink = linear(v(0.0, 0.0), v(30.0, 0.0), Direction::Horizontal, v(0.0, 8.0), &plain(), &style).unwrap();
        assert_eq!(texts(&ink), ["30"]);
        assert_eq!(crossed(&ink), None, "{head:?}");
        assert_eq!(ink.fills.len(), if head == Head::Dot { 2 } else { 0 });
    }
}
