// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The plan beside the numbers that the original computes.

use super::*;
use crate::flat::{DRAWER, Xyz};
use crate::mocks::Form;
use crate::parameters::schema;
use crate::shapes::Shape;
use cad::Settings;
use cad::outside::Kept;

/// The numbers of the schema.
fn usual() -> PlanNumbers {
    let settings = Settings::new(Vec::new()).complete(&schema()).expect("the numbers of the schema");
    PlanNumbers::read(&settings).expect("the numbers of the plan")
}

fn plan(numbers: &PlanNumbers) -> (OneBoard, Vec<Gate>) {
    let base = Base::read(&Kept(crate::FILES)).expect("the numbers of the base");
    OneBoard::checked(numbers, &base).expect("a plan")
}

/// All checks and what they measure, to a thousandth as the original writes them down.
const CHECKED: [(&str, f64); 44] = [
    ("outline.closed_simple_ccw", 287.0),
    ("outline.area_mm2", 760.139),
    ("outline.R_max (excl. MODE tab)", 33.56),
    ("outline.MODE tab inside the shell pocket", 34.0),
    ("outline.clear of the drawer band (t_min)", 11.06),
    ("parts.big courtyards: no double booking (same side, incl. boss keep-outs)", 0.0),
    ("controller.module pad field to board edge / notch", 0.475),
    ("mode.THT pad copper to board edge (179 scallop / tab)", 0.286),
    ("controller.antenna strip over the board notch (side margin / pad-side margin)", 0.25),
    ("usb.GCT peg holes to MINI-1 land pattern", 0.604),
    ("usb.axis vs base window axis", 0.02),
    ("usb.top vs window top", 0.34),
    ("usb.top vs sleeve ring rear face", 0.86),
    ("usb.front R = base nose R", 33.13),
    ("usb.board edge to trimmed tongue upper block", 0.3),
    ("parts.heights within the side height map", 0.0),
    ("mode.tip proud of the boss", 1.5),
    ("mode.tip proud when pressed (0.25 travel)", 1.25),
    ("mode.shell wall left behind the pocket", 2.85),
    ("mode.Lid skin under the recess", 0.58),
    ("mode.stem to U-slot crown", 0.3),
    ("mode.copper to tab edge (radial / side)", 0.325),
    ("mode.backstop gap to housing rear", 0.05),
    ("mode.backstop covers the plunger axis (Z span)", 2.03),
    ("mode.assembly sweep (+Z): housing in pocket, stem in rear-open U-slot", 1.0),
    ("mode.trimmed THT pins clear above the board", 0.903),
    ("supports.screw heads sit fully on the board", 0.25),
    ("supports.triangle area", 190.89),
    ("supports.not collinear (min triangle height)", 11.041),
    ("supports.thread engagement (1.6 board)", 2.4),
    ("supports.screw tip above insert bottom", 0.6),
    ("supports.screw tip above hole bottom", 1.6),
    ("supports.head top under the lowest ceiling (socket 6.0 / pins 6.5 / bridge 7.0)", 0.47),
    ("supports.B2 on the MODE spine (touches the backstop rib)", 0.009),
    ("wires.deck behind the drawer back plate at max push-in", 1.4),
    ("wires.deck above tail tabs / spring", 0.8),
    ("wires.bundle top under the SEAT_3 pin tips", 0.6),
    ("wires.bundle fits the deck width", 0.55),
    ("area.all medium/small parts packed (indicative)", 0.0),
    ("area.courtyard utilisation top", 0.671),
    ("area.courtyard utilisation bottom", 0.729),
    ("area.courtyard utilisation mean of both sides", 0.7),
    ("compass.min distance to steel parts / power-path parts", 9.34),
    ("clearance.min 3-D part/board/Lid-feature to plastic, metal, wires", 0.299),
];

#[test]
fn the_checks_measure_what_the_original_measures() {
    let (_, gates) = plan(&usual());
    assert_eq!(gates.iter().map(|gate| gate.name).collect::<Vec<_>>(), CHECKED.map(|(name, _)| name));
    for (gate, (name, value)) in gates.iter().zip(CHECKED) {
        assert!(gate.holds && (gate.value - value).abs() <= 0.000_500_1, "{name}: {} and not {value}", gate.value);
    }
}

/// Every small part of the original's plan, in its order: name, side, place along the drawer and across, angle.
const PLACED: [(&str, Side, Xy, f64); 66] = [
    ("U4 GNSS MIA-M10Q [EST]", Side::Top, [14.31, 18.872], 60.0),
    ("J4 LED feed 7 SMD pads @1.27", Side::Top, [-8.99, 23.372], 150.0),
    ("SW_BOOT B3U-1000P", Side::Top, [-11.99, 19.822], 150.0),
    ("SW_RESET B3U-1000P", Side::Top, [-16.14, 20.472], 60.0),
    ("PAD_VBAT+ 1.5x2.5", Side::Top, [-19.54, 15.022], 60.0),
    ("PAD_VBAT- 1.5x2.5", Side::Top, [-19.64, 18.222], 60.0),
    ("PAD_SW1 1.2x2.0", Side::Top, [-16.99, 12.472], 150.0),
    ("PAD_SW2 1.2x2.0", Side::Top, [-14.29, 12.772], 150.0),
    ("D1 charge LED 0805", Side::Top, [-6.69, 22.822], 150.0),
    ("J5 NFC coil pads 2 x 1.0x1.8", Side::Top, [-20.44, 21.022], 60.0),
    ("U8 NT3H2111", Side::Top, [-12.04, 16.122], 60.0),
    ("U2 TP4056 ESOP-8", Side::Top, [-1.94, 21.222], 60.0),
    ("U3 AP2112K", Side::Top, [3.56, 20.572], 150.0),
    ("U9 USBLC6", Side::Top, [-7.89, 30.022], 60.0),
    ("Q3 2N7002", Side::Bottom, [-11.84, 20.372], 150.0),
    ("Q1 AO3401A", Side::Top, [7.16, 20.972], 150.0),
    ("Q2 AO3401A", Side::Bottom, [10.01, 20.222], 60.0),
    ("Q4 2N7002", Side::Top, [7.56, 28.672], 150.0),
    ("U5 LSM6DSV16X", Side::Top, [7.36, 24.772], 150.0),
    ("C4 0805", Side::Bottom, [-11.54, 16.622], 150.0),
    ("C5 0805", Side::Bottom, [-10.84, 23.422], 60.0),
    ("C7 0805", Side::Bottom, [-10.34, 26.222], 150.0),
    ("U8 NT3H2111", Side::Bottom, [-11.74, 13.622], 60.0),
    ("C2 0603", Side::Top, [3.36, 23.472], 60.0),
    ("TP1 probe pad d1.0", Side::Bottom, [-14.64, 21.722], 60.0),
    ("TP2 probe pad d1.0", Side::Bottom, [-10.44, 29.022], 60.0),
    ("TP3 probe pad d1.0", Side::Bottom, [-20.24, 14.822], 60.0),
    ("TP4 probe pad d1.0", Side::Bottom, [-18.24, 12.222], 60.0),
    ("TP5 probe pad d1.0", Side::Bottom, [-22.34, 15.822], 60.0),
    ("TP6 probe pad d1.0", Side::Bottom, [9.06, 29.422], 60.0),
    ("TP7 probe pad d1.0", Side::Bottom, [11.36, 17.422], 60.0),
    ("TP8 probe pad d1.0", Side::Bottom, [13.06, 20.022], 60.0),
    ("R0402_01", Side::Top, [-6.24, 19.972], 150.0),
    ("R0402_02", Side::Top, [-6.34, 25.572], 150.0),
    ("R0402_03", Side::Top, [-10.84, 23.272], 150.0),
    ("R0402_04", Side::Top, [-10.84, 25.272], 150.0),
    ("R0402_05", Side::Top, [-11.94, 23.372], 150.0),
    ("R0402_06", Side::Top, [-10.84, 27.272], 150.0),
    ("R0402_07", Side::Top, [-10.84, 13.872], 150.0),
    ("R0402_08", Side::Top, [9.46, 20.972], 150.0),
    ("R0402_09", Side::Top, [-13.49, 22.822], 60.0),
    ("R0402_10", Side::Top, [-10.54, 29.272], 150.0),
    ("R0402_11", Side::Top, [9.91, 22.522], 60.0),
    ("R0402_12", Side::Top, [9.91, 19.422], 60.0),
    ("R0402_13", Side::Top, [-11.94, 13.872], 150.0),
    ("R0402_14", Side::Top, [10.56, 20.972], 150.0),
    ("R0402_15", Side::Top, [-11.29, 12.322], 60.0),
    ("R0402_16", Side::Top, [10.86, 17.872], 150.0),
    ("R0402_17", Side::Top, [6.81, 31.222], 60.0),
    ("R0402_18", Side::Top, [-15.49, 22.822], 60.0),
    ("R0402_19", Side::Top, [12.11, 22.222], 60.0),
    ("R0402_20", Side::Bottom, [-9.44, 19.972], 150.0),
    ("C0402_01", Side::Top, [-11.59, 30.172], 150.0),
    ("C0402_02", Side::Bottom, [-8.59, 21.972], 150.0),
    ("C0402_03", Side::Top, [9.91, 28.772], 150.0),
    ("C0402_04", Side::Bottom, [-8.59, 23.972], 150.0),
    ("C0402_05", Side::Top, [8.81, 31.172], 60.0),
    ("C0402_06", Side::Bottom, [-8.79, 25.972], 150.0),
    ("C0402_07", Side::Top, [10.91, 29.072], 150.0),
    ("C0402_08", Side::Bottom, [-13.49, 12.572], 150.0),
    ("C0402_09", Side::Top, [13.71, 22.672], 150.0),
    ("C0402_10", Side::Bottom, [-11.89, 11.872], 60.0),
    ("C0402_11", Side::Top, [10.81, 30.572], 60.0),
    ("C0402_12", Side::Bottom, [-14.99, 12.372], 60.0),
    ("C0402_13", Side::Top, [11.91, 29.072], 150.0),
    ("U6 LIS2MDL compass", Side::Top, [21.21, 17.472], 60.0),
];

#[test]
fn the_small_parts_lie_where_the_original_puts_them() {
    let (plan, _) = plan(&usual());
    assert_eq!(plan.packed.placed.len(), PLACED.len());
    for (part, (name, side, [d, t], degrees)) in plan.packed.placed.iter().zip(PLACED) {
        assert_eq!((part.name.as_str(), part.side, part.degrees), (name, side, degrees));
        let [x, y] = DRAWER.read(part.at);
        assert!((x - d).abs() < 0.000_501 && (y - t).abs() < 0.000_501, "{name} at {x} {y} and not at {d} {t}");
    }
}

/// Which checks fail with other numbers, and how much of each side is used.
#[test]
fn other_numbers_fail_the_checks_that_fail_in_the_original() {
    const R_MAX: &str = "outline.R_max (excl. MODE tab)";
    const BOOKED: &str = "parts.big courtyards: no double booking (same side, incl. boss keep-outs)";
    const PROUD: &str = "mode.tip proud of the boss";
    const PRESSED: &str = "mode.tip proud when pressed (0.25 travel)";
    const SKIN: &str = "mode.Lid skin under the recess";
    const WIDTH: &str = "wires.bundle fits the deck width";
    const BOTTOM: &str = "area.courtyard utilisation bottom";
    const MEAN: &str = "area.courtyard utilisation mean of both sides";
    const AIR: &str = "clearance.min 3-D part/board/Lid-feature to plastic, metal, wires";
    let with = |change: fn(&mut PlanNumbers)| {
        let mut numbers = usual();
        change(&mut numbers);
        numbers
    };
    // The failing checks; then how much of the upper and the lower side is used, how far the compass is from steel, and
    // the least air.
    let cases: [(PlanNumbers, &[&str], [f64; 4]); 11] = [
        (with(|n| (n.deck_d1, n.mode_boss_w) = (-21.5, 6.8)), &[AIR], [0.671, 0.729, 9.34, 0.15]),
        (with(|n| n.deck_d1 = -21.35), &[AIR], [0.671, 0.729, 9.34, 0.0]),
        (with(|n| (n.boss_od, n.edge_clear) = (6.1, 0.4)), &[R_MAX, AIR], [0.68, 0.742, 9.021, 0.24]),
        (with(|n| (n.edge_clear, n.mode_boss_face_R) = (0.4, 39.8)), &[R_MAX, PRESSED], [0.675, 0.733, 9.021, 0.299]),
        (with(|n| n.edge_clear = 0.2), &[], [0.668, 0.725, 9.774, 0.299]),
        (with(|n| n.edge_clear = 0.6), &[R_MAX], [0.682, 0.741, 8.713, 0.299]),
        (with(|n| n.boss_od = 8.0), &[BOOKED, BOTTOM, MEAN, AIR], [0.717, 0.793, 15.134, -6.43]),
        (with(|n| (n.deck_d0, n.deck_d1) = (-23.0, -20.55)), &[WIDTH, AIR], [0.671, 0.729, 9.34, -0.8]),
        (with(|n| n.mode_holddown_gap = 0.3), &[SKIN], [0.671, 0.729, 9.34, 0.299]),
        (with(|n| n.mode_boss_face_R = 38.9), &[PROUD], [0.671, 0.729, 9.34, 0.299]),
        (with(|n| n.mode_boss_face_R = 40.5), &[PROUD, PRESSED], [0.671, 0.729, 9.34, 0.299]),
    ];
    for (numbers, failing, measured) in cases {
        let (_, gates) = plan(&numbers);
        let failed: Vec<&str> = gates.iter().filter(|gate| !gate.holds).map(|gate| gate.name).collect();
        assert_eq!(failed, failing, "{numbers:?}");
        let names =
            ["area.courtyard utilisation top", BOTTOM, "compass.min distance to steel parts / power-path parts", AIR];
        for (name, value) in names.into_iter().zip(measured) {
            let found = gates.iter().find(|gate| gate.name == name).expect("it is measured").value;
            assert!((found - value).abs() <= 0.000_500_1, "{name}: {found} and not {value} with {numbers:?}");
        }
    }
}

#[test]
fn a_refusal_names_the_failed_checks_as_python_does() {
    let gate = |name, holds| Gate { name, value: 0.0, holds };
    assert_eq!(refuse_failed(&[gate("a", true)]), Ok(()));
    let stop = refuse_failed(&[gate("a", false), gate("b", true), gate("c", false)]).unwrap_err();
    assert_eq!(stop.last_line(), "AssertionError: IceFinder_v0 plan gates failed: ['a', 'c']");
}

/// Each mock of the original: the ends of its pieces and their radii, all to a thousandth. Of a box and a rectangle it
/// is one corner below and the opposite one above; of the board, its first corner and its last.
const MOCKS: [(&str, &[Xyz], &[f64]); 25] = [
    (
        "DBOARD_PLACEHOLDER",
        &[
            [-20.253, -12.959, 2.33],
            [-22.938, -11.409, 3.93],
            [-21.977, -5.684, 1.33],
            [-21.977, -5.684, 4.93],
            [-16.352, 22.778, 1.33],
            [-16.352, 22.778, 4.93],
            [-2.868, 23.133, 1.33],
            [-2.868, 23.133, 4.93],
        ],
        &[1.1, 1.1, 1.1],
    ),
    ("U1_ESP32_S3_MINI1", &[[-13.428, -1.138, -0.07], [-23.482, 22.448, 2.33]], &[]),
    ("J1_USBC_GCT_USB4110", &[[-20.091, 16.761, 3.93], [-30.926, 12.694, 7.19]], &[]),
    (
        "SW_MODE_SKHHL",
        &[[-28.726, -3.349, -5.07], [-33.235, -12.675, 2.33], [-34.224, -8.851, -1.67], [-39.694, -10.266, -1.67]],
        &[1.75],
    ),
    ("ANT1_GNSS_W3011", &[[-2.185, 30.924, 3.93], [-5.556, 32.122, 5.03]], &[]),
    (
        "SCREW_M2x4_B2",
        &[[-21.977, -5.684, 3.93], [-21.977, -5.684, 5.53], [-21.977, -5.684, -0.07], [-21.977, -5.684, 3.93]],
        &[2.0, 1.0],
    ),
    (
        "INSERT_M2x3_B2",
        &[[-21.977, -5.684, -0.67], [-21.977, -5.684, 2.33], [-21.977, -5.684, -1.67], [-21.977, -5.684, 3.93]],
        &[1.8, 1.0],
    ),
    (
        "SCREW_M2x4_B1",
        &[[-16.352, 22.778, 3.93], [-16.352, 22.778, 5.53], [-16.352, 22.778, -0.07], [-16.352, 22.778, 3.93]],
        &[2.0, 1.0],
    ),
    (
        "INSERT_M2x3_B1",
        &[[-16.352, 22.778, -0.67], [-16.352, 22.778, 2.33], [-16.352, 22.778, -1.67], [-16.352, 22.778, 3.93]],
        &[1.8, 1.0],
    ),
    (
        "SCREW_M2x4_B3",
        &[[-2.868, 23.133, 3.93], [-2.868, 23.133, 5.53], [-2.868, 23.133, -0.07], [-2.868, 23.133, 3.93]],
        &[2.0, 1.0],
    ),
    (
        "INSERT_M2x3_B3",
        &[[-2.868, 23.133, -0.67], [-2.868, 23.133, 2.33], [-2.868, 23.133, -1.67], [-2.868, 23.133, 3.93]],
        &[1.8, 1.0],
    ),
    ("PACK_LIPO_1000", &[[10.289, -29.9, -3.6], [9.561, 18.44, 6.5]], &[]),
    ("PACK_FOAM", &[[10.289, -29.9, -3.88], [9.561, 18.44, -3.6]], &[]),
    ("NFC_COIL_ANFCA2515", &[[10.17, -20.305, -4.1], [9.68, 8.845, -3.88]], &[]),
    (
        "POWER_SWITCH_SS12D00",
        &[[-6.623, -30.682, 1.3], [1.284, -38.713, 5.3], [-5.718, -26.74, 1.3], [1.253, -31.288, 1.8]],
        &[],
    ),
    (
        "SPRING_STEEL",
        &[[-18.114, -19.275, 0.2], [-14.864, -13.646, 0.2], [-18.614, -20.141, 0.2], [-14.364, -12.78, 0.2]],
        &[2.5, 2.05],
    ),
    (
        "DRAWER_FILL_PLACEHOLDER",
        &[
            [-12.824, -11.591, -1.85],
            [-6.605, 2.139, 4.15],
            [-5.964, 1.769, 1.15],
            [7.686, 25.412, 1.15],
            [11.02, 23.487, 0.35],
            [8.201, 34.005, 1.95],
        ],
        &[2.97],
    ),
    ("LED_RING_STRIP", &[[0.0, 0.0, 8.85], [0.0, 0.0, 13.15]], &[28.91, 30.11]),
    (
        "WIRE_PACK_POS",
        &[
            [-8.866, -19.476, 5.5],
            [-9.341, -20.299, 5.5],
            [-9.341, -20.299, 4.71],
            [-22.782, -12.539, 4.71],
            [-22.779, -9.411, 4.44],
        ],
        &[0.5],
    ),
    (
        "WIRE_PACK_NEG",
        &[
            [-7.653, -20.176, 5.5],
            [-8.728, -22.038, 5.5],
            [-8.728, -22.038, 4.71],
            [-23.382, -13.578, 4.71],
            [-25.601, -7.898, 4.44],
        ],
        &[0.5],
    ),
    (
        "WIRE_SWITCH_WIRE_1",
        &[
            [-3.575, -26.905, 1.55],
            [-3.46, -25.409, 1.55],
            [-3.46, -25.409, 5.56],
            [-2.642, -23.993, 5.56],
            [-22.707, -12.409, 5.56],
            [-19.296, -8.478, 4.29],
        ],
        &[0.35],
    ),
    (
        "WIRE_SWITCH_WIRE_2",
        &[
            [-2.079, -27.02, 1.55],
            [-1.964, -25.525, 1.55],
            [-1.964, -25.525, 5.56],
            [-1.921, -25.449, 5.56],
            [-23.157, -13.189, 5.56],
            [-18.206, -5.99, 4.29],
        ],
        &[0.35],
    ),
    (
        "WIRE_NFC_LEAD_A",
        &[
            [3.059, -15.622, -3.72],
            [-1.466, -23.46, -3.72],
            [-1.466, -23.46, 5.36],
            [-2.791, -25.755, 5.36],
            [-23.507, -13.795, 5.36],
            [-28.945, -6.891, 4.09],
        ],
        &[0.15],
    ),
    (
        "WIRE_NFC_LEAD_B",
        &[
            [4.791, -16.622, -3.72],
            [0.266, -24.46, -3.72],
            [0.266, -24.46, 5.36],
            [-1.309, -27.188, 5.36],
            [-23.757, -14.228, 5.36],
            [-27.906, -7.491, 4.09],
        ],
        &[0.15],
    ),
    (
        "WIRE_LED_FEED",
        &[
            [-24.736, 3.901, 4.59],
            [-24.736, 3.901, 10.26],
            [-0.495, -18.485, 10.26],
            [17.899, -21.147, 10.26],
            [21.316, -21.316, 10.26],
        ],
        &[0.65],
    ),
];

#[test]
fn the_mocks_stand_where_those_of_the_original_do() {
    let (plan, _) = plan(&usual());
    let mocks = plan.mocks(&Base::read(&Kept(crate::FILES)).expect("the numbers of the base")).expect("mocks");
    assert_eq!(mocks.len(), MOCKS.len());
    for (mock, (name, points, radii)) in mocks.iter().zip(MOCKS) {
        assert_eq!(mock.name, format!("MOCK_{name}"));
        let (mut ends, mut widths) = (Vec::new(), Vec::new());
        match &mock.form {
            Form::Solid(shape) => measure(shape, &mut ends, &mut widths),
            Form::Board { outline, z, holes } => {
                ends.extend([[outline[0][0], outline[0][1], z[0]]]);
                ends.extend(outline.last().map(|[x, y]| [*x, *y, z[1]]));
                holes.iter().for_each(|hole| measure(hole, &mut ends, &mut widths));
            }
        }
        let same = |a: &f64, b: &f64| (a - b).abs() < 0.000_501;
        let near = |a: &Xyz, b: &Xyz| a.iter().zip(b).all(|(a, b)| same(a, b));
        assert!(ends.len() == points.len() && ends.iter().zip(points).all(|(a, b)| near(a, b)), "{name}: {ends:?}");
        assert!(widths.len() == radii.len() && widths.iter().zip(radii).all(|(a, b)| same(a, b)), "{name}: {widths:?}");
    }
}

/// The ends of all pieces of a shape and their radii, as in `MOCKS`.
fn measure(shape: &Shape, ends: &mut Vec<Xyz>, radii: &mut Vec<f64>) {
    match shape {
        Shape::Block { ray, r, s, z, .. } => ends.extend([0, 1].map(|i| ray.lift(r[i], s[i], z[i]))),
        Shape::OnRectangle(base, z) => ends.extend([(-0.5, z[0]), (0.5, z[1])].map(|(side, z)| {
            let at = |i: usize| base.centre[i] + side * (base.length * base.along[i] + base.width * base.across[i]);
            [at(0), at(1), z]
        })),
        Shape::Post { at: [x, y], radius, z } => {
            ends.extend(z.map(|z| [*x, *y, z]));
            radii.push(*radius);
        }
        Shape::Ring(r, z) => {
            ends.extend(z.map(|z| [0.0, 0.0, z]));
            radii.extend(r);
        }
        Shape::Bore { ray, r, s, z, radius } => {
            ends.extend(r.map(|r| ray.lift(r, *s, *z)));
            radii.push(*radius);
        }
        Shape::Wire(points, radius) => {
            ends.extend(points);
            radii.push(*radius);
        }
        Shape::Without(piece, others) => {
            measure(piece, ends, radii);
            others.iter().for_each(|other| measure(other, ends, radii));
        }
        Shape::Joined(pieces) => pieces.iter().for_each(|piece| measure(piece, ends, radii)),
        other => panic!("no mock has {other:?}"),
    }
}
