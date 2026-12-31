// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Balloons and their leaders.

use super::helpers::{said, view};
use drawing::sheet::{Balloon, Balloons, Mark, Paper, Rect, Sheet, balloon_places, crosses};
use num::{Fault, Vec2};

fn room() -> Rect {
    Rect::new(20.0, 10.0, 410.0, 287.0)
}

fn on(x: f64, y: f64, item: u32) -> Balloon {
    Balloon::new(item, Vec2::new(x, y), Mark::Dot)
}

/// No two leaders cross, no circles lie on each other and no leader runs through another circle.
fn tidy(laid: &[drawing::sheet::Laid], diameter: f64) {
    for (i, one) in laid.iter().enumerate() {
        for (j, two) in laid.iter().enumerate() {
            if i != j {
                assert!(!crosses([one.at, one.circles[0]], [two.at, two.circles[0]]), "leaders {i} and {j} cross");
                for a in &one.circles {
                    assert!(two.circles.iter().all(|b| (*a - *b).length() >= diameter - 1e-9), "circles {i} {j}");
                }
            }
        }
    }
}

#[test]
fn crossing_of_straight_pieces() {
    let p = |x: f64, y: f64| Vec2::new(x, y);
    assert!(crosses([p(0.0, 0.0), p(2.0, 2.0)], [p(0.0, 2.0), p(2.0, 0.0)]));
    assert!(!crosses([p(0.0, 0.0), p(2.0, 0.0)], [p(0.0, 1.0), p(2.0, 1.0)]));
    assert!(crosses([p(0.0, 0.0), p(2.0, 0.0)], [p(1.0, 0.0), p(3.0, 0.0)]));
    assert!(!crosses([p(0.0, 0.0), p(1.0, 0.0)], [p(2.0, 0.0), p(3.0, 0.0)]));
    assert!(crosses([p(0.0, 0.0), p(1.0, 0.0)], [p(1.0, 0.0), p(1.0, 1.0)]));
}

#[test]
fn leaders_never_cross() {
    // Places on a grid and places that make a sorted order by height cross
    let view = Rect::new(100.0, 80.0, 200.0, 180.0);
    let mut many = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            many.push(on(
                110.0 + 23.0 * f64::from(i) + 3.0 * f64::from(j),
                90.0 + 21.0 * f64::from(j) + f64::from(i),
                i * 4 + j + 1,
            ));
        }
    }
    let laid = balloon_places(&many, view, &Balloons::default(), room()).unwrap();
    assert_eq!(laid.len(), 16);
    tidy(&laid, 10.0);
    // Balloons left of the view for places on the left half, right for the others
    for (balloon, place) in many.iter().zip(&laid) {
        assert!(place.circles[0].x < view.low.x || place.circles[0].x > view.high.x, "{balloon:?}");
    }
}

#[test]
fn many_random_places_stay_untangled() {
    // A fixed series of places (a linear congruential series)
    let mut seed: u64 = 1;
    let mut next = |top: f64| {
        seed = (seed * 1_103_515_245 + 12_345) % (1 << 31);
        top * seed as f64 / (1u64 << 31) as f64
    };
    let view = Rect::new(150.0, 60.0, 280.0, 240.0);
    for round in 0..20 {
        let count = 3 + round % 14;
        let balloons: Vec<Balloon> =
            (0..count).map(|i| on(view.low.x + next(130.0), view.low.y + next(180.0), i + 1)).collect();
        let style = Balloons { all_sides: round % 2 == 1, ..Balloons::default() };
        let laid = balloon_places(&balloons, view, &style, room()).unwrap();
        tidy(&laid, 10.0);
    }
}

#[test]
fn balloons_on_all_sides() {
    let view = Rect::new(150.0, 100.0, 250.0, 180.0);
    let balloons = [on(155.0, 140.0, 1), on(245.0, 140.0, 2), on(200.0, 105.0, 3), on(200.0, 175.0, 4)];
    let style = Balloons { all_sides: true, ..Balloons::default() };
    let laid = balloon_places(&balloons, view, &style, room()).unwrap();
    assert!(laid[0].circles[0].x < 150.0 && laid[1].circles[0].x > 250.0);
    assert!(laid[2].circles[0].y < 100.0 && laid[3].circles[0].y > 180.0);
    // 12 mm between the view and the circle of 10 mm
    assert_eq!(laid[0].circles[0].x, 150.0 - 17.0);
}

#[test]
fn stacked_and_split_balloons() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let placed = sheet.place(&view((0.0, 0.0), (100.0, 80.0)), 1.0, Vec2::new(200.0, 150.0)).unwrap();
    let stack =
        Balloon { items: vec![3, 4, 5], pieces: None, at: placed.point(Vec2::new(90.0, 40.0)), mark: Mark::Arrow };
    let split = Balloon { items: vec![7], pieces: Some(12), at: placed.point(Vec2::new(10.0, 40.0)), mark: Mark::Dot };
    let laid = sheet.balloons(&[stack, split], placed.rect, &Balloons::default()).unwrap();
    assert_eq!(laid[0].circles.len(), 3);
    // Side by side, away from the view
    assert_eq!(laid[0].circles[1] - laid[0].circles[0], Vec2::new(10.0, 0.0));
    tidy(&laid, 10.0);
    let ink = sheet.page().unwrap().ink;
    for text in ["3", "4", "5", "12"] {
        assert!(!said(&ink, text).is_empty(), "{text}");
    }
    // The split circle: the item over its line, the pieces under it
    let seven = ink.words.iter().find(|w| w.text == "7" && w.height < 3.0).unwrap();
    let pieces = said(&ink, "12")[0];
    assert!(seven.at.y > pieces.at.y + pieces.height);
}

#[test]
fn wrong_balloons() {
    let view = Rect::new(100.0, 80.0, 200.0, 180.0);
    let style = Balloons::default();
    let check = |balloons: &[Balloon]| balloon_places(balloons, view, &style, room()).unwrap_err().fault;
    assert_eq!(check(&[]), Fault::Argument);
    assert_eq!(check(&[on(150.0, 90.0, 1), on(150.0, 90.0, 2)]), Fault::Argument);
    assert_eq!(check(&[Balloon { items: vec![], ..on(150.0, 90.0, 1) }]), Fault::Argument);
    assert_eq!(check(&[Balloon { items: vec![1, 2], pieces: Some(2), ..on(150.0, 90.0, 1) }]), Fault::Argument);
    assert_eq!(check(&[on(f64::NAN, 90.0, 1)]), Fault::Argument);
    let thin = Balloons { diameter: 1.0, ..style };
    assert_eq!(balloon_places(&[on(150.0, 90.0, 1)], view, &thin, room()).unwrap_err().fault, Fault::Argument);
}

#[test]
fn no_room_is_refused() {
    let view = Rect::new(25.0, 80.0, 200.0, 180.0);
    let error = balloon_places(&[on(30.0, 90.0, 1)], view, &Balloons::default(), room()).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    let many: Vec<Balloon> =
        (0..60).map(|i| on(150.0 + 0.1 * f64::from(i), 20.0 + 4.0 * f64::from(i), i + 1)).collect();
    let view = Rect::new(100.0, 10.0, 200.0, 280.0);
    assert_eq!(balloon_places(&many, view, &Balloons::default(), room()).unwrap_err().fault, Fault::Refused);
}

#[test]
fn balloons_keep_clear_of_the_title_block() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let placed = sheet.place(&view((0.0, 0.0), (100.0, 40.0)), 1.0, Vec2::new(340.0, 90.0)).unwrap();
    let under = [Balloon::new(1, placed.point(Vec2::new(50.0, 1.0)), Mark::Dot)];
    let style = Balloons { all_sides: true, ..Balloons::default() };
    let error = sheet.balloons(&under, placed.rect, &style).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
}

#[test]
fn one_balloon_stands_level_with_its_place() {
    let view = Rect::new(100.0, 80.0, 200.0, 180.0);
    let laid = balloon_places(&[on(120.0, 130.0, 1)], view, &Balloons::default(), room()).unwrap();
    assert_eq!(laid[0].circles, vec![Vec2::new(83.0, 130.0)]);
}

#[test]
fn balloons_at_one_height_are_pushed_apart() {
    let view = Rect::new(100.0, 80.0, 200.0, 180.0);
    let three = [on(110.0, 130.0, 1), on(120.0, 130.0, 2), on(130.0, 130.0, 3)];
    let laid = balloon_places(&three, view, &Balloons::default(), room()).unwrap();
    tidy(&laid, 10.0);
    let mut heights: Vec<f64> = laid.iter().map(|l| l.circles[0].y).collect();
    heights.sort_by(f64::total_cmp);
    assert!(heights.windows(2).all(|w| w[1] - w[0] >= 12.0 - 1e-9));
}

#[test]
fn the_arrow_ends_on_the_place_and_the_dot_too() {
    let view = Rect::new(100.0, 80.0, 200.0, 180.0);
    let balloons = [Balloon::new(1, Vec2::new(120.0, 100.0), Mark::Arrow), on(180.0, 160.0, 2)];
    let laid = balloon_places(&balloons, view, &Balloons::default(), room()).unwrap();
    let ink = drawing::sheet::balloon_ink(&balloons, &laid, 10.0).unwrap();
    // The arrow is a filled triangle with its tip on the place; the dot a filled circle of 1.5 mm
    assert_eq!(ink.fills.len(), 2);
    assert_eq!(ink.fills[0].borders[0].len(), 3);
    let tip = ink.fills[0].borders[0][0].curve.point(ink.fills[0].borders[0][0].start);
    assert!((tip.x - 120.0).abs() < 1e-9 && (tip.y - 100.0).abs() < 1e-9);
    let dot = drawing::Ink { fills: vec![ink.fills[1].clone()], ..drawing::Ink::default() };
    let [low, high] = dot.bounds().unwrap().unwrap();
    assert!((high.x - low.x - 1.5).abs() < 1e-9);
    assert_eq!(drawing::sheet::balloon_ink(&balloons, &laid[..1], 10.0).unwrap_err().fault, Fault::Argument);
}
