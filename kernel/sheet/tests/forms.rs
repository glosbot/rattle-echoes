// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Punches and pressed forms, against closed formulas.

mod common;

use body::Shapes;
use common::{close, rectangle, size};
use geom::Frame;
use num::Vec2;
use sheet::{Form, FormKind, Punch, Rule, Sheet, rows};
use std::f64::consts::{FRAC_PI_2, PI};

const X: Vec2 = Vec2 { x: 1.0, y: 0.0 };

fn plate(t: f64) -> Sheet {
    Sheet::flat(&Rule::new(t), &Frame::WORLD, &[rectangle(0.0, 0.0, 100.0, 60.0)]).unwrap()
}

fn form(kind: FormKind, up: bool) -> Form {
    Form { panel: 0, at: Vec2::new(50.0, 30.0), along: X, up, kind }
}

/// Segment of a circle and of a ball above the height a.
fn segment(r: f64, a: f64) -> f64 {
    r * r * (a / r).acos() - a * (r * r - a * a).sqrt()
}

fn cap(r: f64, a: f64) -> f64 {
    PI * (r - a).powi(2) * (2.0 * r + a) / 3.0
}

#[test]
fn holes_of_all_shapes() {
    let mut shapes = Shapes::default();
    let area = |punch: Punch| {
        6000.0 - plate(1.0).punch(&punch, &[Vec2::new(40.0, 30.0)], X).unwrap().flat_pattern().unwrap().area
    };
    close(area(Punch::Round { radius: 5.0 }), 25.0 * PI);
    close(area(Punch::Slot { length: 20.0, width: 6.0 }), 14.0 * 6.0 + 9.0 * PI);
    close(area(Punch::Rectangle { length: 20.0, width: 10.0, corner: 0.0 }), 200.0);
    close(area(Punch::Rectangle { length: 20.0, width: 10.0, corner: 2.0 }), 200.0 - (4.0 - PI) * 4.0);
    close(area(Punch::Regular { sides: 6, radius: 5.0 }), 6.0 * 25.0 * (PI / 6.0).tan());
    close(area(Punch::Flattened { radius: 5.0, flat: 3.0 }), 25.0 * PI - segment(5.0, 3.0));
    let places = rows(Vec2::new(10.0, 10.0), X, [10.0, 8.0], [8, 5], true).unwrap();
    assert_eq!(places[8], Vec2::new(15.0, 18.0));
    let sieve = plate(1.0).punch(&Punch::Round { radius: 2.0 }, &places, X).unwrap();
    close(size(&mut shapes, &sieve).volume, 6000.0 - 40.0 * 4.0 * PI);
    assert!(plate(1.0).punch(&Punch::Round { radius: 2.0 }, &[Vec2::new(200.0, 0.0)], X).is_err());
    for wrong in [
        Punch::Round { radius: 0.0 },
        Punch::Slot { length: 5.0, width: 6.0 },
        Punch::Rectangle { length: 5.0, width: 6.0, corner: 3.0 },
        Punch::Regular { sides: 2, radius: 5.0 },
        Punch::Flattened { radius: 5.0, flat: 5.0 },
        Punch::Round { radius: f64::NAN },
    ] {
        assert!(wrong.outline(Vec2::ZERO, X).is_err(), "{wrong:?}");
    }
}

#[test]
fn forms_have_the_volume_of_their_formula() {
    let mut shapes = Shapes::default();
    let mut grown = |t: f64, kind: FormKind, up: bool| {
        let sheet = plate(t).press(&[form(kind, up)]).unwrap();
        let measure = size(&mut shapes, &sheet);
        let height = if up { measure.high.z - t } else { -measure.low.z };
        (measure.volume - 6000.0 * t, height)
    };
    for up in [true, false] {
        // The axis lies (12² - 5²) / 10 = 11.9 below the upper side
        let (t, w, h) = (1.0, 12.0, 5.0);
        let a = (w * w - h * h) / (2.0 * h);
        let (r, straight) = (a + h, 16.0);
        let half = ((segment(r, a) - segment(r - t, a - t)) * straight + cap(r, a) - cap(r - t, a - t)) / 2.0;
        let (volume, height) = grown(t, FormKind::Louvre { length: 40.0, width: w, height: h }, up);
        close(volume, half);
        close(height, h);
        let (volume, height) = grown(t, FormKind::Bead { length: 40.0, width: 2.0 * w, height: h }, up);
        close(volume, 2.0 * half);
        close(height, h);
        let (volume, _) = grown(t, FormKind::Bead { length: 24.0, width: 24.0, height: h }, up);
        close(volume, cap(r, a) - cap(r - t, a - t));
        let (volume, _) = grown(t, FormKind::Bridge { length: 24.0, width: 6.0, height: h }, up);
        close(volume, (segment(r, a) - segment(r - t, a - t)) * 6.0);
        // A straight cup: the ring of its wall
        let (volume, _) = grown(t, FormKind::Dimple { radius: 10.0, height: 4.0, angle: FRAC_PI_2, hole: 0.0 }, up);
        close(volume, PI * 4.0 * (100.0 - 81.0));
        let (volume, _) = grown(t, FormKind::Dimple { radius: 10.0, height: 4.0, angle: FRAC_PI_2, hole: 3.0 }, up);
        close(volume, PI * 4.0 * (100.0 - 81.0) - 9.0 * PI);
        let (volume, _) = grown(t, FormKind::Collar { radius: 4.0, wall: 0.8, height: 3.0 }, up);
        close(volume, PI * (4.8 * 4.8 - 16.0) * 3.0 - 16.0 * PI);
    }
    // The axis in the far side of the sheet, where a half ball begins straight
    let (t, h): (f64, f64) = (1.0, 5.0);
    let (r, w) = (t + h, (h * (h + 2.0 * t)).sqrt());
    let (volume, _) = grown(t, FormKind::Bead { length: 2.0 * w, width: 2.0 * w, height: h }, true);
    close(volume, cap(r, t) - cap(r - t, 0.0));
    let (volume, _) = grown(t, FormKind::Louvre { length: 30.0, width: w, height: h }, true);
    close(volume, (cap(r, t) - cap(r - t, 0.0) + (segment(r, t) - segment(r - t, 0.0)) * (30.0 - 2.0 * w)) / 2.0);
}

#[test]
fn forms_move_with_their_panel() {
    let mut shapes = Shapes::default();
    let louvre = FormKind::Louvre { length: 30.0, width: 8.0, height: 4.0 };
    let flat = plate(1.0)
        .press(&[Form { panel: 0, at: Vec2::new(80.0, 30.0), along: Vec2::new(0.0, 1.0), up: true, kind: louvre }])
        .unwrap();
    let before = size(&mut shapes, &flat).volume - 6000.0;
    let fold = sheet::Fold {
        panel: 0,
        at: Vec2::new(50.0, 0.0),
        along: Vec2::new(0.0, -1.0),
        angle: -FRAC_PI_2,
        radius: None,
        line: sheet::FoldLine::Middle,
    };
    let bent = flat.fold(&fold).unwrap();
    let plain = plate(1.0).fold(&fold).unwrap();
    let (a, b) = (size(&mut shapes, &bent), size(&mut shapes, &plain));
    close(a.volume - b.volume, before);
    // Which side is the outer one tells the box
    let grown = [(a.low.x - b.low.x).abs(), (a.high.x - b.high.x).abs()];
    close(grown[0].max(grown[1]), 4.0);
    assert_eq!(bent.flat_pattern().unwrap().forms.len(), 1);
}

#[test]
fn what_is_refused() {
    let louvre = |length, width, height| FormKind::Louvre { length, width, height };
    for wrong in [
        louvre(40.0, 5.0, 5.0),
        louvre(15.0, 8.0, 4.0),
        louvre(40.0, 8.0, 0.9),
        louvre(120.0, 8.0, 4.0),
        FormKind::Collar { radius: 4.0, wall: 1.5, height: 3.0 },
        FormKind::Dimple { radius: 3.0, height: 4.0, angle: 0.7, hole: 0.0 },
        FormKind::Dimple { radius: 10.0, height: 4.0, angle: 1.2, hole: 9.0 },
        FormKind::Bridge { length: f64::NAN, width: 3.0, height: 2.0 },
    ] {
        assert!(plate(1.0).press(&[form(wrong, true)]).is_err(), "{wrong:?}");
    }
    let one = form(louvre(40.0, 8.0, 4.0), true);
    assert!(plate(1.0).press(&[one, one]).is_err());
    let next = Form { at: Vec2::new(50.0, 40.0), ..one };
    assert!(plate(1.0).press(&[one, next]).is_ok());
    // A hole through a louvre, and a bend
    let pressed = plate(1.0).press(&[one]).unwrap();
    assert!(pressed.cut(&[rectangle(48.0, 32.0, 52.0, 36.0)]).is_err());
    let fold = sheet::Fold {
        panel: 0,
        at: Vec2::new(45.0, 0.0),
        along: Vec2::new(0.0, 1.0),
        angle: 1.0,
        radius: None,
        line: sheet::FoldLine::Middle,
    };
    assert!(pressed.fold(&fold).is_err());
}
