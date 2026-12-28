// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The outside, judged by numbers: its proportions, and how smooth its painted surfaces are on the finished solids.

use echoes_kernel::Vec3;
use electric_suv::fairness::{Cut, Run, changes, humps};
use electric_suv::form::{self, belt, eaves, line};
use electric_suv::kit::{Car, Stage, tag};
use electric_suv::looks::Look;
use electric_suv::plan::{BEAM, GAP, REAR, WHEEL};
use electric_suv::skin::{dome, meet, panel, ray};
use electric_suv::surfaces::{APART, Spot, TURN, TURN_OVER_GAP, measure, report};
use electric_suv::trades::{TRADES, side_by_side};

#[test]
fn the_body_is_twice_as_high_as_the_glass() {
    // At the middle of the front door, from the lower edge of the sill to the windows, and from there to the roof
    let x = 1_130.0;
    let part = (belt(x) - BEAM.2) / (eaves(x) - belt(x));
    assert!((1.95..2.05).contains(&part), "the body is {part:.3} times as high as the glass");
    // The windows stand clearly above the line, and both run up towards the rear
    assert!(belt(x) - line(x) > 160.0 && belt(3_000.0) > belt(0.0) && line(3_000.0) > line(0.0));
}

/// From the middle to the corner the face turns one way only: its slope never comes back, neither in the space of the
/// lamps nor at the bumper. The same holds for the tail, as far as its corner.
#[test]
fn face_and_tail_turn_one_way() -> echoes_kernel::Result<()> {
    let sections: [(form::Form, f64, f64); 4] = [
        (form::body, -1.0, 1_000.0),
        (form::front_bumper, -1.0, 800.0),
        (form::body, 1.0, 1_000.0),
        (form::rear_bumper, 1.0, 800.0),
    ];
    for (form, ahead, height) in sections {
        // The depth of the face behind its foremost place, every ten millimetres
        let depth = |step: i32| {
            let from = Vec3::new(if ahead < 0.0 { -500.0 } else { 3_700.0 }, 10.0 * f64::from(step), height);
            meet(form, &ray(from, Vec3::X * ahead), 0.0).map(|place| -ahead * place.x)
        };
        let steps = (0..).take_while(|step| *step <= 78);
        let depths = steps.map(depth).collect::<echoes_kernel::Result<Vec<f64>>>()?;
        let slopes: Vec<f64> = depths.windows(2).map(|two| (two[1] - two[0]) / 10.0).collect();
        for (step, two) in slopes.windows(2).enumerate() {
            let y = 10 * (step + 1);
            assert!(two[1] > two[0] - 1e-6, "at y = {y}, z = {height}: slope {:.4}, then {:.4}", two[0], two[1]);
        }
    }
    Ok(())
}

#[test]
fn the_painted_surfaces_are_smooth() -> Result<(), Box<dyn std::error::Error>> {
    let painted = TRADES.iter().filter(|trade| trade.name.starts_with("panels") || trade.name.starts_with("ends"));
    // Each trade in a car of its own, side by side
    let cars = side_by_side(&painted.copied().collect::<Vec<_>>(), |_, _| Ok(()))?;
    let all = measure(&cars.iter().collect::<Vec<_>>())?;
    let text = report(&all);
    for seams in &all.seams {
        let turn = if seams.over_gap { TURN_OVER_GAP } else { TURN };
        assert!(seams.most(|spot| spot.turn) <= turn, "{}\n{text}", seams.name);
        if !seams.over_gap {
            assert!(seams.most(|spot| spot.apart) <= APART, "{}\n{text}", seams.name);
            assert!(seams.most(Spot::bend_share) <= 1.0, "{}\n{text}", seams.name);
        }
    }
    assert!(all.runs.iter().all(Run::is_calm), "{text}");
    // There has to be something to judge, in the wings and in the corner
    let judged = |name: &str, above: bool| {
        all.runs.iter().filter(|run| run.name == name && run.above == above && run.aim() != (None, None)).count()
    };
    assert!(judged("front wing", false) > 20 && judged("rear door skin", false) > 20, "{text}");
    assert!(judged("quarter panel", false) > 20 && judged("quarter panel", true) > 40, "{text}");
    assert_eq!(all.widths.len(), 17, "{text}");
    for seam in &all.widths {
        // The light runs out in the seam above the wing
        let most = match seam.name.as_str() {
            "bonnet - front wing" => f64::MAX,
            "bonnet - windscreen pillar cover" => GAP + 0.5,
            _ => GAP + 1.0,
        };
        assert!(seam.least.0 >= GAP - 0.3 && seam.most.0 <= most, "{}\n{text}", seam.name);
    }
    Ok(())
}

#[test]
fn changes_and_humps_are_counted() {
    let wave = |long: f64| (0..100).map(|i| 0.004 * (f64::from(i) * long).sin()).collect::<Vec<f64>>();
    assert_eq!((changes(&wave(0.03)), humps(&wave(0.03))), (0, 1));
    assert_eq!((changes(&wave(0.12)), humps(&wave(0.12))), (3, 2));
    // What cannot be seen does not count, and neither does a surface that only bends more and more
    assert_eq!((changes(&[1e-4, -1e-4, 1e-4]), humps(&[1e-4, 0.0, 1e-4])), (0, 0));
    assert_eq!((changes(&[0.001, 0.002, 0.003]), humps(&[0.001, 0.002, 0.003])), (0, 1));
    assert_eq!(humps(&[0.0, 0.01, 0.007, 0.01, 0.0]), 2);
}

/// The formulas of the wings and of the foot of the rear pillar as they were until 27 December 2026. Every seam was fine
/// with them, and still the light swung on the wings and around the corner.
mod before {
    use echoes_kernel::Vec3;
    use electric_suv::form::{body, ease, flank, half_width, line, ramp, roof, screen, soft, united};
    use electric_suv::plan::{ARCH, FRONT, REAR, SIDE, WHEEL};

    const FLARE: f64 = 997.0;

    fn wing(p: Vec3, below: f64) -> f64 {
        let (axle, inward, long) = if p.x < 1_530.0 { (FRONT, 1.0, 400.0) } else { (REAR, -1.0, 480.0) };
        let (ahead, up) = ((p.x - axle) * inward, p.z - WHEEL);
        let far = ahead.hypot(up).max(1.0);
        let away = ramp(far - ARCH + 16.0, 6.0) - 20.0;
        let round = ramp(FLARE - 0.15 * away - 0.000_95 * away * away - below, 17.0);
        let slow = (FLARE - SIDE + 13.0) * (1.0 - away / long).max(0.0).powi(3);
        round + (slow - round) * ease(ahead / far, 0.15, 0.65)
    }

    fn width(p: Vec3) -> f64 {
        let up = p.z - line(p.x);
        let wide = half_width(p.x);
        let above = wide - 0.5 * up - 0.000_4 * up * up;
        let shade = 24.0 * (1.0 - (up.min(300.0) / 70.0).exp());
        let below = wide - shade - 0.071 * up - 0.000_11 * up * up;
        let below = below + wing(p, below) * ease(-up, 0.0, 135.0);
        -soft(-above, -below, 2.0) - 0.34 * ramp(530.0 - p.z, 22.0)
    }

    pub fn sides(p: Vec3) -> f64 {
        (p.y.abs() - width(p)) * 0.95
    }

    fn cabin(p: Vec3) -> f64 {
        let front = (screen(p.y, p.z) - p.x) * 0.735;
        let rear = (p.x - (3_975.0 - (p.z - 1_235.0) * 0.2 - 0.000_07 * p.y * p.y)) * 0.975;
        let around = soft(soft(front, rear, 20.0), flank(p), 38.0);
        soft(around, p.z - roof(p.x, p.y), 30.0)
    }

    pub fn whole(p: Vec3) -> f64 {
        let back = 12.0 * (1.0 - ease(p.x, 2_750.0, 3_400.0));
        let above = soft(cabin(p) + back, line(p.x) - 40.0 - p.z, 20.0);
        united(body(p), above, 2.0 + 18.0 * ease(p.x, 3_250.0, 3_600.0))
    }
}

/// A piece of the rear door where the wing runs out in it, and one of the quarter panel above the line and around its
/// corner, made like the panels of the car, with some formulas for the side and for the foot of the pillar.
fn two_pieces(side: form::Form, whole: form::Form) -> echoes_kernel::Result<Vec<Run>> {
    let mut car = Car::default();
    let beside = |u: f64, v: f64| {
        let x = 2_510.0 + 150.0 * u;
        let low = (WHEEL + (520.0_f64.powi(2) - (REAR - x).powi(2)).max(0.0).sqrt()).max(500.0);
        ray(Vec3::new(x, 650.0, low + (line(x) - 2.0 - low) * v), Vec3::Y)
    };
    let made = panel(&mut car.shapes, side, (0.0, -1.0), &[], &beside)?;
    car.add(tag("rear door skin", Look::Paint, Stage::Panels, 0), &made)?;
    let corner = |u: f64, v: f64| {
        let (along, turn) = dome(u, 0.0, 0.3);
        let way = Vec3::new(turn.sin(), turn.cos(), 0.0);
        let x = 3_200.0 + 500.0 * along;
        ray(Vec3::new(x, 540.0 + 70.0 * turn, line(3_800.0) + 30.0 + 300.0 * v), way)
    };
    let made = panel(&mut car.shapes, whole, (0.0, -1.0), &[], &corner)?;
    car.add(tag("quarter panel", Look::Paint, Stage::Panels, 0), &made)?;
    Ok(measure(&[&car])?.runs)
}

#[test]
fn the_check_refuses_the_wings_and_the_corner_of_before() -> echoes_kernel::Result<()> {
    let wrong = |runs: &[Run], name: &str, cut: Cut| {
        let of = runs.iter().filter(|run| run.name == name && run.cut == cut && run.aim() != (None, None));
        let (calm, wrong): (Vec<&Run>, Vec<&Run>) = of.partition(|run| run.is_calm());
        (calm.len() + wrong.len(), wrong.iter().map(|run| run.text()).collect::<Vec<_>>())
    };
    let (old, new) = (two_pieces(before::sides, before::whole)?, two_pieces(form::sides, form::whole)?);
    for (name, cut) in [("rear door skin", Cut::Across), ("quarter panel", Cut::Level)] {
        let (old, new) = (wrong(&old, name, cut), wrong(&new, name, cut));
        assert!(old.0 >= 3 && new.0 >= 3, "{name}: {} and {} cuts", old.0, new.0);
        assert!(!old.1.is_empty(), "the old {name} goes through");
        assert!(new.1.is_empty(), "the new {name}: {:#?}", new.1);
    }
    Ok(())
}
