// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The tables of pipe, trapezoidal, ACME, buttress, square, round and bottle threads against published numbers. The
//! sources are those in the comments of the table files; no value here was taken from the kernel.

use feature::thread::{Family, Shape, Side, Size, Tip, find, gauge, sizes};
use num::Fault;

const FAMILIES: [Family; 8] = [
    Family::Pipe,
    Family::TaperedPipe,
    Family::Trapezoid,
    Family::Acme,
    Family::Buttress,
    Family::Square,
    Family::Round,
    Family::Bottle,
];

fn size(name: &str) -> Size {
    find(name).unwrap_or_else(|error| panic!("{name}: {}", error.text))
}

fn shape(name: &str, side: Side) -> Shape {
    size(name).shape(side).unwrap_or_else(|error| panic!("{}", error.text))
}

fn near(found: f64, expected: f64, within: f64, what: &str) {
    assert!((found - expected).abs() <= within, "{what}: {found} instead of {expected}");
}

/// Major, pitch and minor diameter.
fn diameters(name: &str, side: Side, expected: [f64; 3], within: f64) {
    let shape = shape(name, side);
    near(shape.major, expected[0], within, name);
    near(shape.pitch, expected[1], within, name);
    near(shape.minor, expected[2], within, name);
}

/// The limits of one diameter (0 major, 1 pitch, 2 minor), smallest and largest, in units of `unit` millimetres.
fn limit(name: &str, side: Side, class: &str, which: usize, expected: [f64; 2], unit: f64, within: f64) {
    let limits = size(name).limits(side, class).unwrap_or_else(|error| panic!("{}", error.text));
    let found = [limits.major, limits.pitch, limits.minor][which];
    for (found, expected) in found.iter().zip(expected) {
        let Some(found) = found else { panic!("{name} {class}: no limit") };
        near(*found / unit, expected, within, &format!("{name} {class} diameter {which}"));
    }
}

#[test]
fn pipe_diameters() {
    let published = [
        ("G 1/16", [7.723, 7.142, 6.561]),
        ("G 1/8", [9.728, 9.147, 8.566]),
        ("G 1/4", [13.157, 12.301, 11.445]),
        ("G 3/8", [16.662, 15.806, 14.950]),
        ("G 1/2", [20.955, 19.793, 18.631]),
        ("G 1", [33.249, 31.770, 30.291]),
        ("G 3", [87.884, 86.405, 84.926]),
        ("G 4", [113.030, 111.551, 110.072]),
        ("G 6", [163.830, 162.351, 160.872]),
    ];
    for (name, expected) in published {
        diameters(name, Side::Outside, expected, 0.0015);
        diameters(name, Side::Inside, expected, 0.0015);
    }
    assert_eq!(size("g11/2").name, "G 1 1/2");
    assert_eq!(size("G 1 1/2").diameter, 47.803);
    near(size("G1/2").pitch, 25.4 / 14.0, 1e-12, "pitch");
}

#[test]
fn pipe_limits() {
    limit("G 1/8", Side::Outside, "A", 1, [9.040, 9.147], 1.0, 0.0015);
    limit("G 1/8", Side::Outside, "A", 0, [9.514, 9.728], 1.0, 0.0015);
    limit("G 1/8", Side::Inside, "G", 2, [8.566, 8.848], 1.0, 0.0015);
    limit("G 1/4", Side::Outside, "A", 1, [12.176, 12.301], 1.0, 0.0015);
    limit("G 1/2", Side::Outside, "B", 1, [19.509, 19.793], 1.0, 0.0015);
    limit("G 1/2", Side::Inside, "G", 2, [18.631, 19.172], 1.0, 0.0015);
    limit("G 1", Side::Outside, "A", 1, [31.590, 31.770], 1.0, 0.0015);
    limit("G 3", Side::Outside, "A", 0, [87.450, 87.884], 1.0, 0.0015);
    limit("G 3", Side::Outside, "A", 1, [86.188, 86.405], 1.0, 0.0015);
    limit("G 6", Side::Outside, "A", 1, [162.134, 162.351], 1.0, 0.0015);
    assert!(size("G 1/2").limits(Side::Inside, "A").is_err());
}

#[test]
fn sealing_pipes() {
    let published = [
        ("R 1/16", 7.723, [4.0, 6.5]),
        ("R 1/8", 9.728, [4.0, 6.5]),
        ("R 1/4", 13.157, [6.0, 9.7]),
        ("R 1/2", 20.955, [8.2, 13.2]),
        ("R 3/4", 26.441, [9.5, 14.5]),
        ("R 1 1/2", 47.803, [12.7, 19.1]),
        ("R 3", 87.884, [20.6, 29.8]),
        ("R 6", 163.830, [28.6, 40.1]),
    ];
    for (name, major, lengths) in published {
        let found = size(name);
        near(shape(name, Side::Outside).major, major, 0.0015, name);
        assert_eq!(gauge(&found), Some(lengths), "{name}");
        assert!(found.inside.is_none() && found.taper == 1.0 / 32.0, "{name}");
    }
    let (inside, parallel) = (size("Rc 1/2"), size("Rp1/2"));
    assert!(inside.outside.is_none() && inside.taper == 1.0 / 32.0);
    assert!(parallel.outside.is_none() && parallel.taper == 0.0);
    assert!(inside.classes(Side::Inside).is_empty());
    assert_eq!(gauge(&size("G 1/2")), None);
}

#[test]
fn trapezoid_diameters() {
    // d2, d3, D4, D1 of the charts of ISO 2904.
    let published = [
        ("Tr 8x1.5", 8.0, 7.25, 6.2, 8.3, 6.5),
        ("Tr 10x2", 10.0, 9.0, 7.5, 10.5, 8.0),
        ("Tr 20x4", 20.0, 18.0, 15.5, 20.5, 16.0),
        ("Tr 24x5", 24.0, 21.5, 18.5, 24.5, 19.0),
        ("Tr 40x7", 40.0, 36.5, 32.0, 41.0, 33.0),
        ("Tr 60x9", 60.0, 55.5, 50.0, 61.0, 51.0),
        ("Tr 100x12", 100.0, 94.0, 87.0, 101.0, 88.0),
        ("Tr 160x16", 160.0, 152.0, 142.0, 162.0, 144.0),
    ];
    for (name, d, d2, d3, d4, d1) in published {
        diameters(name, Side::Outside, [d, d2, d3], 1e-9);
        diameters(name, Side::Inside, [d4, d2, d1], 1e-9);
    }
    let two = size("tr40x14p7");
    assert_eq!((two.starts, two.pitch, two.lead()), (2, 7.0, 14.0));
    assert_eq!(two.name, "Tr 40x14 P7");
    assert!(two.classes(Side::Outside).is_empty());
    assert!(size("Tr 100x12").classes(Side::Inside).is_empty());
}

#[test]
fn trapezoid_limits() {
    // Pitch diameter of the bolt and its minor diameter, pitch and minor diameter of the nut.
    let published = [
        ("Tr 10x2", [8.739, 8.929], [7.191, 7.5]),
        ("Tr 20x4", [17.640, 17.905], [15.074, 15.5]),
        ("Tr 24x5", [21.094, 21.394], [18.019, 18.5]),
        ("Tr 40x7", [36.020, 36.375], [31.431, 32.0]),
    ];
    for (name, pitch, minor) in published {
        limit(name, Side::Outside, "7e", 1, pitch, 1.0, 0.0006);
        limit(name, Side::Outside, "7e", 2, minor, 1.0, 0.0011);
    }
    limit("Tr 40x7", Side::Outside, "7e", 0, [39.575, 40.0], 1.0, 0.0006);
    // Tr 90x12: the pitch diameter only. The chart's minor diameter, 76.246, does not fit its own deviation of -0.170:
    // d3 - 1.25 Td2 - 0.170 is 76.236, the rule that the rows of GOST 9562 follow.
    limit("Tr 90x12", Side::Outside, "7e", 1, [83.355, 83.830], 1.0, 0.0006);
    let nuts = [
        ("Tr 20x4", [18.0, 18.355], [16.0, 16.375]),
        ("Tr 40x7", [36.5, 36.975], [33.0, 33.56]),
        ("Tr 50x8", [46.0, 46.530], [42.0, 42.63]),
        ("Tr 60x9", [55.5, 56.060], [51.0, 51.67]),
        ("Tr 70x10", [65.0, 65.560], [60.0, 60.71]),
    ];
    for (name, pitch, minor) in nuts {
        limit(name, Side::Inside, "7H", 1, pitch, 1.0, 0.0006);
        limit(name, Side::Inside, "7H", 2, minor, 1.0, 0.0006);
    }
    // The other classes: the worked example of Tr 10x2 8c, and the row of GOST 9562 for 22.4 to 45 and pitch 7.
    limit("Tr 10x2", Side::Outside, "8c", 1, [8.614, 8.850], 1.0, 0.0006);
    limit("Tr 40x7", Side::Outside, "8e", 1, [36.5 - 0.575, 36.5 - 0.125], 1.0, 0.0006);
    limit("Tr 40x7", Side::Outside, "8e", 2, [32.0 - 0.688, 32.0], 1.0, 0.0011);
    limit("Tr 40x7", Side::Outside, "9c", 1, [36.5 - 0.810, 36.5 - 0.250], 1.0, 0.0006);
    limit("Tr 40x7", Side::Outside, "9c", 2, [32.0 - 0.950, 32.0], 1.0, 0.0006);
    limit("Tr 40x7", Side::Inside, "8H", 1, [36.5, 37.1], 1.0, 0.0006);
    limit("Tr 40x7", Side::Inside, "9H", 1, [36.5, 37.25], 1.0, 0.0006);
}

#[test]
fn acme_diameters_and_limits() {
    const IN: f64 = 25.4;
    // Class 2G in inches: bolt pitch and minor diameter, nut pitch diameter.
    let published = [
        ("1/2-10 ACME", [0.4306, 0.4443], None, None),
        ("1-5 ACME", [0.8726, 0.8920], Some([0.7509, 0.7800]), Some([0.9000, 0.9194])),
        ("1 1/2-4 ACME", [1.3429, 1.3652], Some([1.1965, 1.2300]), Some([1.3750, 1.3973])),
        ("2-4 ACME", [1.8402, 1.8637], Some([1.6948, 1.7300]), Some([1.8750, 1.8985])),
        ("5-2 ACME", [4.6973, 4.7319], Some([4.4281, 4.4800]), Some([4.7500, 4.7846])),
    ];
    for (name, pitch, minor, nut) in published {
        // The standard prints the allowance for a range of sizes: 0.0002 in.
        limit(name, Side::Outside, "2G", 1, pitch, IN, 0.00025);
        if let Some(minor) = minor {
            limit(name, Side::Outside, "2G", 2, minor, IN, 0.00025);
        }
        if let Some(nut) = nut {
            limit(name, Side::Inside, "2G", 1, nut, IN, 0.00015);
        }
    }
    limit("1-5 ACME", Side::Outside, "3G", 2, [0.7664, 0.78], IN, 0.0001);
    limit("1-5 ACME", Side::Outside, "4G", 2, [0.7703, 0.78], IN, 0.0001);
    limit("1-5 ACME", Side::Outside, "2G", 0, [0.99, 1.0], IN, 0.0001);
    limit("1-5 ACME", Side::Inside, "2G", 2, [0.80, 0.81], IN, 0.0001);
    limit("5-2 ACME", Side::Inside, "2G", 0, [5.02, 5.04], IN, 0.0001);
    // 1/4-16: the handbook's tolerance 0.0105, and the finer clearance of 0.01.
    limit("1/4-16 ACME", Side::Inside, "2G", 1, [0.21875, 0.21875 + 0.0105], IN, 0.0001);
    near(shape("1/4-16 ACME", Side::Inside).major / IN, 0.26, 1e-9, "1/4-16 nut");
    near(shape("1/2-10 ACME", Side::Outside).minor / IN, 0.38, 1e-9, "1/2-10 bolt");
    assert_eq!(size("11/2-4acme").diameter, 1.5 * IN);
    assert_eq!(size("11/2-4acme").name, "1 1/2-4 ACME");
}

#[test]
fn buttress_diameters() {
    // d2, d3, D1 of the charts of DIN 513.
    let published = [
        ("S 10x2", 8.5, 6.529, 7.0),
        ("S 12x3", 9.75, 6.793, 7.5),
        ("S 16x4", 13.0, 9.058, 10.0),
        ("S 22x5", 18.25, 13.322, 14.5),
        ("S 30x6", 25.5, 19.586, 21.0),
        ("S 40x7", 34.75, 27.851, 29.5),
        ("S 50x8", 44.0, 36.116, 38.0),
        ("S 70x10", 62.5, 52.644, 55.0),
        ("S 100x12", 91.0, 79.174, 82.0),
    ];
    for (name, d2, d3, d1) in published {
        let bolt = shape(name, Side::Outside);
        near(bolt.pitch, d2, 0.001, name);
        near(bolt.minor, d3, 0.001, name);
        near(shape(name, Side::Inside).minor, d1, 0.001, name);
    }
    // D2 = d2 + 3.1758 a with a = 0.1 sqrt(P).
    near(shape("S 40x7", Side::Inside).pitch, 34.75 + 3.1758 * 0.1 * 7.0_f64.sqrt(), 1e-4, "nut");
    assert_eq!(size("S 40x7").flanks, [30.0_f64.to_radians(), 3.0_f64.to_radians()]);
    assert_eq!(size("s40x14p7").starts, 2);
}

#[test]
fn round_diameters() {
    // Bolt major d, D4, bolt minor d3 and nut minor D1 of the tables of DIN 405.
    let published = [
        ("Rd 8x1/10", 8.0, 8.254, 5.460, 5.714),
        ("Rd 14x1/8", 14.0, 14.318, 10.825, 11.142),
        ("Rd 18x1/8", 18.0, 18.318, 14.825, 15.142),
        ("Rd 40x1/6", 40.0, 40.423, 35.767, 36.190),
        ("Rd 92x1/6", 92.0, 92.423, 87.767, 88.190),
        ("Rd 200x1/4", 200.0, 200.635, 193.650, 194.285),
        ("Rd 10x1/10", 10.0, 10.254, 7.460, 7.714),
        ("Rd 100x1/6", 100.0, 100.423, 95.767, 96.190),
    ];
    for (name, d, d4, d3, d1) in published {
        let (bolt, nut) = (shape(name, Side::Outside), shape(name, Side::Inside));
        near(bolt.major, d, 1e-9, name);
        near(nut.major, d4, 0.0015, name);
        near(bolt.minor, d3, 0.0015, name);
        near(nut.minor, d1, 0.0015, name);
    }
}

/// Where the apex of a full arc lies when it touches two flanks at `beta` to the plane across the axis, beyond the
/// pitch radius: the sharp flanks meet at a quarter pitch times cot(beta), the arc ends r (1 / sin(beta) - 1) short.
fn apex(pitch: f64, beta: f64, tip: Tip) -> f64 {
    let Tip::Full(radius) = tip else { panic!("not a full arc") };
    pitch / 4.0 / beta.tan() - radius * (1.0 / beta.sin() - 1.0)
}

#[test]
fn full_arcs_end_at_the_published_diameters() {
    for name in ["Rd 8x1/10", "Rd 40x1/6", "Rd 200x1/4", "G 1/8", "G 1/2", "G 6"] {
        let found = size(name);
        for side in [Side::Outside, Side::Inside] {
            let shape = shape(name, side);
            let beta = found.flanks[0];
            let major = shape.pitch + 2.0 * apex(found.pitch, beta, shape.at_major);
            let minor = shape.pitch - 2.0 * apex(found.pitch, beta, shape.at_minor);
            near(major, shape.major, 0.0015, name);
            near(minor, shape.minor, 0.0015, name);
        }
    }
    // The root of the buttress bolt, between unequal flanks: the circle that touches both lies r / sin(half) from
    // their meeting point, along the middle line, which leans by half the difference of the two angles.
    let found = size("S 40x7");
    let bolt = shape("S 40x7", Side::Outside);
    let [clearing, load] = found.flanks;
    let Tip::Full(radius) = bolt.at_minor else { panic!("not a full arc") };
    // The groove is as wide as the pitch less the ridge at the pitch radius and narrows inwards.
    let meet = (found.pitch - found.ridge) / (clearing.tan() + load.tan());
    let half = (clearing + load) / 2.0;
    let deepest = radius * ((clearing - load) / 2.0).cos() / half.sin() - radius;
    near(bolt.pitch - 2.0 * (meet - deepest), bolt.minor, 0.002, "buttress root");
}

#[test]
fn square_by_its_rule() {
    for (name, d, p) in [("Sq 10x2", 10.0, 2.0), ("sq40x7", 40.0, 7.0), ("Sq 100x12", 100.0, 12.0)] {
        diameters(name, Side::Outside, [d, d - p / 2.0, d - p], 1e-9);
        diameters(name, Side::Inside, [d, d - p / 2.0, d - p], 1e-9);
        let found = size(name);
        assert_eq!((found.flanks, found.ridge), ([0.0; 2], p / 2.0));
        assert!(found.classes(Side::Outside).is_empty());
    }
}

#[test]
fn names_refused() {
    let names = [
        "G 7",
        "G 9/16",
        "R 5/8",
        "Rc 7/8",
        "Tr 40x11",
        "Tr 6x1.5",
        "Tr 400x24",
        "Tr 40x10p7",
        "Tr 40",
        "Tr 40xinf",
        "2-5 ACME",
        "S 10x1.5",
        "S 10x8",
        "Sq 5x5",
        "Rd 40x1/8",
        "Rd 13x1/8",
        "Tr-40",
        "x",
    ];
    for name in names {
        assert!(find(name).is_err(), "{name}");
    }
    for name in ["GL 45", "PCO 1881", "28-400", "SP 24-400"] {
        let error = find(name).expect_err("no bottle thread is held");
        assert_eq!(error.fault, Fault::Missing, "{name}: {}", error.text);
    }
}

#[test]
fn every_size_is_ordered_and_found_again() {
    for family in FAMILIES {
        let all = sizes(family).unwrap_or_else(|error| panic!("{}", error.text));
        for found in &all {
            assert_eq!(&size(&found.name), found, "{}", found.name);
            for shape in [found.outside, found.inside].into_iter().flatten() {
                assert!(0.0 < shape.minor && shape.minor < shape.pitch && shape.pitch < shape.major, "{}", found.name);
            }
            if let (Some(bolt), Some(nut)) = (found.outside, found.inside) {
                assert!(
                    bolt.major <= nut.major && bolt.pitch <= nut.pitch && bolt.minor <= nut.minor,
                    "{}",
                    found.name
                );
            }
            for side in [Side::Outside, Side::Inside] {
                for class in found.classes(side) {
                    let limits = found.limits(side, class).unwrap_or_else(|error| panic!("{}", error.text));
                    for [low, high] in [limits.major, limits.pitch, limits.minor] {
                        assert!(low.zip(high).is_none_or(|(low, high)| low < high), "{} {class}", found.name);
                    }
                }
            }
        }
    }
}
