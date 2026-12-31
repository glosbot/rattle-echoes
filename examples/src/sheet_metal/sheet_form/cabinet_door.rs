// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The door of an electrical cabinet: louvres, dimples, bridges and collars, and punched holes for a window and a lock.

use crate::draw::{at, block, rectangle, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Corner, CornerRelief, Flange, Form, FormKind, Punch, Rule, Sheet, rows};
use echoes_kernel::{Body, Frame, Matrix, Result, Vec2, Vec3, cut, measure, moved};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "cabinet_door",
    name: "Door of an electrical cabinet",
    about: "The door is punched and pressed while flat: louvres in two fields let the air through and keep dripping water \
            out, dimples sink the screws of the hinges, bridges behind the door hold cable ties, and collars carry the \
            threads for the plate of the lock. Then its four sides are bent back.",
    look_at: "Open and shut the door, and change the number and the height of the louvres. Turn it round to see the \
              bridges and the collars on its back.",
    variants: &["louvre, bead, dome, bridge, dimple, collar", "punches, one by one and in rows"],
    settings: &[
        Setting::angle("open", "How far the door is open", 35.0, 0.0, 100.0),
        Setting::count("louvres", "Louvres in each field", 4, 2, 5),
        Setting::length("rise", "Height of the louvres", 5.0, 3.0, 7.0),
        Setting::length("side", "Depth of the bent sides", 16.0, 12.0, 20.0),
    ],
    build,
};

/// Width and height of the door, thickness of its sheet, and depth of the cabinet.
const W: f64 = 220.0;
const H: f64 = 300.0;
const T: f64 = 1.2;
const DEEP: f64 = 110.0;
/// Hole, wall and height of the collars.
const COLLAR: [f64; 3] = [3.0, 1.0, 4.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let x = Vec2::new(1.0, 0.0);
    let up = Vec2::new(0.0, 1.0);

    stage.step("Sheet", "A flat sheet of 220 x 300 x 1.2 mm. It stands upright, its front to the reader.");
    let front = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let flat = Sheet::flat(&Rule::new(T), &front, &[rectangle(at(0.0, 0.0), at(W, H))?])?;

    stage.step("Punch", "A window with round corners, a round hole with a flat side for the lock, and a row of slots.");
    let window = Punch::Rectangle { length: 80.0, width: 34.0, corner: 5.0 };
    let punched = flat.punch(&window, &[Vec2::new(128.0, 150.0)], x)?;
    let punched = punched.punch(&Punch::Flattened { radius: 8.0, flat: 6.5 }, &[Vec2::new(26.0, 150.0)], up)?;
    let slots = rows(Vec2::new(50.0, 20.0), x, [24.0, 9.0], [6, 2], false)?;
    let slotted = punched.punch(&Punch::Slot { length: 16.0, width: 4.0 }, &slots, x)?;
    let lost = punched.flat_pattern()?.area - slotted.flat_pattern()?.area;
    stage.proof("Area of the slots", lost, "mm²", 12.0 * (12.0 * 4.0 + PI * 4.0));

    stage.step("Press", "Louvres and bridges rise over slits, dimples sink the screws, collars are drawn to the back.");
    let form =
        |x: f64, y: f64, along: Vec2, up: bool, kind: FormKind| Form { panel: 0, at: Vec2::new(x, y), along, up, kind };
    let (count, rise) = (values.count("louvres")?, values.number("rise")?);
    let mut forms = Vec::new();
    for field in [46.0, 196.0] {
        for i in 0..count {
            let y = field + 68.0 / f64::from(count - 1) * f64::from(i);
            forms.push(form(105.0, y, x, true, FormKind::Louvre { length: 130.0, width: 11.0, height: rise }));
        }
    }
    let sunk = FormKind::Dimple { radius: 6.0, height: 2.4, angle: FRAC_PI_4, hole: 2.0 };
    let screws = [40.0, 60.0, 240.0, 260.0].map(|y| Vec2::new(W - 12.0, y));
    forms.extend(screws.iter().map(|p| form(p.x, p.y, x, false, sunk)));
    let [radius, wall, height] = COLLAR;
    let collars = [128.0, 172.0].map(|y| form(26.0, y, x, false, FormKind::Collar { radius, wall, height }));
    // The collars alone on the blank, to compare their volume with the formula
    let two = flat.press(&collars)?.body(&mut stage.shapes)?;
    let none = flat.body(&mut stage.shapes)?;
    let grown = measure(&stage.shapes, &two)?.volume - measure(&stage.shapes, &none)?.volume;
    let ring = PI * ((radius + wall).powi(2) - radius * radius) * height;
    stage.proof("Volume added by the collars", grown, "mm³", 2.0 * (ring - PI * radius * radius * T));
    forms.extend(collars);
    for y in [70.0, 230.0] {
        forms.push(form(20.0, y, up, false, FormKind::Bridge { length: 22.0, width: 6.0, height: 5.0 }));
    }
    let pressed = slotted.press(&forms)?;

    stage.step("Sides", "A flange at each of the four edges, turned back.");
    let edges = [(W / 2.0, 0.0), (W, H / 2.0), (W / 2.0, H), (0.0, H / 2.0)];
    let edges = edges.iter().map(|(x, y)| pressed.edge_at(Vec2::new(*x, *y))).collect::<Result<Vec<_>>>()?;
    let side = Flange { angle: -FRAC_PI_2, ..Flange::new(values.number("side")?) };
    let door = pressed.flanges(&edges, &side, Some(Corner::Meet { gap: 0.5 }), CornerRelief::Plain)?;
    let door = door.body(&mut stage.shapes)?;

    stage.step("Hang", "The door on its two hinges, with window, lock and screws, in front of the cabinet.");
    let turn = Turn::new(values.angle("open")?);
    turn.show(stage, "Door", Look::Blue, door)?;
    let glass = block(&mut stage.shapes, Vec3::new(82.0, 0.1, 128.0), Vec3::new(174.0, 2.6, 172.0))?;
    turn.show(stage, "Window", Look::Clear, glass)?;
    let lock = rod(&mut stage.shapes, Vec3::new(26.0, -5.0, 150.0), Vec3::new(26.0, 11.0, 150.0), 6.3)?;
    turn.show(stage, "Lock", Look::Brass, lock)?;
    let bolts = screws.iter().map(|p| rod(&mut stage.shapes, Vec3::new(p.x, 0.5, p.y), Vec3::new(p.x, 9.0, p.y), 1.8));
    let bolts = together(&bolts.collect::<Result<Vec<_>>>()?)?;
    turn.show(stage, "Screws", Look::Brass, bolts)?;
    let mut pins = Vec::new();
    for z in [50.0, 250.0] {
        let pin = Vec3::new(PIN.x, PIN.y, z);
        pins.push(rod(&mut stage.shapes, pin - Vec3::Z * 17.0, pin + Vec3::Z * 17.0, 4.0)?);
    }
    let pins = together(&pins)?;
    stage.show("Hinge pins", Look::Steel, pins)?;
    cabinet(stage)
}

/// The axis of the hinges, beside the door.
const PIN: Vec3 = Vec3 { x: W + 5.0, y: 0.0, z: 0.0 };

/// The way in which the door turns about its hinges.
struct Turn(Matrix);

impl Turn {
    fn new(angle: f64) -> Turn {
        let (sin, cos) = angle.sin_cos();
        let (x, y) = (Vec3::new(cos, sin, 0.0), Vec3::new(-sin, cos, 0.0));
        Turn(Matrix { x, y, z: Vec3::Z, origin: PIN - x * PIN.x - y * PIN.y })
    }

    fn show(&self, stage: &mut Stage, name: &str, look: Look, body: Body) -> Result<()> {
        let body = moved(&mut stage.shapes, &body, &self.0)?;
        stage.show(name, look, body)
    }
}

/// An open box behind the door, with a rail and a row of switches.
fn cabinet(stage: &mut Stage) -> Result<()> {
    let (near, far) = (24.0, 24.0 + DEEP);
    let outer = block(&mut stage.shapes, Vec3::new(-2.0, near, -2.0), Vec3::new(W + 2.0, far, H + 2.0))?;
    let inner = block(&mut stage.shapes, Vec3::new(1.0, near - 5.0, 1.0), Vec3::new(W - 1.0, far - 3.0, H - 1.0))?;
    let shell = cut(&stage.shapes, &outer, &[&inner])?;
    stage.show("Cabinet", Look::Grey, shell)?;
    let rail = block(&mut stage.shapes, Vec3::new(12.0, far - 12.0, 132.0), Vec3::new(W - 12.0, far - 4.0, 168.0))?;
    stage.show("Rail", Look::Aluminium, rail)?;
    let mut switches = Vec::new();
    for i in 0..8 {
        let left = 30.0 + 20.0 * f64::from(i);
        let (low, high) = (Vec3::new(left, far - 60.0, 110.0), Vec3::new(left + 18.0, far - 12.5, 190.0));
        switches.push(block(&mut stage.shapes, low, high)?);
    }
    let switches = together(&switches)?;
    stage.show("Switches", Look::White, switches)
}
