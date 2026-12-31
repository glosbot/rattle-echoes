// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Views placed and arranged. The block of these tests is 100 wide (x), 40 deep (y) and 60 high (z); the boxes of its
//! views in their own millimetres follow from the views of `drawing::View`.

use super::helpers::{said, view};
use drawing::sheet::{Angle, Arranged, Arrangement, Paper, PartView, Rect, Sheet, Side};
use num::{Fault, Vec2};

fn front() -> PartView {
    view((0.0, 0.0), (100.0, 60.0))
}
fn top() -> PartView {
    view((0.0, 0.0), (100.0, 40.0))
}
fn bottom() -> PartView {
    view((0.0, -40.0), (100.0, 0.0))
}
fn left() -> PartView {
    view((-40.0, 0.0), (0.0, 60.0))
}
fn right() -> PartView {
    view((0.0, 0.0), (40.0, 60.0))
}
fn back() -> PartView {
    view((-100.0, 0.0), (0.0, 60.0))
}

fn all(angle: Angle) -> Arranged {
    let mut request = Arranged::new(front())
        .with(Side::Top, top())
        .with(Side::Bottom, bottom())
        .with(Side::Left, left())
        .with(Side::Right, right())
        .with(Side::Back, back());
    request.angle = angle;
    request
}

fn arranged(paper: Paper, request: &Arranged) -> (Sheet, Arrangement) {
    let mut sheet = Sheet::new(paper).unwrap();
    let placed = sheet.arranged(request).unwrap();
    (sheet, placed)
}

fn rect(placed: &Arrangement, side: Side) -> Rect {
    placed.view(side).unwrap().rect
}

/// No two views share a place, and each lies in the drawing space.
fn apart(sheet: &Sheet, placed: &Arrangement) {
    let mut boxes = vec![placed.front.rect];
    boxes.extend(placed.views.iter().map(|v| v.1.rect));
    boxes.extend(placed.isometric.map(|p| p.rect));
    for (i, one) in boxes.iter().enumerate() {
        assert!(sheet.space().contains(one), "{one:?} outside");
        for two in &boxes[..i] {
            assert!(!one.overlaps(two), "{one:?} over {two:?}");
        }
    }
}

#[test]
fn first_angle_order() {
    let (sheet, placed) = arranged(Paper::A(1), &all(Angle::First));
    let front = placed.front.rect;
    // Seen from above stands below, from below above, from the left on the right, from the right on the left
    assert!(rect(&placed, Side::Top).high.y < front.low.y);
    assert!(rect(&placed, Side::Bottom).low.y > front.high.y);
    assert!(rect(&placed, Side::Left).low.x > front.high.x);
    assert!(rect(&placed, Side::Right).high.x < front.low.x);
    assert!(rect(&placed, Side::Back).low.x > rect(&placed, Side::Left).high.x);
    apart(&sheet, &placed);
}

#[test]
fn third_angle_order() {
    let (sheet, placed) = arranged(Paper::A(1), &all(Angle::Third));
    let front = placed.front.rect;
    assert!(rect(&placed, Side::Top).low.y > front.high.y);
    assert!(rect(&placed, Side::Bottom).high.y < front.low.y);
    assert!(rect(&placed, Side::Left).high.x < front.low.x);
    assert!(rect(&placed, Side::Right).low.x > front.high.x);
    assert!(rect(&placed, Side::Back).low.x > rect(&placed, Side::Right).high.x);
    apart(&sheet, &placed);
}

#[test]
fn views_are_lined_up_with_even_gaps() {
    for angle in [Angle::First, Angle::Third] {
        let (_, placed) = arranged(Paper::A(1), &all(angle));
        let s = placed.scale;
        let front = placed.front.rect;
        for side in [Side::Left, Side::Right, Side::Back] {
            let other = rect(&placed, side);
            assert!((other.low.y - front.low.y).abs() < 1e-9 && (other.high.y - front.high.y).abs() < 1e-9);
        }
        for side in [Side::Top, Side::Bottom] {
            let other = rect(&placed, side);
            assert!((other.low.x - front.low.x).abs() < 1e-9 && (other.high.x - front.high.x).abs() < 1e-9);
        }
        // The same point of the part, x = 30 in front and top view, z = 20 in front and side view
        let p = placed.front.point(Vec2::new(30.0, 20.0));
        assert!((placed.view(Side::Top).unwrap().point(Vec2::new(30.0, 5.0)).x - p.x).abs() < 1e-9);
        assert!((placed.view(Side::Left).unwrap().point(Vec2::new(-10.0, 20.0)).y - p.y).abs() < 1e-9);
        assert!((placed.front.part(p) - Vec2::new(30.0, 20.0)).length() < 1e-9);
        // 15 mm between neighbours
        let (l, r) = if angle == Angle::First { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) };
        assert!((front.low.x - rect(&placed, l).high.x - 15.0).abs() < 1e-9);
        assert!((rect(&placed, r).low.x - front.high.x - 15.0).abs() < 1e-9);
        assert!((front.width() - 100.0 * s).abs() < 1e-9 && (rect(&placed, r).width() - 40.0 * s).abs() < 1e-9);
    }
}

#[test]
fn the_largest_scale_that_fits() {
    // A4 upright: drawing space 180 × 277 mm, 5 mm kept clear: 170 × 267. A front of 400 × 200 is 200 wide at 1:2,
    // too much, and 80 wide at 1:5.
    let (_, placed) = arranged(Paper::A(4), &Arranged::new(view((0.0, 0.0), (400.0, 200.0))));
    assert_eq!(placed.scale, 0.2);
    // 80 × 40 at 2:1 is 160 × 80 and fits, at 5:1 it does not
    let (_, placed) = arranged(Paper::A(4), &Arranged::new(view((0.0, 0.0), (80.0, 40.0))));
    assert_eq!(placed.scale, 2.0);
    // A3 (380 × 267 usable): front 150 × 100, a side view 80 and a top view 80 high, first angle, gaps of 15:
    // 245 × 195 at 1:1, 490 wide at 2:1
    let request = Arranged::new(view((0.0, 0.0), (150.0, 100.0)))
        .with(Side::Left, view((-80.0, 0.0), (0.0, 100.0)))
        .with(Side::Top, view((0.0, 0.0), (150.0, 80.0)));
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let placed = sheet.arranged(&request).unwrap();
    assert_eq!(placed.scale, 1.0);
    apart(&sheet, &placed);
    let block = sheet.title_box();
    assert!(!placed.front.rect.overlaps(&block));
    assert!(placed.views.iter().all(|v| !v.1.rect.overlaps(&block)));
}

#[test]
fn what_does_not_fit_is_named() {
    let mut sheet = Sheet::new(Paper::A(4)).unwrap();
    let mut request = Arranged::new(view((0.0, 0.0), (400.0, 200.0)));
    request.scale = Some(1.0);
    let error = sheet.arranged(&request).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("front view is 400 × 200 mm at 1:1"), "{}", error.text);
    // Each view alone fits, together they don't
    let mut request =
        Arranged::new(view((0.0, 0.0), (100.0, 100.0))).with(Side::Left, view((-100.0, 0.0), (0.0, 100.0)));
    request.scale = Some(1.0);
    let error = sheet.arranged(&request).unwrap_err();
    assert!(error.text.contains("together are 215 × 100 mm"), "{}", error.text);
    // Nothing was put on the sheet
    assert!(sheet.taken().is_empty());
    assert_eq!(sheet.page().unwrap().ink, Sheet::new(Paper::A(4)).unwrap().page().unwrap().ink);
}

#[test]
fn a_view_larger_than_any_scale_is_refused() {
    let mut sheet = Sheet::new(Paper::A(4)).unwrap();
    let error = sheet.arranged(&Arranged::new(view((0.0, 0.0), (1e8, 1e8)))).unwrap_err();
    assert_eq!(error.fault, Fault::Refused);
    assert!(error.text.contains("1:10000"), "{}", error.text);
}

#[test]
fn wrong_requests() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let twice = Arranged::new(front()).with(Side::Top, top()).with(Side::Top, top());
    assert_eq!(sheet.arranged(&twice).unwrap_err().fault, Fault::Argument);
    // A side view from another origin, 500 mm higher
    let off = Arranged::new(front()).with(Side::Left, view((-40.0, 500.0), (0.0, 560.0)));
    assert_eq!(sheet.arranged(&off).unwrap_err().fault, Fault::Argument);
    let mut gap = Arranged::new(front());
    gap.gap = -1.0;
    assert_eq!(sheet.arranged(&gap).unwrap_err().fault, Fault::Argument);
    let mut scale = Arranged::new(front());
    scale.scale = Some(0.0);
    assert_eq!(sheet.arranged(&scale).unwrap_err().fault, Fault::Argument);
    let empty = Arranged::new(PartView::default());
    assert_eq!(sheet.arranged(&empty).unwrap_err().fault, Fault::Argument);
    assert_eq!(PartView::new(drawing::Ink::default()).unwrap_err().fault, Fault::Argument);
}

#[test]
fn a_view_in_space_takes_a_free_corner() {
    for angle in [Angle::First, Angle::Third] {
        let mut request = Arranged::new(front()).with(Side::Top, top()).with(Side::Left, left());
        request.angle = angle;
        request.isometric = Some(view((-60.0, -40.0), (60.0, 60.0)));
        let (sheet, placed) = arranged(Paper::A(2), &request);
        apart(&sheet, &placed);
        let iso = placed.isometric.unwrap().rect;
        let front = placed.front.rect;
        // Beside and above or below the front view: in a corner of the cross
        assert!(iso.low.x > front.high.x || iso.high.x < front.low.x);
        assert!(iso.low.y > front.high.y || iso.high.y < front.low.y);
        assert!((iso.width() - 120.0 * placed.scale).abs() < 1e-9);
    }
}

#[test]
fn titles_go_under_their_views() {
    let request = Arranged::new(front().titled("FRONT")).with(Side::Top, top().titled("TOP"));
    let (sheet, placed) = arranged(Paper::A(2), &request);
    let ink = sheet.page().unwrap().ink;
    let title = said(&ink, "FRONT")[0];
    assert!(title.at.y < placed.front.rect.low.y - 3.5);
    assert!((title.at.x - placed.front.rect.centre().x).abs() < 1e-9);
    // The top view below keeps clear of the title: title at 2.5 + 3.5 mm under the front, then the gap of 15
    let gap = placed.front.rect.low.y - rect(&placed, Side::Top).high.y;
    assert!((gap - 21.0).abs() < 1e-9, "{gap}");
}

#[test]
fn views_stay_clear_of_what_is_there() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    sheet.title_block(super::title::filled()).unwrap();
    let kept = Rect::new(20.0, 150.0, 200.0, 287.0);
    sheet.reserve(kept).unwrap();
    let placed = sheet.arranged(&Arranged::new(front())).unwrap();
    assert!(!placed.front.rect.overlaps(&kept));
    assert!(!placed.front.rect.overlaps(&sheet.title_box()));
    assert_eq!(sheet.reserve(kept).unwrap_err().fault, Fault::Refused);
    assert_eq!(sheet.reserve(Rect::new(0.0, 0.0, 5.0, 5.0)).unwrap_err().fault, Fault::Refused);
}

#[test]
fn one_view_is_placed_by_hand() {
    let mut sheet = Sheet::new(Paper::A(3)).unwrap();
    let placed = sheet.place(&front(), 2.0, Vec2::new(150.0, 150.0)).unwrap();
    assert_eq!(placed.point(Vec2::new(50.0, 30.0)), Vec2::new(150.0, 150.0));
    assert_eq!(placed.point(Vec2::ZERO), Vec2::new(50.0, 90.0));
    assert_eq!(sheet.place(&front(), 1.0, Vec2::new(150.0, 150.0)).unwrap_err().fault, Fault::Refused);
    assert_eq!(sheet.place(&front(), 10.0, Vec2::new(150.0, 150.0)).unwrap_err().fault, Fault::Refused);
}
