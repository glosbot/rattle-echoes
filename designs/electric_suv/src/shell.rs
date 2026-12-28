// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lower half of the body: rails, floor, sills, towers, wheel houses and both ends. The pillars and the roof stand in
//! `pillars.rs`.

use crate::drawing::{Axis, Drawing, Flat, at};
use crate::ends::{BOLT_HOLE, skid_bolts};
use crate::form::{Form, body, front_floor, rear_floor, sides};
use crate::kit::{Car, Stage, Tag, tag};
use crate::looks::Look;
use crate::panels::{UNDER, cut_of};
use crate::plan::{
    BEAM, COLUMN, CROSS_TUBE, FLOOR, FRONT, RAIL, RAIL_ENDS, REAR, REAR_FLOOR, SKID_SCREWS, SPRING, WHEEL,
};
use crate::skin::{BACK, End, FACE, meet, panel, ray};
use crate::solids::{bar, cube, less, one, push};
use echoes_kernel::{Body, Result, Shapes, Vec3};

/// The wheel houses: radius around the axle, and their inner side.
pub const HOUSE: (f64, f64) = (516.0, 616.0);
/// So thick is the sheet of the wheel houses.
pub const HOUSE_SHEET: f64 = 2.5;
/// The opening in the inner side of a wheel house: from the middle of the axle to the front and to the rear, and its upper
/// edge.
const OPENING: (Flat, f64) = ((-262.0, 262.0), 690.0);
/// A front wheel turns into two pockets in the wall: their radius around the axle, how far they go in, and the tongue of the
/// wall between them, in front of the tower of the spring: half of its length at the wall and behind.
const POCKET: (f64, f64, Flat) = (474.0, 482.5, (62.0, 116.0));
/// The openings of a front pocket for the anti-roll bar: how far they reach from the axle, and their upper edge.
const BAR_OPENING: Flat = (352.0, 476.0);
/// The corners of a tower are cut off beside the tongue: half of its length outside, and from where.
const CORNER: Flat = (58.0, 566.0);
/// Half of the length of the opening in the rear floor for the tower of the spring.
const TOWER: f64 = 114.0;
/// The inner side and the top of the sill.
pub const SILL: (f64, f64) = (716.0, 574.0);
/// The lamp cross member, which carries the lock of the bonnet.
pub const LOCK: (Flat, Flat) = ((-672.0, 960.0), (-622.0, 1_000.0));
/// The inner side of the feet of the end pillars.
pub const TAIL_SIDE: f64 = 742.0;
/// The lower and the upper side of the sill under the tailgate.
pub const TAIL_SILL: (f64, f64) = (834.0, 897.0);
/// The lips on the wheel houses lie so far inside of the skin, behind the panels and the skirts of the bumpers.
const LIP: (f64, f64) = (-12.5, -15.0);
/// The wall between the cabin and the front.
pub const WALL: f64 = 480.0;
/// The hinge pillar stands behind the front wall, from here on.
pub const HINGES: (f64, f64) = (556.0, 792.0);
/// The upper member of the front, from the front wall over the wheel house to the lamp cross member: its two sides and its
/// lower and upper face.
pub const UPPER: (Flat, Flat) = ((626.0, 670.0), (951.0, 1_000.0));
/// The end pillar stands on its foot at this height, and the foot on the end of the frame.
pub const TAIL_FOOT: (f64, f64) = (RAIL.1.1, 900.0);
/// The shelf beside the boot lies on the side panel, over the wheel house.
pub const SIDE_SHELF: (f64, f64) = (1_000.0, 1_003.0);

fn part(name: &'static str) -> Tag {
    tag(name, Look::Bare, Stage::Shell, 0)
}

/// Everything of the body that carries.
pub fn build(car: &mut Car) -> Result<()> {
    floor(car)?;
    ends(car)?;
    car.both(|car| {
        rails(car)?;
        towers(car)?;
        front_side(car)?;
        rear_side(car)
    })?;
    crate::pillars::build(car)
}

/// A box with one hollow room along an axis.
fn hollow(low: Flat, high: Flat, wall: f64) -> [Drawing; 2] {
    let inner = ((low.0 + wall, low.1 + wall), (high.0 - wall, high.1 - wall));
    [Drawing::rectangle(low, high, 8.0), Drawing::rectangle(inner.0, inner.1, 5.0)]
}

fn floor(car: &mut Car) -> Result<()> {
    let plate = Drawing::rectangle((559.0, -SILL.0), (2_482.0, SILL.0), 0.0);
    car.plate(part("floor panel"), Axis::Z, &[plate], FLOOR.0, FLOOR.1)?;
    let beam = hollow((562.0, 408.0), (640.0, FLOOR.0), 3.0);
    car.plate(part("front floor beam"), Axis::Y, &beam, -790.0, 790.0)?;
    for x in crate::plan::SEAT_BARS {
        let z = FLOOR.1;
        let hat = Drawing::sharp(&[
            (x - 45.0, z),
            (x - 27.0, z),
            (x - 27.0, z + 35.0),
            (x + 27.0, z + 35.0),
            (x + 27.0, z),
            (x + 45.0, z),
            (x + 45.0, z + 3.0),
            (x + 30.0, z + 3.0),
            (x + 30.0, z + 38.0),
            (x - 30.0, z + 38.0),
            (x - 30.0, z + 3.0),
            (x - 45.0, z + 3.0),
        ]);
        car.plate(part("seat cross member"), Axis::Y, &[hat], -684.0, 684.0)?;
    }
    // The wall before the feet, with a hole for the steering column.
    let bent = |points: &[Flat]| Drawing::sharp(points);
    let front = [
        (WALL, 1_150.0),
        (WALL, 602.0),
        (556.0, FLOOR.0),
        (559.0, FLOOR.0 + 3.0),
        (WALL + 3.0, 603.0),
        (WALL + 3.0, 1_150.0),
    ];
    car.shape(part("firewall"), |shapes| {
        let body = push(shapes, Axis::Y, &[bent(&front)], -HOUSE.1, HOUSE.1)?;
        let [_, low, high] = COLUMN.map(|(x, y, z)| at(x, y, z));
        let hole = bar(shapes, low, high, 32.0)?;
        less(shapes, &body, &[hole])
    })?;
    let middle = |x: f64| {
        COLUMN.map(|(a, b, c)| at(a, b, c))[1]
            + (at(COLUMN[2].0, COLUMN[2].1, COLUMN[2].2) - at(COLUMN[1].0, COLUMN[1].1, COLUMN[1].2))
                * ((x - COLUMN[1].0) / (COLUMN[2].0 - COLUMN[1].0))
    };
    let gasket = Drawing::soft(&[(11.2, -14.0), (31.0, -14.0), (31.0, 14.0), (11.2, 14.0)], 2.0);
    let way = (middle(700.0) - middle(330.0)).unit().unwrap_or(Vec3::X);
    car.spin(tag("column gasket", Look::Rubber, Stage::Shell, 0), middle(WALL + 1.5), way, &gasket)?;
    let (low, high) = REAR_FLOOR;
    let riser = [
        (2_482.0, FLOOR.0),
        (2_500.0, FLOOR.0),
        (2_621.0, low),
        (2_660.0, low),
        (2_660.0, high),
        (2_619.0, high),
        (2_498.0, FLOOR.1),
        (2_482.0, FLOOR.1),
    ];
    car.plate(part("rear seat riser"), Axis::Y, &[bent(&riser)], -HOUSE.1, HOUSE.1)?;
    // It reaches from wheel house to wheel house, around the towers of the springs
    let half = [
        (2_660.0, HOUSE.1),
        (REAR - TOWER, HOUSE.1),
        (REAR - TOWER, 443.0),
        (REAR + TOWER, 443.0),
        (REAR + TOWER, HOUSE.1),
        (RAIL_ENDS.1, HOUSE.1),
    ];
    let boot = [
        bent(&half.iter().map(|(x, y)| (*x, -y)).chain(half.iter().rev().copied()).collect::<Vec<Flat>>()),
        Drawing::rectangle((3_512.0, -368.0), (3_888.0, 368.0), 20.0),
    ];
    car.plate(Tag { look: Look::Frame, ..part("rear floor") }, Axis::Z, &boot, low, high)?;
    let well = (
        Drawing::rectangle((3_516.0, -364.0), (3_884.0, 364.0), 18.0),
        Drawing::rectangle((3_519.0, -361.0), (3_881.0, 361.0), 15.0),
    );
    car.shape(Tag { look: Look::Frame, ..part("floor well") }, |shapes| {
        let rim = Drawing::rectangle((3_500.0, -380.0), (3_900.0, 380.0), 24.0);
        let wall = push(shapes, Axis::Z, &[well.0.clone(), well.1.clone()], 502.0, high + 3.0)?;
        let floor = push(shapes, Axis::Z, std::slice::from_ref(&well.0), 500.0, 503.0)?;
        let rim = push(shapes, Axis::Z, &[rim, well.1.clone()], high, high + 3.0)?;
        one(shapes, &[wall, floor, rim])
    })
}

/// A bumper beam and what carries it. The beam follows the bumper before it: `levels` are its front and its rear face,
/// that far inside of the skin.
struct Bumper {
    end: End,
    skin: Form,
    levels: (f64, f64),
    /// Its upper edge.
    high: f64,
    beam: &'static str,
    crash_box: &'static str,
    /// Its crash boxes begin here.
    from: f64,
}

/// The skirt, the skid plate and the ends of its bolts take the first 26 mm inside of the skin.
const BUMPERS: [Bumper; 2] = [
    Bumper {
        end: FACE,
        skin: front_floor,
        levels: (-28.0, -64.0),
        high: 542.0,
        beam: "front bumper beam",
        crash_box: "front crash box",
        from: RAIL_ENDS.0,
    },
    Bumper {
        end: BACK,
        skin: rear_floor,
        levels: (-28.0, -62.0),
        high: 566.0,
        beam: "rear bumper beam",
        crash_box: "rear crash box",
        from: RAIL_ENDS.1 + 3.0,
    },
];

/// The lower face of the bumper beams.
const BEAM_LOW: f64 = 446.0;

impl Bumper {
    /// A piece between two levels inside of the bumper, seen from the front.
    fn piece(&self, shapes: &mut Shapes, levels: (f64, f64), outline: Drawing) -> Result<Body> {
        let ((y0, z0), (y1, z1)) = outline.bounds();
        let rays = |u: f64, v: f64| self.end.straight(y0 - 4.0 + (y1 - y0 + 8.0) * u, z0 - 4.0 + (z1 - z0 + 8.0) * v);
        let ahead = self.end.start + self.end.ahead * 400.0;
        let zone = (ahead.min(self.end.start), ahead.max(self.end.start));
        cut_of(shapes, self.skin, levels, &rays, Axis::X, &[outline], zone)
    }

    /// The beam has two hollow rooms, one over the other. The upper one reaches further to the sides, over the openings
    /// for towing.
    fn beam(&self, shapes: &mut Shapes) -> Result<Body> {
        let ((near, far), wall) = (self.levels, 4.0);
        let (low, web, wide, narrow) = (BEAM_LOW, 508.0, 600.0, 505.0);
        let outline = Drawing::sharp(&[
            (-narrow, low),
            (narrow, low),
            (narrow, web),
            (wide, web),
            (wide, self.high),
            (-wide, self.high),
            (-wide, web),
            (-narrow, web),
        ]);
        let room = |half: f64, z0: f64, z1: f64| Drawing::rectangle((-half - 8.0, z0), (half + 8.0, z1), 3.0);
        let solid = self.piece(shapes, (near, far), outline)?;
        let inside = (near - wall, far + wall);
        let rooms = [
            self.piece(shapes, inside, room(narrow, low + wall, web - wall))?,
            self.piece(shapes, inside, room(wide, web + wall, self.high - wall))?,
        ];
        let solid = less(shapes, &solid, &rooms)?;
        let bores = self.bores(shapes, true)?;
        less(shapes, &solid, &bores)
    }

    /// The holes for the screws of the skid plate, either those in the beam or those in the brackets below it.
    fn bores(&self, shapes: &mut Shapes, in_beam: bool) -> Result<Vec<Body>> {
        let mut bores = Vec::new();
        for ((_, z), screw) in skid_bolts(self.skin, self.end)? {
            if (z > BEAM_LOW) == in_beam {
                let (from, to) = (screw.from - screw.way * 20.0, screw.from - screw.way * 40.0);
                bores.push(bar(shapes, from, to, BOLT_HOLE)?);
            }
        }
        Ok(bores)
    }

    /// The box between a rail and the beam, on the right side; its end lies on the rear face of the beam.
    fn crash_box(&self, shapes: &mut Shapes) -> Result<Body> {
        let ((near, far), (low, high)) = RAIL;
        let folded = hollow((near + 4.0, low + 5.0), (far - 4.0, high - 5.0), 3.0);
        let long = push(shapes, Axis::X, &folded, self.from, self.from + self.end.ahead * 70.0)?;
        let beyond =
            self.piece(shapes, (0.0, self.levels.1 - 0.5), Drawing::rectangle((near, low), (far, high), 0.0))?;
        less(shapes, &long, &[beyond])
    }
}

/// Beams and panels at the front and the rear end.
fn ends(car: &mut Car) -> Result<()> {
    let alloy = |name| tag(name, Look::Alloy, Stage::Shell, 0);
    for bumper in &BUMPERS {
        // Dark, since one looks at it through the opening for the air
        car.shape(Tag { look: Look::Frame, ..alloy(bumper.beam) }, |shapes| bumper.beam(shapes))?;
        // The lower screws of the skid plate go into brackets that hang on its lower side
        for (y, z) in SKID_SCREWS.into_iter().filter(|(_, z)| *z < BEAM_LOW) {
            let outline = Drawing::rectangle((y - 24.0, z - 18.0), (y + 24.0, BEAM_LOW), 0.0);
            let bracket = tag("skid plate bracket", Look::Frame, Stage::Shell, 0);
            car.shape(bracket, |shapes| {
                let plate = bumper.piece(shapes, (bumper.levels.0, bumper.levels.0 - 6.0), outline)?;
                let bores = bumper.bores(shapes, false)?;
                less(shapes, &plate, &bores)
            })?;
        }
    }
    // It closes the ends of both sides of the boot, too; between them lies the sill of the tailgate
    let half = [
        (690.0, 470.0),
        (TAIL_SIDE, 560.0),
        (TAIL_SIDE, SIDE_SHELF.1),
        (SIDE_PANEL.0, SIDE_SHELF.1),
        (443.0, TAIL_SILL.0),
    ];
    let left = half.iter().rev().map(|(y, z)| (-y, *z));
    let back = [Drawing::sharp(&half.iter().copied().chain(left).collect::<Vec<Flat>>())];
    // Dark, since one sees it through the gaps at the rear
    car.shape(Tag { look: Look::Frame, ..part("rear end panel") }, |shapes| {
        let panel = push(shapes, Axis::X, &back, RAIL_ENDS.1, RAIL_ENDS.1 + 3.0)?;
        let beyond = crate::pillars::beyond_tail(shapes, 0.3)?;
        less(shapes, &panel, &[beyond])
    })?;
    // It lies on the front wall and before both hinge pillars
    let cowl = hollow((WALL + 3.0, 1_066.0), (HINGES.0, 1_146.0), 3.0);
    car.shape(part("cowl beam"), |shapes| {
        let beam = push(shapes, Axis::Y, &cowl, -834.0, 834.0)?;
        let pillars = crate::pillars::front_spaces(shapes, 0.25)?;
        less(shapes, &beam, &pillars)
    })?;
    let (x, z, radius) = CROSS_TUBE;
    let alloy = |name| tag(name, Look::Alloy, Stage::Shell, 0);
    let end = HINGES.1 - 4.0;
    car.tube(alloy("dash cross tube"), at(x, -end, z), at(x, end, z), radius, radius - 4.0)?;
    car.both(|car| {
        let plate = Drawing::rectangle((HINGES.0 + 14.0, z - 40.0), (x + 32.0, z + 40.0), 8.0);
        car.plate(alloy("cross tube plate"), Axis::Y, &[plate], end, HINGES.1)
    })?;
    // The lock of the bonnet and the lamps are fixed to it
    let lock = hollow(LOCK.0, LOCK.1, 3.0);
    car.plate(part("bonnet lock beam"), Axis::Y, &lock, -UPPER.0.1, UPPER.0.1)?;
    for x in [2_670.0, 3_420.0] {
        car.plate(
            part("rear cross member"),
            Axis::Y,
            &hollow((x, 650.0), (x + 56.0, REAR_FLOOR.0), 3.0),
            -383.0,
            383.0,
        )?;
    }
    Ok(())
}

fn rails(car: &mut Car) -> Result<()> {
    let ((near, far), (low, high)) = RAIL;
    let profile = hollow((near, low), (far, high), 4.0);
    car.plate(Tag { look: Look::Frame, ..part("front rail") }, Axis::X, &profile, RAIL_ENDS.0, WALL)?;
    car.plate(Tag { look: Look::Frame, ..part("rear rail") }, Axis::X, &profile, 2_560.0, RAIL_ENDS.1)?;
    // Wedges carry the rails on the sloping front wall and on the riser before the rear seats
    for foot in [
        [(WALL, low), (540.3, low), (500.4, high), (WALL, high)],
        [(2_514.2, low), (2_560.0, low), (2_560.0, high), (2_550.4, high)],
    ] {
        car.plate(part("rail foot"), Axis::Y, &[Drawing::sharp(&foot)], near, far)?;
    }
    for bumper in &BUMPERS {
        let name = tag(bumper.crash_box, Look::Frame, Stage::Shell, 0);
        car.shape(name, |shapes| bumper.crash_box(shapes))?;
    }
    for x in [2_670.0, 3_420.0] {
        car.plate(part("rail riser"), Axis::Z, &hollow((x, near), (x + 56.0, far), 3.0), high, REAR_FLOOR.0)?;
    }
    // The lock beam stands on the front rails.
    let ((x0, z0), (x1, _)) = LOCK;
    let upright = Tag { look: Look::Frame, ..part("front upright") };
    car.plate(upright, Axis::Z, &hollow((x0, 470.0), (x1, 516.0), 3.0), high + 6.0, z0)?;
    let foot = Drawing::rectangle((x0, near + 15.0), (x1, 516.0), 0.0);
    car.plate(part("upright foot"), Axis::Z, &[foot], high, high + 6.0)?;
    // The sill is straight: it stands behind the narrowest place of the side, inside of the edge of its cladding
    let (from, to) = (FRONT + HOUSE.0 + HOUSE_SHEET + 0.1, REAR - HOUSE.0 - HOUSE_SHEET - 0.1);
    let mut wall = f64::MAX;
    for i in 0..=40 {
        let x = from + (to - from) * f64::from(i) / 40.0;
        wall = wall.min(meet(sides, &ray(at(x, 600.0, BEAM.1 - 6.0), Vec3::Y), LIP.1 - 1.0)?.y);
    }
    let (low, high) = (FLOOR.0, SILL.1);
    let sill = [
        // Its inner side is sharp: the floor lies against it
        Drawing::Corners(vec![
            (SILL.0, low, 0.0),
            (wall - 26.0, low, 8.0),
            (wall, low + 26.0, 8.0),
            (wall, high - 18.0, 8.0),
            (wall - 18.0, high, 8.0),
            (SILL.0, high, 0.0),
        ]),
        Drawing::rectangle((721.0, low + 5.0), (776.0, high - 5.0), 6.0),
        Drawing::rectangle((781.0, low + 5.0), (836.0, high - 5.0), 6.0),
        Drawing::soft(
            &[
                (841.0, low + 5.0),
                (wall - 28.0, low + 5.0),
                (wall - 5.0, low + 28.0),
                (wall - 5.0, high - 20.0),
                (wall - 20.0, high - 5.0),
                (841.0, high - 5.0),
            ],
            5.0,
        ),
    ];
    car.shape(tag("sill", Look::Frame, Stage::Shell, 0), |shapes| push(shapes, Axis::X, &sill, from, to))
}

/// The wheel houses. Each follows the skin with its outer edge, and a lip on it closes the gap to the panels, which end
/// around the wheel at the radius `panels::UNDER`.
pub fn houses(car: &mut Car) -> Result<()> {
    let steps = 32;
    let turn = move |i: i32| (-8.0 + 196.0 * f64::from(i) / f64::from(steps)).to_radians();
    car.both(|car| {
        for (axle, name) in [(FRONT, "front wheel house"), (REAR, "rear wheel house")] {
            let arc = |radius: f64, back: bool| {
                let turns = (0..=steps).map(move |i| turn(if back { steps - i } else { i }));
                turns.map(|turn| (axle + radius * turn.cos(), WHEEL + radius * turn.sin())).collect::<Vec<Flat>>()
            };
            // Rays to the side from a ring around the axle
            let around = |from: f64, to: f64, more: f64| {
                move |u: f64, v: f64| {
                    let turn = turn(0) - more + (turn(steps) - turn(0) + 2.0 * more) * u;
                    let radius = from + (to - from) * v;
                    ray(at(axle + radius * turn.cos(), 600.0, WHEEL + radius * turn.sin()), Vec3::Y)
                }
            };
            let ring = Drawing::sharp(&[arc(HOUSE.0 + HOUSE_SHEET, false), arc(HOUSE.0, true)].concat());
            car.shape(tag(name, Look::Black, Stage::Shell, 0), |shapes| {
                let mut long = push(shapes, Axis::Y, &[ring], HOUSE.1, 1_000.0)?;
                if axle == FRONT {
                    long = room_above(shapes, &long)?;
                }
                let beyond = around(HOUSE.0 - 8.0, HOUSE.0 + 10.0, 0.06);
                let mut knives = vec![panel(shapes, body, (90.0, LIP.1 - 0.5), &[], &beyond)?];
                if axle == FRONT {
                    knives.push(crate::ends::duct_end(shapes)?);
                }
                less(shapes, &long, &knives)
            })?;
            // Its inner side is closed up to the opening for the suspension
            let ((left, right), high) = OPENING;
            let low = WHEEL + HOUSE.0 * turn(0).sin();
            let mut wall = arc(HOUSE.0, false);
            wall.extend([(axle + left, low), (axle + left, high), (axle + right, high), (axle + right, low)]);
            let name = tag("wheel house wall", Look::Black, Stage::Shell, 0);
            car.shape(name, |shapes| {
                let plate = push(shapes, Axis::Y, &[Drawing::sharp(&wall)], HOUSE.1, HOUSE.1 + HOUSE_SHEET)?;
                if axle == FRONT { pockets(shapes, &plate, low) } else { Ok(plate) }
            })?;
            let lip = around(HOUSE.0 - 3.0, UNDER - 3.0, 0.0);
            car.shape(tag("wheel house lip", Look::Black, Stage::Shell, 0), |shapes| {
                panel(shapes, body, LIP, &[], &lip)
            })?;
        }
        Ok(())
    })
}

/// The front wheel house with a pocket before and above the wheel, for when it is turned and pressed up at once.
fn room_above(shapes: &mut Shapes, house: &Body) -> Result<Body> {
    let sector = |(near, far): Flat, more: f64| {
        let place = |i: i32, radius: f64| {
            let turn = (108.0 - more + (44.0 + 2.0 * more) * f64::from(i) / 8.0).to_radians();
            (FRONT + radius * turn.cos(), WHEEL + radius * turn.sin())
        };
        let ways = (0..=8).map(|i| place(i, far)).chain((0..=8).rev().map(|i| place(i, near)));
        Drawing::sharp(&ways.collect::<Vec<Flat>>())
    };
    let (radius, to) = (HOUSE.0 + 14.0, 888.0);
    let block = sector((HOUSE.0 + 1.0, radius + HOUSE_SHEET), 0.27);
    let block = push(shapes, Axis::Y, &[block], HOUSE.1, to)?;
    let hollow = sector((HOUSE.0 - 6.0, radius), 0.0);
    let hollow = push(shapes, Axis::Y, &[hollow], HOUSE.1 + HOUSE_SHEET, to - HOUSE_SHEET)?;
    let whole = one(shapes, &[house.clone(), block])?;
    less(shapes, &whole, &[hollow])
}

/// The wall of a front wheel house with the pockets into which the wheel turns. It ends at the height `low`.
fn pockets(shapes: &mut Shapes, plate: &Body, low: f64) -> Result<Body> {
    let (radius, inside, (short, long)) = POCKET;
    let (near, far) = (inside - HOUSE_SHEET, HOUSE.1 + HOUSE_SHEET);
    // The tongue before the tower, and the same one sheet larger
    let tongue = |more: f64, y: f64| {
        let corner = HOUSE.1 - (long - short) * 0.84;
        let (short, long) = (FRONT + short + 0.6 * more, long + more);
        [(-long, y), (long, y), (long, corner), (short, HOUSE.1 + more), (-short, HOUSE.1 + more), (-long, corner)]
    };
    let own = push(shapes, Axis::Z, &[Drawing::sharp(&tongue(0.0, 300.0))], 100.0, 1_100.0)?;
    let around = push(shapes, Axis::Z, &[Drawing::sharp(&tongue(HOUSE_SHEET, 200.0))], 0.0, 1_200.0)?;
    let below = cube(shapes, (-700.0, 300.0, -200.0), (700.0, 800.0, low))?;
    let middle = (FRONT, WHEEL);
    let pocket = push(shapes, Axis::Y, &[Drawing::circle(middle, radius + HOUSE_SHEET)], near, HOUSE.1 + 1.0)?;
    let pocket = less(shapes, &pocket, &[own, below])?;
    let hollow = push(shapes, Axis::Y, &[Drawing::circle(middle, radius)], inside, far + 5.0)?;
    let hollow = less(shapes, &hollow, &[around])?;
    let ((left, right), high) = OPENING;
    let opening = cube(shapes, (FRONT + left, near - 5.0, 0.0), (FRONT + right, far + 5.0, high))?;
    let (reach, top) = BAR_OPENING;
    let bar = cube(shapes, (FRONT, near - 5.0, 0.0), (FRONT + reach, 520.0, top))?;
    let wall = one(shapes, &[plate.clone(), pocket])?;
    less(shapes, &wall, &[hollow, opening, bar])
}

fn towers(car: &mut Car) -> Result<()> {
    let (y, (_, high)) = SPRING;
    // The side stands on the rail; in the rear it lies against the side panel of the boot
    let (near, far) = (SIDE_PANEL.1, HOUSE.1);
    for axle in [FRONT, REAR] {
        car.made(Tag { look: Look::Frame, ..part("strut tower") }, "strut tower", at(axle, 0.0, 0.0), |shapes| {
            let (short, corner) = CORNER;
            let top = [(-112.0, near), (112.0, near), (112.0, corner), (short, far), (-short, far), (-112.0, corner)];
            let top = [Drawing::sharp(&top), Drawing::circle((0.0, y), 13.0)];
            let top = push(shapes, Axis::Z, &top, high, high + 5.0)?;
            let side = Drawing::rectangle((-112.0, RAIL.1.1), (112.0, high + 5.0), 0.0);
            let side = push(shapes, Axis::Y, &[side], near, 453.0)?;
            let mut bodies = vec![top, side];
            for x in [-112.0, 108.0] {
                let (edge, foot) = (corner - 2.0, corner + 238.0);
                let rib = [Drawing::sharp(&[(450.0, 690.0), (edge, foot), (edge, high + 2.0), (450.0, high + 2.0)])];
                bodies.push(push(shapes, Axis::X, &rib, x, x + 4.0)?);
            }
            one(shapes, &bodies)
        })?;
        car.nut(tag("nut M18", Look::Steel, Stage::Shell, 0), at(axle, y, high + 5.0), Vec3::Z, 18.0, 14.0)?;
    }
    Ok(())
}

/// What joins the front wall, the tower of the spring, the wheel house and the lamp cross member on the right side.
fn front_side(car: &mut Car) -> Result<()> {
    let ((near, far), (low, high)) = UPPER;
    let lamps = LOCK.1.0;
    car.plate(
        Tag { look: Look::Frame, ..part("upper member") },
        Axis::X,
        &hollow((near, low), (far, high), 3.0),
        lamps,
        WALL,
    )?;
    let tower = SPRING.1.1 + 5.0;
    let brace = [Drawing::sharp(&[
        (490.0, tower),
        (HOUSE.1, tower),
        (HOUSE.1, low),
        (near, low),
        (near, high - 8.0),
        (596.0, high - 8.0),
    ])];
    for x in [-58.0, 54.0] {
        // Dark, since one sees it in the gap below the lamps
        let name = Tag { look: Look::Frame, ..part("tower brace") };
        car.plate(name, Axis::X, &brace, FRONT + x, FRONT + x + 4.0)?;
    }
    // The front wall goes on to the hinge pillar
    let (hinge, inner) = HINGES;
    car.shape(part("firewall side"), |shapes| {
        let across = Drawing::rectangle((HOUSE.1, 640.0), (inner, 1_100.0), 0.0);
        let along = Drawing::sharp(&[
            (WALL, 640.0),
            (524.0, SILL.1),
            (hinge + 12.0, SILL.1),
            (hinge + 12.0, 1_066.0),
            (WALL, 1_066.0),
        ]);
        let across = push(shapes, Axis::X, &[across], WALL, WALL + 3.0)?;
        let along = push(shapes, Axis::Y, &[along], inner - 3.0, inner)?;
        one(shapes, &[across, along])
    })?;
    // The wing is screwed to arms on the upper member
    for x in [-440.0, -230.0, 296.0] {
        car.shape(tag("wing bracket", Look::Frame, Stage::Shell, 0), |shapes| {
            let arm = Drawing::rectangle((x, far), (x + 36.0, 990.0), 0.0);
            let arm = push(shapes, Axis::Z, &[arm], high - 9.0, high - 5.0)?;
            let beyond = outside(shapes, body, (x - 20.0, x + 56.0), high - 7.0)?;
            less(shapes, &arm, &[beyond])
        })?;
    }
    // Before the wheel the house is held by the rail
    let ahead = FRONT - HOUSE.0 + 20.0;
    let ((_, rail), (z0, z1)) = RAIL;
    let plate = [Drawing::rectangle((rail, z0 + 6.0), (HOUSE.1, z1 - 6.0), 0.0)];
    car.plate(Tag { look: Look::Frame, ..part("wheel house brace") }, Axis::X, &plate, ahead, ahead + 3.0)
}

/// All that lies outside of the inner face of the panels at a height, between two places along the car.
fn outside(shapes: &mut Shapes, form: Form, (from, to): Flat, z: f64) -> Result<Body> {
    let rays = |u: f64, v: f64| ray(at(from + (to - from) * u, 600.0, z - 12.0 + 24.0 * v), Vec3::Y);
    panel(shapes, form, (90.0, -crate::plan::SHEET - 0.3), &[], &rays)
}

/// The boot begins so far behind the backs of the bench, which lean, at a height.
pub fn boot_front(z: f64) -> f64 {
    2_699.0 + 0.2027 * (z - REAR_FLOOR.1)
}

/// Here the cables to the rear lamps go through the side of the boot, along the car and up.
pub const LOOM: Flat = (3_900.0, 729.1);
/// The panel beside the boot, from its inner to its outer face.
pub const SIDE_PANEL: (f64, f64) = (443.0, 445.5);

/// The sides of the boot and the feet of the end pillars.
fn rear_side(car: &mut Car) -> Result<()> {
    let end = RAIL_ENDS.1;
    let (low, high) = SIDE_SHELF;
    let outline = Drawing::sharp(&[
        (boot_front(REAR_FLOOR.1), REAR_FLOOR.1),
        (LOOM.0 - 6.2, REAR_FLOOR.1),
        (LOOM.0 - 6.2, LOOM.1 + 6.2),
        (LOOM.0 + 6.2, LOOM.1 + 6.2),
        (LOOM.0 + 6.2, REAR_FLOOR.1),
        (end, REAR_FLOOR.1),
        (end, low),
        (boot_front(low), low),
    ]);
    let beside = Tag { look: Look::Frame, ..part("rear side panel") };
    car.plate(beside, Axis::Y, &[outline], SIDE_PANEL.0, SIDE_PANEL.1)?;
    // The shelf over the wheel house reaches to the rear pillar and to the end pillar
    let (x0, x1) = (crate::plan::DOORS.2 - 36.0, end);
    let shelf = Drawing::sharp(&[
        (boot_front(high), SIDE_PANEL.0),
        (x1, SIDE_PANEL.0),
        (x1, TAIL_SIDE),
        (x0 + 88.0, TAIL_SIDE),
        (x0 + 88.0, crate::pillars::PILLAR.0),
        (x0, crate::pillars::PILLAR.0),
        (x0, 700.0),
        (boot_front(high), 610.0),
    ]);
    // Its edge is seen beside the bench
    car.shape(Tag { look: Look::Frame, ..part("side shelf") }, |shapes| {
        let shelf = push(shapes, Axis::Z, &[shelf], low, high)?;
        let beyond = crate::pillars::beyond_tail(shapes, 0.3)?;
        less(shapes, &shelf, &[beyond])
    })?;
    let side = [Drawing::sharp(&[(2_732.0, high), (3_830.0, high), (3_830.0, 1_140.0), (2_732.0, 1_140.0)])];
    car.plate(Tag { look: Look::Frame, ..part("side wall") }, Axis::Y, &side, TAIL_SIDE - 2.5, TAIL_SIDE)?;
    // Arms from the shelf hold the panel of the side
    for x in [2_800.0, 3_260.0, 3_700.0] {
        car.shape(Tag { look: Look::Frame, ..part("quarter bracket") }, |shapes| {
            let arm = push(shapes, Axis::Z, &[Drawing::rectangle((x, TAIL_SIDE), (x + 40.0, 990.0), 0.0)], low, high)?;
            let beyond = outside(shapes, body, (x - 20.0, x + 60.0), low + 1.5)?;
            less(shapes, &arm, &[beyond])
        })?;
    }
    // The end pillar stands beside the end of the rail
    let arm = hollow((3_816.0, 490.0), (3_876.0, TAIL_FOOT.0), 3.0);
    car.plate(Tag { look: Look::Frame, ..part("end pillar arm") }, Axis::Y, &arm, RAIL.0.1, 806.0)?;
    let (y0, y1) = (TAIL_SIDE, 812.0);
    let ring = |less: f64| {
        Drawing::sharp(&[
            (3_812.0 + less, y0 + less),
            (3_950.0 - 2.28 * less, y0 + less),
            (3_880.0 - 0.43 * less, y1 - less),
            (3_812.0 + less, y1 - less),
        ])
    };
    car.plate(
        Tag { look: Look::Frame, ..part("end pillar foot") },
        Axis::Z,
        &[ring(0.0), ring(3.0)],
        TAIL_FOOT.0,
        TAIL_FOOT.1,
    )
}
