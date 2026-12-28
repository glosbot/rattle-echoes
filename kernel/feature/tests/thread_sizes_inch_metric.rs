// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The metric and unified tables against published limit tables, read from web search results in December 2026. They
//! are copies of the standards' tables, not the standards themselves.

use feature::thread::{Family, Fit, Limits, Side, find, sizes};

fn limits(name: &str, side: Side, class: &str) -> Limits {
    find(name).and_then(|size| size.limits(side, class)).unwrap_or_else(|error| panic!("{name} {class}: {error}"))
}

fn near(found: [Option<f64>; 2], low: f64, high: f64, tolerance: f64, what: &str) {
    let [Some(a), Some(b)] = found else { panic!("{what}: a limit is missing") };
    assert!((a - low).abs() <= tolerance && (b - high).abs() <= tolerance, "{what}: {a} {b}, published {low} {high}");
}

/// Name, major and pitch diameter of class 6g as smallest and largest. Sources: the Wikipedia article "ISO 965"
/// (M30, M36), fasteners.eu on ISO 965-2 and Optimas "ISO metric screw thread tolerances" (M12 to M24), china-bolts
/// "ISO 965" (M5, M6), a thread chart that the search did not name (M1.6), Saola "6H vs 6g thread tolerance chart"
/// (pitch of M10; its major follows from es = 32 um and Td = 236 um).
const BOLTS: [(&str, [f64; 2], [f64; 2]); 10] = [
    ("M1.6", [1.496, 1.581], [1.291, 1.354]),
    ("M5x0.8", [4.826, 4.976], [4.361, 4.456]),
    ("M6x1", [5.794, 5.974], [5.212, 5.324]),
    ("M10", [9.732, 9.968], [8.862, 8.994]),
    ("M12", [11.701, 11.966], [10.679, 10.829]),
    ("M16", [15.682, 15.962], [14.503, 14.663]),
    ("M20", [19.623, 19.958], [18.164, 18.334]),
    ("M24", [23.577, 23.952], [21.803, 22.003]),
    ("M30", [29.522, 29.947], [27.462, 27.674]),
    ("M36", [35.465, 35.940], [33.118, 33.342]),
];

/// Name, pitch and minor diameter of class 6H. Sources: fasteners.eu on ISO 965-2; M1.6 from the unnamed chart above.
const NUTS: [(&str, [f64; 2], [f64; 2]); 7] = [
    ("M1.6", [1.373, 1.458], [1.221, 1.321]),
    ("M2x0.4", [1.740, 1.830], [1.567, 1.679]),
    ("M4x0.7", [3.545, 3.663], [3.242, 3.422]),
    ("M5x0.8", [4.480, 4.605], [4.134, 4.334]),
    ("M6x1", [5.350, 5.500], [4.917, 5.153]),
    ("M8x1.25", [7.188, 7.348], [6.647, 6.912]),
    ("M10", [9.026, 9.206], [8.376, 8.676]),
];

#[test]
fn metric_bolts_as_published() {
    for (name, major, pitch) in BOLTS {
        let found = limits(name, Side::Outside, "6g");
        // Published to 0.001 mm, computed here from the unrounded basic size.
        near(found.major, major[0], major[1], 0.0006, name);
        near(found.pitch, pitch[0], pitch[1], 0.0006, name);
    }
    // 6g of M8: Saola "6H vs 6g thread tolerance chart".
    near(limits("M8x1.25", Side::Outside, "6g").pitch, 7.042, 7.160, 0.0006, "M8x1.25");
}

#[test]
fn metric_nuts_as_published() {
    for (name, pitch, minor) in NUTS {
        let found = limits(name, Side::Inside, "6H");
        near(found.pitch, pitch[0], pitch[1], 0.0006, name);
        near(found.minor, minor[0], minor[1], 0.0006, name);
    }
}

/// Name, class, side, which diameter, smallest and largest in inches.
/// Sources: calculator pages named by the search, cw-mfg "Unified thread calculator" and amesweb "UNC thread chart"
/// (1/4-20, 3/8-16, 1/2-13, 10-24), Machinery's Handbook as quoted on the web (1/4-20 2A pitch), a printed Class 2B
/// table on Scribd (3/8-16), a shop excerpt of ASME B1.1-2008 (4-4).
const INCH: [(&str, &str, Side, char, f64, f64); 16] = [
    ("1/4-20 UNC", "2A", Side::Outside, 'd', 0.2408, 0.2489),
    ("1/4-20 UNC", "2A", Side::Outside, 'p', 0.2127, 0.2164),
    ("1/4-20 UNC", "2B", Side::Inside, 'p', 0.2175, 0.2224),
    ("1/4-20 UNC", "2B", Side::Inside, 'm', 0.196, 0.207),
    ("1/4-20 UNC", "3B", Side::Inside, 'm', 0.1960, 0.2067),
    ("3/8-16 UNC", "2A", Side::Outside, 'd', 0.3643, 0.3737),
    ("3/8-16 UNC", "2A", Side::Outside, 'p', 0.3287, 0.3331),
    ("3/8-16 UNC", "2B", Side::Inside, 'p', 0.3344, 0.3401),
    ("3/8-16 UNC", "2B", Side::Inside, 'm', 0.307, 0.321),
    ("1/2-13 UNC", "2A", Side::Outside, 'p', 0.4435, 0.4485),
    ("#10-24 UNC", "2A", Side::Outside, 'd', 0.1818, 0.1890),
    ("#10-24 UNC", "2A", Side::Outside, 'p', 0.1586, 0.1619),
    ("#10-24 UNC", "2B", Side::Inside, 'm', 0.145, 0.156),
    ("4-4 UNC", "2B", Side::Inside, 'm', 3.729, 3.767),
    ("4-4 UNC", "2B", Side::Inside, 'p', 3.8376, 3.8523),
    ("0.190-24 UNC", "2A", Side::Outside, 'p', 0.1586, 0.1619),
];

#[test]
fn unified_as_published() {
    for (name, class, side, which, low, high) in INCH {
        let found = limits(name, side, class);
        let ends = match which {
            'd' => found.major,
            'p' => found.pitch,
            _ => found.minor,
        };
        let inches = ends.map(|end| end.map(|millimetres| millimetres / 25.4));
        near(inches, low, high, 1e-9, &format!("{name} {class} {which}"));
    }
}

#[test]
fn names_that_are_found() {
    for (name, diameter, pitch, starts) in [
        ("M10", 10.0, 1.5, 1),
        ("m 10 x 1", 10.0, 1.0, 1),
        ("M10x1.5", 10.0, 1.5, 1),
        ("M10xPh3P1.5", 10.0, 1.5, 2),
        // Any diameter and pitch.
        ("M13x0.9", 13.0, 0.9, 1),
        ("1/4-20 UNC", 6.35, 1.27, 1),
        (".250-20 unc", 6.35, 1.27, 1),
        ("#0-80 UNF", 1.524, 0.3175, 1),
        ("1 1/2-6 UNC", 38.1, 25.4 / 6.0, 1),
        ("1.5-6 UNC", 38.1, 25.4 / 6.0, 1),
        ("11/16-24 UNEF", 17.4625, 25.4 / 24.0, 1),
        ("1 1/16-18 UNEF", 26.9875, 25.4 / 18.0, 1),
        ("2 1/4-4.5 UNC", 57.15, 25.4 / 4.5, 1),
    ] {
        let size = find(name).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!((size.diameter - diameter).abs() < 1e-9, "{name}: {}", size.diameter);
        assert!((size.pitch - pitch).abs() < 1e-9, "{name}: {}", size.pitch);
        assert_eq!(size.starts, starts, "{name}");
    }
}

#[test]
fn names_that_are_refused() {
    for name in [
        "M13",
        "M",
        "Mx1",
        "M10x",
        "M10x0",
        "M10x-1",
        "M10xinf",
        "M1x1",
        "M10xPh4P1.5",
        "M10x1.5x2",
        "1/4-21 UNC",
        "1/4-20 UNF",
        "10-24 UNC",
        "#13-20 UNC",
        "1/4-20",
        "1 1/2-8 UN",
        "-20 UNC",
    ] {
        assert!(find(name).is_err(), "{name} was found");
    }
}

#[test]
fn every_table_entry_finds_itself() {
    for family in [Family::Metric, Family::Unified] {
        for size in sizes(family).expect("a table") {
            assert_eq!(find(&size.name).expect("its own name"), size);
        }
    }
}

#[test]
fn limits_are_ordered_and_a_bolt_is_never_larger_than_its_nut() {
    for family in [Family::Metric, Family::Unified] {
        let all = sizes(family).expect("a table");
        assert!(all.windows(2).all(|pair| pair[0].diameter <= pair[1].diameter), "from small to large");
        for size in all {
            let size = &size;
            let each = |side| {
                let classes = size.classes(side);
                assert!(!classes.is_empty(), "{}", size.name);
                classes.iter().map(move |class| {
                    size.limits(side, class).unwrap_or_else(|error| panic!("{} {class}: {error}", size.name))
                })
            };
            let outside: Vec<Limits> = each(Side::Outside).collect();
            let inside: Vec<Limits> = each(Side::Inside).collect();
            for found in outside.iter().chain(&inside) {
                for [low, high] in [found.major, found.pitch, found.minor] {
                    if let (Some(low), Some(high)) = (low, high) {
                        assert!(low < high, "{}: {low} {high}", size.name);
                    }
                }
            }
            for bolt in &outside {
                for nut in &inside {
                    let pairs = [(bolt.major, nut.major), (bolt.pitch, nut.pitch), (bolt.minor, nut.minor)];
                    for (bolt, nut) in pairs {
                        if let (Some(bolt), Some(nut)) = (bolt[1], nut[0]) {
                            assert!(bolt <= nut + 1e-9, "{}: bolt {bolt}, nut {nut}", size.name);
                        }
                    }
                }
            }
        }
    }
}

/// A thread as it is made keeps to every limit of its class, also where there is only one.
#[test]
fn a_made_thread_lies_within_its_limits() {
    let mut alone = [0, 0];
    for family in [Family::Metric, Family::Unified, Family::Trapezoid, Family::Acme] {
        for size in sizes(family).expect("a table") {
            for side in [Side::Outside, Side::Inside] {
                for class in size.classes(side) {
                    let limits = size.limits(side, class).unwrap();
                    for fit in [Fit::Tight, Fit::Middle, Fit::Loose] {
                        let made = size.made(side, class, fit).unwrap();
                        let each = [(made.major, limits.major), (made.pitch, limits.pitch), (made.minor, limits.minor)];
                        for (found, [low, high]) in each {
                            let what = format!("{} {class} {fit:?}: {found} within {low:?} {high:?}", size.name);
                            assert!(low.is_none_or(|low| found > low - 1e-9), "{what}");
                            assert!(high.is_none_or(|high| found < high + 1e-9), "{what}");
                            alone[0] += usize::from(low.is_some() && high.is_none());
                            alone[1] += usize::from(low.is_none() && high.is_some());
                        }
                    }
                }
            }
        }
    }
    assert!(alone.iter().all(|&count| count > 100), "limits without a second one: {alone:?}");
}

/// The typed tables of ISO 965-1 are rounded values of its formulae (pitch diameter: `90 P^0.4 d^0.1` for grade 6 of
/// the bolt, 1.32 times that for the nut, `d` the geometric mean of the range), with exceptions of up to one step of
/// the preferred numbers. A typing mistake would fall outside.
#[test]
fn typed_tolerances_stay_near_their_formulae() {
    let ranges = [0.99, 1.4, 2.8, 5.6, 11.2, 22.4, 45.0, 90.0, 180.0];
    for size in sizes(Family::Metric).expect("a table") {
        let ends = ranges.windows(2).find(|ends| size.diameter > ends[0] && size.diameter <= ends[1]).expect("range");
        let six = 90.0 * size.pitch.powf(0.4) * (ends[0] * ends[1]).sqrt().powf(0.1) / 1000.0;
        for (side, factors) in [
            (Side::Outside, [(4, 0.63), (5, 0.8), (6, 1.0), (7, 1.25), (8, 1.6)]),
            (Side::Inside, [(4, 0.85), (5, 1.06), (6, 1.32), (7, 1.7), (8, 2.12)]),
        ] {
            for class in size.classes(side) {
                let grade = class.chars().next().and_then(|c| c.to_digit(10)).expect("a grade");
                let factor = factors.iter().find(|factor| factor.0 == grade).expect("a factor").1;
                let [Some(low), Some(high)] = size.limits(side, class).expect("limits").pitch else { panic!() };
                let off = (high - low) / (factor * six) - 1.0;
                assert!(off.abs() < 0.09, "{} {class}: {off}", size.name);
            }
        }
    }
}
