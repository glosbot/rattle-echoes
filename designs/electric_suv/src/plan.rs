// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Every size that more than one part needs, in millimetres. x runs to the rear, y to the right, z upward; the front axle
//! is at x = 0, the ground at z = 0.

/// The foremost point of the body.
pub const NOSE: f64 = -850.0;
/// The rearmost point of the body.
pub const TAIL: f64 = 4_080.0;
/// Half of the width of the tailgate below the line around the car.
pub const TAIL_HALF: f64 = 690.0;
/// The finished car: its length from bumper to bumper, its width over the cladding of the wheel arches, without the
/// mirrors, and its height from the ground to the middle of the glass roof. The forms make these sizes; the test of the whole car
/// measures its parts against them, to two millimetres.
pub const SIZE: (f64, f64, f64) = (4_930.0, 2_002.0, 1_818.0);
/// Half of the width of the body at its shoulder.
pub const SIDE: f64 = 962.0;
/// Half of the width over the wings, the widest place of the panels.
pub const FLARE: f64 = 988.1;
/// The front axle.
pub const FRONT: f64 = 0.0;
/// The rear axle.
pub const REAR: f64 = 3_060.0;
/// The height of the belt over the front axle: the windows begin there.
pub const BELT: f64 = 1_234.0;
/// The middle of the wheels is so high.
pub const WHEEL: f64 = 432.0;
/// The radius of the opening around a wheel.
pub const ARCH: f64 = 493.0;
/// The outer edge of the cladding around that opening, as a radius.
pub const EDGE: f64 = 546.0;
/// The upper edge of the front bumper, at the sides, and of the rear one.
pub const SHELF: (f64, f64) = (884.0, 900.0);
/// The height of the line of light.
pub const LIGHT: f64 = 13.0;
/// So far it runs beyond the lamps along the shoulder, while it tapers.
pub const TAPER: f64 = 85.0;
/// The arch over the front bumper and the one below the rear band: how high each is at the sides, one metre from the
/// middle of the car, and how much higher in the middle. Both are pieces of a circle.
pub const ARCHES: ((f64, f64), (f64, f64)) = ((SHELF.0, 32.0), (966.0, 28.0));
/// The heights of the lower body: here ends the colour of a bumper, here the sill, and here all of it.
pub const BEAM: (f64, f64, f64) = (700.0, 480.0, 335.0);
/// The front ends of the front door and of the rear door, and the rear end of the rear door.
pub const DOORS: (f64, f64, f64) = (616.0, 1_640.0, 2_672.0);
/// The space between two panels.
pub const GAP: f64 = 4.0;
/// The thickness of a painted panel.
pub const SHEET: f64 = 2.0;

// The battery.

/// The cells of the battery stand between these places along the car.
pub const PACK: (f64, f64) = (690.0, 2_390.0);
/// Half of the width between the side walls of the battery.
pub const PACK_HALF: f64 = 680.0;
/// Rows of modules along the car; there are two in each row.
pub const MODULE_ROWS: usize = 6;
/// Rows of cells in a module, and cells in each row.
pub const CELLS: (usize, usize) = (6, 13);
/// The diameter and the height of a cell.
pub const CELL: (f64, f64) = (46.0, 95.0);
/// Lower and upper face of the closed battery.
pub const PACK_HEIGHT: (f64, f64) = (296.0, 432.0);

// Wheels, axles and drive.

/// The middle of a wheel is so far from the middle of the car.
pub const TRACK: f64 = 840.0;
/// The radius and the width of a tyre.
pub const TYRE: (f64, f64) = (432.0, 276.0);
/// The rails of the front and rear end: inner and outer side, lower and upper face.
pub const RAIL: ((f64, f64), (f64, f64)) = ((385.0, 455.0), (478.0, 560.0));
/// The axis of a motor beside and above the axis of its wheels.
pub const MOTOR: (f64, f64) = (150.0, 48.0);
/// The teeth of the four gears between a motor and its wheels, in the order of the power.
pub const TEETH: [usize; 4] = [20, 60, 22, 74];
/// A tooth and its gap take this times pi along the pitch circle.
pub const MODULE: f64 = 2.5;
/// The radius of a brake disc.
pub const DISC: f64 = 186.0;
/// The axis of the lower arms at the subframe: distance from the middle and height.
pub const PIVOT: (f64, f64) = (468.0, 316.0);
/// The axis of the upper arms at their carrier.
pub const UPPER_PIVOT: (f64, f64) = (492.0, 634.0);
/// The ball joints of a front wheel, the lower one and the upper one: behind the axle, from the middle, height. The wheel
/// is steered about the line through both: it leans inward and backward, goes through the middle of the outer joint of
/// the half shaft, and meets the ground close to the middle of the tyre.
pub const JOINTS: [(f64, f64, f64); 2] = [(-11.0, 736.0, 306.0), (17.7, 685.0, 634.0)];
/// The same at the rear, where nothing is steered.
pub const REAR_JOINTS: [(f64, f64, f64); 2] = [(0.0, 700.0, 306.0), (0.0, 690.0, 634.0)];
/// The bearing of a wheel: its ends across the car and its radius.
pub const BEARING: ((f64, f64), f64) = ((752.0, 792.0), 45.0);
/// The middle of the outer joint of a half shaft.
pub const DRIVE_JOINT: f64 = 716.4;
/// The joint of a tie rod at the knuckle: behind the axle, from the middle of the car and above the axle.
pub const STEER: (f64, f64, f64) = (-130.0, 738.0, RACK.1 - WHEEL);
/// The two screws of a caliper: behind the axle, and as far above it as below.
pub const CALIPER: (f64, f64) = (150.0, 52.0);
/// The air springs stand so far from the middle, between these heights.
pub const SPRING: (f64, (f64, f64)) = (547.0, (690.0, 884.0));
/// The rack and the tie rods lie so far before an axle, and so high.
pub const RACK: (f64, f64) = (190.0, 440.0);
/// The housing of the rack ends so far from the middle.
pub const RACK_HOUSING: f64 = 262.0;
/// The rack moves so far to each side.
pub const RACK_TRAVEL: f64 = 56.0;
/// A wheel goes so far down and up from its place in the drawing.
pub const TRAVEL: (f64, f64) = (-70.0, 45.0);
/// The four screws of a skid plate, seen from the front: across the car and up. The upper two reach the bumper beam, the
/// lower two a bracket below it.
pub const SKID_SCREWS: [(f64, f64); 4] = [(-418.0, 474.0), (418.0, 474.0), (-376.0, 400.0), (376.0, 400.0)];
/// The eye of a driver on the left, for the lines of sight.
pub const EYE: (f64, f64, f64) = (1_530.0, -390.0, 1_440.0);
/// What the middle of each outer mirror shows to that eye: a place on the road 20 m behind the car, beside its way. The
/// distance from the middle of the car is that on both sides.
pub const BEHIND: (f64, f64, f64) = (24_000.0, 1_900.0, 1_000.0);
/// The middle of the steering wheel.
pub const STEERING_WHEEL: (f64, f64, f64) = (1_040.0, -390.0, 1_000.0);
/// The corners of the steering column, from the rack to the dash.
pub const COLUMN: [(f64, f64, f64); 3] = [(-190.0, -250.0, 494.0), (330.0, -330.0, 700.0), (700.0, -390.0, 880.0)];
/// The tube across the car behind the dash: its place along the car, its height and its radius.
pub const CROSS_TUBE: (f64, f64, f64) = (640.0, 1_000.0, 26.0);
/// The nuts of a wheel, and how far they are from its middle.
pub const NUTS: (usize, f64) = (6, 60.0);

// The body.

/// Lower and upper face of the floor of the cabin.
pub const FLOOR: (f64, f64) = (446.0, 449.0);
/// Lower and upper face of the floor over the rear axle.
pub const REAR_FLOOR: (f64, f64) = (720.0, 723.0);
/// Where the seats stand: the beams across the floor.
pub const SEAT_BARS: [f64; 4] = [1_200.0, 1_560.0, 2_130.0, 2_390.0];
/// The front end of the front rails, and the front face of the rear end panel, where the rear rails and the floor end.
pub const RAIL_ENDS: (f64, f64) = (-674.0, 3_934.0);
/// The door over the charge port, in the side view.
pub const CHARGE_DOOR: ((f64, f64), (f64, f64)) = ((478.0, 921.0), (614.0, 1_037.0));

// The cabin.

/// The front seats: the middle of each from the middle of the car, and half of its width.
pub const SEAT: (f64, f64) = (390.0, 262.0);
/// Places for people.
pub const SEATS: u32 = 5;
/// The screen in the middle: its width and its height.
pub const DISPLAY: (f64, f64) = (380.0, 226.0);
/// The tub under the bonnet: its ends along the car, half of its width, its floor and its rim.
pub const TUB: ((f64, f64), f64, (f64, f64)) = ((-560.0, 300.0), 440.0, (722.0, 1_040.0));

/// The lowest place under the car, the lower face of its skid plates.
pub const SKID: f64 = 276.0;

/// The piece of ground on which the car stands: its middle along the car, its radius and how thick it is.
pub const GROUND: (f64, f64, f64) = (1_600.0, 7_500.0, 120.0);
