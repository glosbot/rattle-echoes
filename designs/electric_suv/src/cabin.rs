// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Dash, screens, console, pedals, carpets, and headliner.

use crate::chassis::SHROUD;
use crate::drawing::{Axis, Drawing, Flat, at};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::cut_of;
use crate::plan::{COLUMN, CROSS_TUBE, DISPLAY, DOORS, FLOOR, REAR_FLOOR, SEAT_BARS, STEERING_WHEEL};
use crate::shell::{HOUSE, SILL};
use crate::skin::{cabin, meet, panel, ray, square_to};
use crate::solids::{bar, cube, less, one, push, round};
use echoes_kernel::{Body, Result, Shapes, Vec3};

fn part(name: &'static str, look: Look) -> Tag {
    tag(name, look, Stage::Cabin, 0)
}

/// Everything around the people except their seats.
pub fn build(car: &mut Car) -> Result<()> {
    floor(car)?;
    dash(car)?;
    console(car)?;
    head(car)?;
    crate::pillars::covers(car)
}

fn floor(car: &mut Car) -> Result<()> {
    let low = FLOOR.1 + 0.2;
    let mut from = 564.2;
    for x in SEAT_BARS.into_iter().chain([2_526.0]) {
        let carpet = [Drawing::rectangle((from, -684.0), (x - 47.0, 684.0), 6.0)];
        car.plate(part("carpet", Look::Carpet), Axis::Z, &carpet, low, low + 12.0)?;
        from = x + 47.0;
    }
    // Over the cross members it goes on as humps, which leave out what stands on them
    for (i, x) in SEAT_BARS.into_iter().enumerate() {
        let stand = low + 38.0;
        let hump = [
            (x - 46.7, low),
            (x - 46.7, low + 12.0),
            (x - 36.0, stand + 2.4),
            (x + 36.0, stand + 2.4),
            (x + 46.7, low + 12.0),
            (x + 46.7, low),
            (x + 45.3, low + 3.2),
            (x + 45.3, low + 10.8),
            (x + 34.6, stand),
            (x - 34.6, stand),
            (x - 45.3, low + 10.8),
            (x - 45.3, low + 3.2),
        ];
        // The rails of the front seats and the console, or the feet of the bench
        let stands: &[(f64, f64)] =
            if i < 2 { &[(0.0, 89.0), (194.0, 23.0), (586.0, 23.0)] } else { &[(160.0, 25.0), (480.0, 25.0)] };
        car.shape(part("carpet hump", Look::Carpet), |shapes| {
            let hump = push(shapes, Axis::Y, &[Drawing::sharp(&hump)], -684.0, 684.0)?;
            let mut knives = Vec::new();
            for &(y, half) in stands {
                for y in if y > 0.0 { vec![-y, y] } else { vec![y] } {
                    knives.push(cube(shapes, (x - 60.0, y - half, stand - 5.0), (x + 60.0, y + half, stand + 9.0))?);
                }
            }
            less(shapes, &hump, &knives)
        })?;
    }
    // Under the back of the bench it lies on the step of the floor
    let (step, half) = (REAR_FLOOR.1 + 0.3, HOUSE.1 - 17.5);
    let slope = |z: f64, off: f64| 2_498.0 + (z - FLOOR.1) * 121.0 / 274.0 - off / 0.9148;
    let sheet = [
        (slope(560.0, 0.3), 560.0),
        (slope(step, 0.3), step),
        (2_662.0, step),
        (2_662.0, step + 4.0),
        (slope(step + 4.0, 4.3), step + 4.0),
        (slope(560.0, 4.3), 560.0),
    ];
    car.plate(part("carpet", Look::Carpet), Axis::Y, &[Drawing::sharp(&sheet)], -half, half)?;
    // At the front wall it goes up to the dash, around the box of the pedals
    car.shape(part("toe carpet", Look::Carpet), |shapes| {
        let sheet = Drawing::sharp(&[
            (559.4, low),
            (563.9, low),
            (487.3, 604.0),
            (487.3, 741.8),
            (483.3, 741.8),
            (483.3, 603.1),
        ]);
        let sheet = push(shapes, Axis::Y, &[sheet], -HOUSE.1, HOUSE.1)?;
        let hole =
            cube(shapes, (400.0, PEDALS.0.1 - 0.3, PEDALS.0.2 - 0.3), (700.0, PEDALS.1.1 + 0.3, PEDALS.1.2 + 0.3))?;
        let column = column_hole(shapes)?;
        less(shapes, &sheet, &[hole, column])
    })?;
    car.both(|car| {
        // At the sills it covers the cables and goes up to the trim
        let edge = SILL.0 - 0.3;
        let side = Drawing::sharp(&[
            (684.4, low),
            (684.4, 464.0),
            (edge - 4.0, 470.3),
            (edge - 2.3, 473.0),
            (edge - 2.3, 578.5),
            (edge, 578.5),
            (edge, 470.5),
            (edge - 2.6, 468.2),
            (690.0, 463.0),
            (690.0, low),
        ]);
        car.shape(part("side carpet", Look::Carpet), |shapes| {
            let sheet = push(shapes, Axis::X, &[side], 566.0, 2_478.0)?;
            // The cables to the controller come up through it
            let hole = cube(shapes, (712.0, 691.0, 455.0), (756.0, 708.5, 476.0))?;
            less(shapes, &sheet, &[hole])
        })?;
        for (from, to) in [(700.0, 1_130.0), (1_640.0, 2_060.0)] {
            let mat = [Drawing::rectangle((from, 170.0), (to, 610.0), 40.0)];
            car.plate(part("floor mat", Look::Rubber), Axis::Z, &mat, low + 12.2, low + 17.0)?;
        }
        let trim = [Drawing::rectangle((716.5, 574.3), (884.0, 578.5), 1.5)];
        // Beside the feet a panel covers the pillar with the hinges, the end of the firewall and the sill before the trim
        car.shape(part("kick panel", Look::Trim), |shapes| {
            let way = [
                (568.4, 616.4),
                (571.0, 616.4),
                (571.0, 785.0),
                (634.0, 785.0),
                (634.0, 824.0),
                (631.4, 824.0),
                (631.4, 787.6),
                (568.4, 787.6),
            ];
            let panel = push(shapes, Axis::Z, &[Drawing::sharp(&way)], 574.3, 739.7)?;
            let below = cube(shapes, (560.0, 712.5, 570.0), (572.0, 716.4, 578.8))?;
            let panel = less(shapes, &panel, &[below])?;
            let foot = cube(shapes, (571.0, 716.5, 574.3), (639.7, 785.0, 577.0))?;
            let step = cube(shapes, (634.0, 785.0, 574.3), (639.7, 824.0, 577.0))?;
            one(shapes, &[panel, foot, step])
        })?;
        // Below it a board closes the corner before the sill
        let board = [Drawing::rectangle((616.6, 461.6), (715.7, 573.7), 0.0)];
        car.plate(part("toe corner", Look::Carpet), Axis::X, &board, 562.0, 565.7)?;
        // Between them stands the widened foot of the middle pillar
        car.plate(part("sill trim", Look::Trim), Axis::X, &trim, 640.0, DOORS.1 - 93.0)?;
        // The rear one ends at the wheel house and goes round the cladding of the arch
        car.shape(part("sill trim", Look::Trim), |shapes| {
            let long = push(shapes, Axis::X, &trim, DOORS.1 + 93.0, 2_541.0)?;
            let arch = cube(shapes, (2_508.0, 833.0, 570.0), (2_550.0, 890.0, 582.0))?;
            less(shapes, &long, &[arch])
        })
    })
}

/// Half of the width of the dash without its two ends.
const DASH: f64 = 781.7;
/// The knee panel leans from the wood down to here, in the side view.
const KNEE: [Flat; 2] = [(896.0, 930.0), (846.0, 800.0)];
/// The openings for air on the right side of the dash: beside the screen, and at its end.
const VENTS: [Flat; 2] = [(206.0, 366.0), (606.0, 762.0)];

/// The box that the pedals hang from.
const PEDALS: ((f64, f64, f64), (f64, f64, f64)) = ((483.3, -470.0, 640.0), (540.0, -250.0, 720.0));

/// The way of the last shaft of the steering, from the dash to the wheel.
fn column() -> (Vec3, Vec3) {
    let [high, wheel] = [COLUMN[2], STEERING_WHEEL].map(|(x, y, z)| at(x, y, z));
    (high, wheel)
}

/// A body from one side of the car to the other, drawn in the side view, with its two ends made round.
fn long(shapes: &mut Shapes, outline: Vec<(f64, f64, f64)>, (from, to): Flat, edge: f64) -> Result<Body> {
    let body = push(shapes, Axis::Y, &[Drawing::Corners(outline)], from, to)?;
    round(shapes, &body, edge, |p| (p.y - from).abs() < 1e-6 || (p.y - to).abs() < 1e-6)
}

/// The room of the steering column with its gasket where it goes through the front wall.
fn column_hole(shapes: &mut Shapes) -> Result<Body> {
    let [_, low, high] = COLUMN.map(|(x, y, z)| at(x, y, z));
    bar(shapes, low, high, 31.4)
}

/// The dash is a closed body: a cover from the windscreen to its soft front edge, a dark band with the openings for air,
/// a strip of wood, a panel in front of the knees that goes on under everything to the wall, and a cap at each end.
fn dash(car: &mut Car) -> Result<()> {
    let cover = Drawing::Corners(vec![
        (490.0, 1_146.3, 0.0),
        (490.0, 1_150.0, 0.0),
        (590.0, 1_151.5, 6.0),
        (420.0, 1_212.0, 0.0),
        (420.0, 1_216.0, 0.0),
        (640.0, 1_158.0, 300.0),
        (800.0, 1_138.0, 300.0),
        (920.0, 1_105.5, 20.0),
        (914.0, 1_074.0, 7.0),
        (880.0, 1_074.0, 0.0),
        (880.0, 1_108.0, 8.0),
        (800.0, 1_130.0, 290.0),
        (640.0, 1_151.0, 290.0),
        (556.0, 1_146.3, 0.0),
    ]);
    car.shape(part("dash top", Look::Trim), |shapes| {
        let body = push(shapes, Axis::Y, &[cover], -DASH, DASH)?;
        // The brackets of the cover before the windscreen stand on the beam, in slots of the edge
        let mut slots = Vec::new();
        for (from, to) in crate::top::COWL_BRACKETS {
            for (from, to) in [(from, to), (-to, -from)] {
                slots.push(cube(shapes, (480.0, from - 1.0, 1_140.0), (532.0, to + 1.0, 1_170.0))?);
            }
        }
        // Its upper edge ends a little before the windscreen and between the front pillars
        let near = |u: f64, v: f64| {
            let side = 2.0 * u - 1.0;
            let (far, turn) = (side.abs().min(0.8) / 0.8, (side.abs() - 0.8).max(0.0) / 0.2 * 1.1);
            let way = at(-turn.cos(), turn.sin() * side.signum(), 0.0);
            ray(at(800.0, 600.0 * far * side.signum(), 1_140.0 + 85.0 * v), way)
        };
        slots.push(panel(shapes, cabin, (120.0, -10.0), &[], &near)?);
        slots.extend(crate::pillars::front_spaces(shapes, 3.0)?);
        slots.push(crate::top::over_cowl(shapes)?);
        less(shapes, &body, &slots)
    })?;
    let openings = |less: f64| {
        let right = VENTS.map(|(y0, y1)| (y0, y1));
        let left = VENTS.map(|(y0, y1)| (-y1, -y0));
        let hole = move |(y0, y1): Flat| {
            Drawing::rectangle((y0 + less, 1_043.0 + less), (y1 - less, 1_068.0 - less), 6.0 - less)
        };
        right.into_iter().chain(left).map(hole).collect::<Vec<_>>()
    };
    let mut band = vec![Drawing::rectangle((-DASH, 1_036.0), (DASH, 1_073.7), 0.0)];
    band.extend(openings(0.0));
    car.plate(part("vent band", Look::Black), Axis::X, &band, 884.0, 903.0)?;
    for hole in openings(0.0) {
        let ((y0, z0), (y1, z1)) = hole.bounds();
        let wall = |more: f64| Drawing::rectangle((y0 - more, z0 - more), (y1 + more, z1 + more), 6.0 + more);
        car.shape(part("air duct", Look::Black), |shapes| {
            let duct = push(shapes, Axis::X, &[wall(3.0)], 700.0, 883.7)?;
            let space = push(shapes, Axis::X, &[wall(1.0)], 703.0, 890.0)?;
            less(shapes, &duct, &[space])
        })?;
        for i in 1..9 {
            let y = y0 + (y1 - y0) * f64::from(i) / 9.0;
            car.block(part("vent wing", Look::Rail), (886.0, y - 1.0, z0 + 0.2), (899.0, y + 1.0, z1 - 0.2))?;
        }
    }
    let (high, wheel) = column();
    car.shape(part("dash wood", Look::Wood), |shapes| {
        let strip = Drawing::Corners(vec![
            (884.0, 974.0, 0.0),
            (908.0, 974.0, 6.0),
            (908.0, 1_035.7, 6.0),
            (884.0, 1_035.7, 0.0),
        ]);
        let strip = push(shapes, Axis::Y, &[strip], -DASH, DASH)?;
        let hole = bar(shapes, high, wheel, SHROUD + 0.3)?;
        less(shapes, &strip, &[hole])
    })?;
    let [upper, lower] = KNEE;
    car.shape(part("dash lower", Look::Trim), |shapes| {
        let panel = Drawing::Corners(vec![
            (904.0, 973.7, 0.0),
            (upper.0, upper.1, 60.0),
            (lower.0, lower.1, 60.0),
            (800.0, 768.0, 60.0),
            (640.0, 742.0, 60.0),
            (483.3, 742.0, 0.0),
            (483.3, 746.0, 0.0),
            (640.0, 746.0, 56.0),
            (799.0, 772.0, 56.0),
            (842.0, 802.0, 56.0),
            (892.0, 931.0, 56.0),
            (899.6, 973.7, 0.0),
        ]);
        let body = push(shapes, Axis::Y, &[panel], -DASH, DASH)?;
        let mut holes = vec![bar(shapes, high, wheel, SHROUD + 0.3)?, column_hole(shapes)?];
        // The cables to the controllers come up from the sills
        for side in [-1.0, 1.0] {
            let [low, high] = [(666.0, 710.0), (655.0, 792.0)].map(|(y, z)| at(720.0, side * y, z));
            holes.push(bar(shapes, low, high, 9.0)?);
        }
        less(shapes, &body, &holes)
    })?;
    car.both(|car| {
        car.shape(part("dash end", Look::Trim), |shapes| {
            let end = Drawing::Corners(vec![
                (560.0, 740.0, 0.0),
                (640.0, 740.0, 60.0),
                (801.0, 766.0, 60.0),
                (848.0, 799.0, 60.0),
                (898.0, 929.5, 60.0),
                (911.0, 976.0, 10.0),
                (911.0, 1_040.0, 30.0),
                (923.0, 1_106.0, 22.0),
                (800.0, 1_140.5, 300.0),
                (640.0, 1_160.5, 300.0),
                (560.0, 1_157.0, 0.0),
            ]);
            let end = push(
                shapes,
                Axis::Y,
                &[end, Drawing::circle((CROSS_TUBE.0, CROSS_TUBE.1), CROSS_TUBE.2 + 0.3)],
                DASH + 0.3,
                DASH + 4.8,
            )?;
            round(shapes, &end, 2.0, |p| {
                p.y > DASH + 4.7 && p.x > 561.0 && (p.x - CROSS_TUBE.0).hypot(p.z - CROSS_TUBE.1) > 30.0
            })
        })
    })?;
    let lid = Lid::new(lower, upper);
    car.plate(part("glove box lid", Look::Trim), Axis::Y, &[lid.slab((24.0, 131.0), (-6.0, -0.3))], 220.0, 640.0)?;
    car.plate(part("glove box handle", Look::Rail), Axis::Y, &[lid.slab((112.0, 123.0), (-10.0, -6.2))], 380.0, 480.0)?;
    screens(car)?;
    // The pedals hang from a box at the wall
    car.soft(part("pedal box", Look::Black), PEDALS.0, PEDALS.1, 6.0)?;
    for (y, half, low) in [(-420.0, 46.0, 560.0), (-296.0, 26.0, 520.0)] {
        let arm = Drawing::Corners(vec![
            (540.3, 688.0, 0.0),
            (540.3, 706.0, 0.0),
            (562.0, 702.0, 8.0),
            (640.0, low + 50.0, 0.0),
            (622.0, low + 40.0, 0.0),
        ]);
        car.plate(part("pedal arm", Look::Steel), Axis::Y, &[arm], y - 6.0, y + 6.0)?;
        let pad = Drawing::soft(&[(600.0, low), (612.0, low - 6.0), (662.0, low + 84.0), (650.0, low + 90.0)], 4.0);
        let arm = Drawing::sharp(&[(541.0, 687.0), (562.0, 702.3), (643.0, low + 50.0), (619.0, low + 34.0)]);
        car.shape(part("pedal pad", Look::Rubber), |shapes| {
            let pad = push(shapes, Axis::Y, &[pad], y - half, y + half)?;
            let arm = push(shapes, Axis::Y, &[arm], y - 6.3, y + 6.3)?;
            less(shapes, &pad, &[arm])
        })?;
    }
    Ok(())
}

/// A flap that lies on a leaning sheet, in the side view.
struct Lid {
    from: Flat,
    way: Flat,
}

impl Lid {
    fn new(from: Flat, to: Flat) -> Self {
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        let size = dx.hypot(dz);
        Self { from, way: (dx / size, dz / size) }
    }

    fn slab(&self, along: (f64, f64), out: (f64, f64)) -> Drawing {
        let place = |a: f64, o: f64| {
            (self.from.0 + self.way.0 * a - self.way.1 * o, self.from.1 + self.way.1 * a + self.way.0 * o)
        };
        Drawing::soft(
            &[place(along.0, out.0), place(along.1, out.0), place(along.1, out.1), place(along.0, out.1)],
            1.5,
        )
    }
}

/// The screen in the middle stands on a foot that comes out of the dark band. The one of the driver stands on the dash,
/// under a small hood.
fn screens(car: &mut Car) -> Result<()> {
    let (half, low) = (DISPLAY.0 / 2.0, 1_046.0);
    let outline =
        |less: f64| Drawing::rectangle((-half + less, low + less), (half - less, low + DISPLAY.1 - less), 14.0 - less);
    let (rear, front) = (921.0, 935.0);
    car.shape(part("screen foot", Look::Black), |shapes| {
        let foot =
            vec![(903.3, 1_038.0, 0.0), (rear - 0.3, 1_050.0, 0.0), (rear - 0.3, 1_073.0, 0.0), (903.3, 1_073.0, 0.0)];
        long(shapes, foot, (-150.0, 150.0), 3.0)
    })?;
    car.shape(part("centre screen body", Look::Black), |shapes| {
        let body = push(shapes, Axis::X, &[outline(0.0)], rear, front)?;
        round(shapes, &body, 5.0, |p| (p.x - rear).abs() < 1e-6)
    })?;
    car.plate(part("centre screen", Look::Screen), Axis::X, &[outline(3.0)], front + 0.1, front + 2.6)?;
    let y = COLUMN[2].1;
    // It follows the slope of the dash below it
    let top = |x: f64| 1_138.0 - (x - 800.0) * 32.5 / 120.0 + 0.3;
    car.shape(part("driver screen body", Look::Black), |shapes| {
        let body = vec![
            (826.0, top(826.0), 0.0),
            (852.0, top(852.0), 0.0),
            (852.0, 1_244.0, 0.0),
            (876.0, 1_250.0, 2.0),
            (872.0, 1_258.0, 4.0),
            (838.0, 1_254.0, 14.0),
        ];
        long(shapes, body, (y - 152.0, y + 152.0), 1.8)
    })?;
    let small = Drawing::rectangle((y - 146.0, 1_130.0), (y + 146.0, 1_241.0), 10.0);
    car.plate(part("driver screen", Look::Screen), Axis::X, &[small], 852.1, 854.6)
}

/// The console begins under the dash, so that both are one form, and goes on between the seats.
fn console(car: &mut Car) -> Result<()> {
    let (y, stand, carpet) = (88.0, FLOOR.1 + 38.2, FLOOR.1 + 12.4);
    let knee = |z: f64| KNEE[1].0 + (z - KNEE[1].1) * (KNEE[0].0 - KNEE[1].0) / (KNEE[0].1 - KNEE[1].1) + 0.4;
    let side = vec![
        (knee(826.0), carpet, 0.0),
        (1_148.0, carpet, 0.0),
        (1_148.0, stand, 0.0),
        (1_640.0, stand, 9.0),
        (1_640.0, 742.0, 9.0),
        (1_380.0, 742.0, 4.0),
        (1_376.0, 730.0, 4.0),
        (1_010.0, 716.0, 60.0),
        (knee(890.0) + 14.0, 882.0, 12.0),
        (knee(882.0), 882.0, 0.0),
        (knee(826.0), 826.0, 0.0),
    ];
    let cups = [1_190.0, 1_290.0];
    car.shape(part("console", Look::Trim), |shapes| {
        let whole = push(shapes, Axis::Y, &[Drawing::Corners(side)], -y, y)?;
        let mut rooms = vec![crate::solids::cube(shapes, (1_390.0, -y + 8.0, 560.0), (1_632.0, y - 8.0, 760.0))?];
        rooms.push(crate::solids::cube(shapes, (940.0, -y + 8.0, 520.0), (1_110.0, y + 20.0, 640.0))?);
        for x in cups {
            rooms.push(bar(shapes, at(x, 0.0, 620.0), at(x, 0.0, 760.0), 44.0)?);
        }
        less(shapes, &whole, &rooms)
    })?;
    for x in cups {
        car.tube(part("cup holder", Look::Rail), at(x, 0.0, 620.2), at(x, 0.0, 721.0), 43.6, 40.0)?;
    }
    car.shape(part("console lid", Look::Leather), |shapes| {
        let lid = Drawing::rectangle((1_386.0, 1.0 - y), (1_638.0, y - 1.0), 16.0);
        let lid = push(shapes, Axis::Z, &[lid], 742.2, 780.0)?;
        round(shapes, &lid, 12.0, |p| p.z > 779.9)
    })?;
    let slope = Lid::new((1_048.0, 717.45), (1_376.0, 730.0));
    for (from, to) in [(-82.0, -3.0), (3.0, 82.0)] {
        car.plate(part("phone pad", Look::Rubber), Axis::Y, &[slope.slab((0.0, 88.0), (0.3, 3.6))], from, to)?;
    }
    Ok(())
}

/// The highest place at which the flat end of a rod stays under a skin that goes over it.
fn under(level: f64, (x, y): Flat, radius: f64) -> Result<f64> {
    let rim = (0..8).map(|i| f64::from(i) * std::f64::consts::FRAC_PI_4);
    rim.map(|a| meet(cabin, &ray(at(x + radius * a.cos(), y + radius * a.sin(), 1_500.0), Vec3::Z), level).map(|p| p.z))
        .try_fold(f64::MAX, |low, z| z.map(|z| low.min(z - 0.1)))
}

/// Headliner, visors, mirror, lamps and handles.
fn head(car: &mut Car) -> Result<()> {
    let level = (-52.0, -56.0);
    let rays = |u: f64, v: f64| ray(at(1_000.0 + 2_780.0 * u, 668.0 * (2.0 * v - 1.0), 1_500.0), Vec3::Z);
    // It reaches from the windscreen to the frame of the tailgate, and at its sides to the covers of the pillars and of
    // the roof
    let right = [
        (1_012.0, 596.0, 40.0),
        (1_074.0, 611.8, 0.0),
        (1_173.0, 624.0, 0.0),
        (1_326.8, 624.0, 0.0),
        (1_326.8, 580.0, 0.0),
        (3_561.8, 580.0, 0.0),
        (3_561.8, 658.4, 0.0),
        (3_768.6, 631.4, 0.0),
    ];
    let left = right.iter().rev().map(|(x, y, r)| (*x, -y, *r));
    let outline = [
        Drawing::Corners(right.iter().copied().chain(left).collect()),
        Drawing::rectangle((1_440.0, -440.0), (3_120.0, 440.0), 60.0),
    ];
    let made = cut_of(&mut car.shapes, cabin, level, &rays, Axis::Z, &outline, (1_540.0, 1_900.0))?;
    let beam = crate::pillars::header_space(&mut car.shapes)?;
    let made = less(&car.shapes, &made, &[beam])?;
    car.add(part("headliner", Look::Cloth), &made)?;
    car.both(|car| {
        // The visor hangs just below the lowest place of the headliner over it, on two pins
        let top = under(level.1, (1_110.0, 480.0), 1.0)? - 2.0;
        car.soft(part("sun visor", Look::Cloth), (1_110.0, 110.0, top - 14.0), (1_260.0, 480.0, top), 6.0)?;
        for y in [150.0, 440.0] {
            let place = (1_124.0, y);
            let pin = |z: f64| at(place.0, place.1, z);
            car.rod(part("visor hinge", Look::Trim), pin(top + 0.2), pin(under(level.1, place, 6.0)?), (6.0, 6.0))?;
        }
        for x in [1_360.0, 2_200.0] {
            let place = |x: f64, z: f64| at(x, 556.0, z);
            let [near, far] = [x, x + 180.0].map(|x| under(level.1, (x, 556.0), 4.0));
            let path = [place(x, near?), place(x, 1_674.0), place(x + 180.0, 1_674.0), place(x + 180.0, far?)];
            car.hose(part("grab handle", Look::Trim), &path, 8.0, 24.0)?;
        }
        let corners = [(1_352.0, 42.0), (1_352.0, 108.0), (1_398.0, 42.0), (1_398.0, 108.0)];
        let top = corners.iter().try_fold(f64::MAX, |low, place| under(level.1, *place, 2.0).map(|z| low.min(z)))?;
        car.soft(part("reading lamp", Look::Beam), (1_350.0, 40.0, top - 9.0), (1_400.0, 110.0, top), 2.0)
    })?;
    // The mirror hangs behind the windscreen from a round foot that is glued to it, on a ball
    let screen = |y: f64, z: f64, level: f64| meet(cabin, &ray(at(1_100.0, y, z), -Vec3::X), level);
    let root = screen(0.0, 1_650.0, -6.3)?;
    let inward = -square_to(cabin, root);
    car.rod(part("mirror foot", Look::Black), root, root + inward * 8.0, (17.0, 14.0))?;
    let ball = root + inward * (8.2 + 9.0);
    car.spin(
        part("mirror ball", Look::Rail),
        ball,
        Vec3::Z,
        &Drawing::Corners(vec![(0.0, -9.0, 0.0), (9.0, -9.0, 9.0), (9.0, 9.0, 9.0), (0.0, 9.0, 0.0)]),
    )?;
    let top = ball.z - 24.0;
    car.rod(part("mirror arm", Look::Black), ball - Vec3::Z * 9.2, at(ball.x, 0.0, top + 0.2), (4.0, 4.0))?;
    let (front, back) = (ball.x - 13.0, ball.x + 13.0);
    car.soft(part("inner mirror", Look::Black), (front, -128.0, top - 72.0), (back, 128.0, top), 9.0)?;
    let glass = Drawing::rectangle((-122.0, top - 66.0), (122.0, top - 6.0), 22.0);
    car.plate(part("mirror glass", Look::Bright), Axis::X, &[glass], back + 0.2, back + 2.5)
}
