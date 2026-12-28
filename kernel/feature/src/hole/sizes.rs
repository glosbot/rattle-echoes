// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Sizes of holes for screws: clearance holes, threads with their tapping drills, pipe threads, seats for screw heads
//! and holes for heat-set inserts. All lengths are millimetres. Names are read without regard to case and blanks.

use num::{Error, Result};

mod inch;
mod insert;
mod metric;
mod pipe;

/// Millimetres in an inch.
const INCH: f64 = 25.4;
/// The basic minor diameter of an internal thread is the nominal diameter less this many pitches (ISO 724).
const MINOR: f64 = 1.0825317547305;
/// The height of an NPT thread in pitches (ASME B1.20.1).
const NPT_HEIGHT: f64 = 0.8;
/// How much deeper than the insert its hole has to be, in millimetres: room for the material that the insert pushes
/// ahead of itself.
const INSERT_ROOM: f64 = 1.0;

/// How much room a clearance hole leaves around its screw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    /// The fine series of ISO 273, the close fit of ASME B18.2.8.
    Close,
    /// The medium series of ISO 273, the normal fit of ASME B18.2.8.
    Normal,
    /// The coarse series of ISO 273, the loose fit of ASME B18.2.8.
    Loose,
}

/// The kind of screw head that a seat takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Head {
    /// A socket head cap screw (ISO 4762, ASME B18.3), in a counterbore.
    Socket,
    /// A countersunk head: 90 degrees for metric screws (ISO 7046), 82 degrees for inch screws (ASME B18.6.3).
    Flat,
    /// A hexagon head in a counterbore that takes a socket wrench. Its table is not written yet.
    Hexagon,
}

/// An internal screw thread of one start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thread {
    /// Nominal diameter.
    pub diameter: f64,
    /// From one turn to the next.
    pub pitch: f64,
    /// Diameter of the tapping drill.
    pub drill: f64,
    /// Basic minor diameter `D1` of the internal thread.
    pub minor: f64,
    /// The standard of the drill (metric) or of the thread (inch).
    pub standard: &'static str,
}

/// An internal pipe thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pipe {
    /// Major diameter, of a taper thread at the gauge plane.
    pub diameter: f64,
    /// From one turn to the next.
    pub pitch: f64,
    /// Diameter of the drill before tapping, for a taper thread without a reamer.
    pub drill: f64,
    /// Whether the thread has a taper of 1:16 on the diameter.
    pub tapered: bool,
    /// The standard of the thread.
    pub standard: &'static str,
}

/// Where a screw head sits: a counterbore or a countersink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    /// Diameter of the counterbore, or of the countersink on the face.
    pub diameter: f64,
    /// Depth of a counterbore: the height of the head, so that the head ends level with the face. No allowance is added;
    /// the one of DIN 974-2 could not be confirmed. 0 for a countersink, whose depth follows from diameter and angle.
    pub depth: f64,
    /// Full angle of the cone of a countersink, in radians; 0 for a counterbore.
    pub angle: f64,
    /// The standard of the seat or of the screw head.
    pub standard: &'static str,
}

/// The hole for a heat-set threaded insert. There is no standard: these are one maker's usual values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Insert {
    /// Diameter of the hole.
    pub hole: f64,
    /// Least depth of the hole.
    pub depth: f64,
    /// Least wall around the hole.
    pub wall: f64,
    /// Length of the insert.
    pub length: f64,
}

struct Clearance {
    size: f64,
    close: f64,
    normal: f64,
    loose: f64,
}

struct Tap {
    size: f64,
    pitch: f64,
    drill: f64,
}

struct SocketSeat {
    size: f64,
    head: f64,
    bore: f64,
}

struct Countersink {
    size: f64,
    diameter: f64,
}

struct InchSize {
    size: &'static str,
    diameter: f64,
}

struct InchClearance {
    size: &'static str,
    close: f64,
    normal: f64,
    loose: f64,
}

struct InchTap {
    size: &'static str,
    count: f64,
    drill: f64,
}

struct InchSocketSeat {
    size: &'static str,
    head: f64,
    bore: f64,
}

struct PipeRow {
    size: &'static str,
    count: f64,
    diameter: f64,
    drill: f64,
}

struct MetricInsert {
    size: f64,
    hole: f64,
    length: f64,
    wall: f64,
}

struct InchInsert {
    size: &'static str,
    hole: f64,
    length: f64,
    wall: f64,
}

/// The diameter of the clearance hole for a screw of this size: "M" and the diameter after ISO 273, or "#0" to
/// "1 1/8" after ASME B18.2.8. Sizes that are not in the tables are refused.
pub fn clearance(size: &str, fit: Fit) -> Result<f64> {
    let pick = |close, normal, loose| match fit {
        Fit::Close => close,
        Fit::Normal => normal,
        Fit::Loose => loose,
    };
    if let Some(d) = metric_size(size) {
        if let Some(row) = metric::CLEARANCE.iter().find(|row| row.size == d) {
            return Ok(pick(row.close, row.normal, row.loose));
        }
        let text = format!("no clearance hole for {size}: the table of ISO 273 goes from M1 to M64 and lacks M60");
        return Err(Error::refused(text));
    }
    let name = inch_size(size);
    match inch::CLEARANCE.iter().find(|row| row.size == name) {
        Some(row) => Ok(pick(row.close, row.normal, row.loose) * INCH),
        None => Err(Error::refused(format!(
            "no clearance hole for {size}: the table of ASME B18.2.8 goes from #0 to 1 1/8"
        ))),
    }
}

/// The internal thread of this name: "M" and the diameter for a coarse thread, with "x" and the pitch for a fine one,
/// or an inch thread such as "1/4-20 UNC" (the series may be left out). Threads that are not in the tables are refused.
pub fn thread(name: &str) -> Result<Thread> {
    let compact = compact(name).replace('×', "X");
    if let Some(rest) = compact.strip_prefix('M') {
        let found = match rest.split_once('X') {
            None => rest.parse().ok().and_then(|d: f64| metric::COARSE.iter().find(|row| row.size == d)),
            Some((d, p)) => d.parse().ok().zip(p.parse().ok()).and_then(|(d, p): (f64, f64)| {
                metric::COARSE.iter().chain(&metric::FINE).find(|row| row.size == d && row.pitch == p)
            }),
        };
        return match found {
            Some(row) => Ok(Thread {
                diameter: row.size,
                pitch: row.pitch,
                drill: row.drill,
                minor: row.size - MINOR * row.pitch,
                standard: "ISO 2306",
            }),
            None => Err(Error::refused(format!(
                "no thread {name}: the tables of ISO 261 and ISO 2306 hold coarse M1 to M68 and fine M8x1 to M36x3"
            ))),
        };
    }
    inch_thread(name).ok_or_else(|| {
        Error::refused(format!("no thread {name}: the tables of ASME B1.1 hold UNC and UNF from #0 to 1 1/2"))
    })
}

fn inch_thread(name: &str) -> Option<Thread> {
    let (size, rest) = name.rsplit_once('-')?;
    let size = inch_size(size);
    let rest = compact(rest);
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (count, series) = rest.split_at(digits);
    let count: f64 = count.parse().ok()?;
    let coarse = inch::COARSE.iter().map(|row| (row, "UNC"));
    let fine = inch::FINE.iter().map(|row| (row, "UNF"));
    let (row, _) = coarse
        .chain(fine)
        .find(|(row, kind)| row.size == size && row.count == count && (series.is_empty() || series == *kind))?;
    let diameter = inch::DIAMETERS.iter().find(|d| d.size == size)?.diameter * INCH;
    let pitch = INCH / count;
    Some(Thread { diameter, pitch, drill: row.drill * INCH, minor: diameter - MINOR * pitch, standard: "ASME B1.1" })
}

/// The pipe thread of this name: "G 1/4" (parallel, ISO 228-1), "Rc 1/4" (taper, ISO 7-1) or "NPT 1/4" (taper,
/// ASME B1.20.1). Threads that are not in the tables are refused.
pub fn pipe(name: &str) -> Result<Pipe> {
    let text = name.trim().to_ascii_uppercase();
    let (rows, rest, standard): (&[PipeRow], _, _) = if let Some(rest) = text.strip_prefix("NPT") {
        (&pipe::NATIONAL, rest, "ASME B1.20.1")
    } else if let Some(rest) = text.strip_prefix("RC") {
        (&pipe::TAPER, rest, "ISO 7-1")
    } else if let Some(rest) = text.strip_prefix('G') {
        (&pipe::PARALLEL, rest, "ISO 228-1")
    } else {
        return Err(Error::refused(format!("no pipe thread {name}: the tables hold G, Rc and NPT")));
    };
    let size = inch_size(rest);
    let Some(row) = rows.iter().find(|row| row.size == size) else {
        let text = format!("no pipe thread {name}: the size is not in the table of {standard}");
        return Err(Error::refused(text));
    };
    let pitch = INCH / row.count;
    let national = standard == "ASME B1.20.1";
    let (diameter, drill) = if national {
        // The table has the pitch diameter; the major one lies one thread height outside.
        (row.diameter * INCH + NPT_HEIGHT * pitch, row.drill * INCH)
    } else {
        (row.diameter, row.drill)
    };
    Ok(Pipe { diameter, pitch, drill, tapered: standard != "ISO 228-1", standard })
}

/// The seat for the head of a screw of this size, see [`Head`]. Sizes that are not in the tables are refused; a hexagon
/// head is [`num::Fault::Missing`].
pub fn seat(size: &str, head: Head) -> Result<Seat> {
    let metric = metric_size(size);
    let inch_name = inch_size(size);
    match head {
        Head::Socket => {
            let counterbore = |diameter, depth, standard| Seat { diameter, depth, angle: 0.0, standard };
            let found = match metric {
                Some(d) => metric::SOCKET
                    .iter()
                    .find(|row| row.size == d)
                    .map(|row| counterbore(row.bore, row.head, "DIN 974-1")),
                None => inch::SOCKET
                    .iter()
                    .find(|row| row.size == inch_name)
                    .map(|row| counterbore(row.bore * INCH, row.head * INCH, "ASME B18.3")),
            };
            found.ok_or_else(|| {
                Error::refused(format!(
                    "no counterbore for {size}: the tables of DIN 974-1 (M3 to M24) and ASME B18.3 (#2 to 1/2) lack it"
                ))
            })
        }
        Head::Flat => {
            let countersink = |diameter, angle, standard| Seat { diameter, depth: 0.0, angle, standard };
            let found = match metric {
                Some(d) => metric::COUNTERSINK
                    .iter()
                    .find(|row| row.size == d)
                    .map(|row| countersink(row.diameter, 90_f64.to_radians(), "ISO 15065")),
                None => inch::COUNTERSINK
                    .iter()
                    .find(|row| row.size == inch_name)
                    .map(|row| countersink(row.diameter * INCH, 82_f64.to_radians(), "ASME B18.6.3")),
            };
            found.ok_or_else(|| {
                Error::refused(format!(
                    "no countersink for {size}: the tables of ISO 15065 (M1.6 to M10) and ASME B18.6.3 (#0 to 1/2) lack it"
                ))
            })
        }
        Head::Hexagon => Err(Error::missing("the seat for a hexagon head (DIN 974-2)", "hole sizes")),
    }
}

/// The hole for a heat-set insert: metric M2 to M10, or "#4-40", "#6-32", "#8-32" and "1/4-20". Other sizes are
/// refused.
pub fn insert(size: &str) -> Result<Insert> {
    let found = match metric_size(size) {
        Some(d) => insert::METRIC.iter().find(|row| row.size == d).map(|row| (row.hole, row.length, row.wall)),
        None => {
            let name = compact(size);
            insert::INCH.iter().find(|row| row.size == name).map(|row| (row.hole, row.length, row.wall))
        }
    };
    match found {
        Some((hole, length, wall)) => Ok(Insert { hole, depth: length + INSERT_ROOM, wall, length }),
        None => Err(Error::refused(format!(
            "no insert for {size}: the table holds M2 to M10, #4-40, #6-32, #8-32 and 1/4-20"
        ))),
    }
}

/// The names of all sizes that [`clearance`] knows, metric first, each group rising.
pub fn sizes() -> impl Iterator<Item = String> {
    let metric = metric::CLEARANCE.iter().map(|row| format!("M{}", row.size));
    metric.chain(inch::CLEARANCE.iter().map(|row| row.size.to_string()))
}

/// The names of all threads that [`thread`] knows: metric coarse, metric fine, UNC and UNF.
pub fn threads() -> impl Iterator<Item = String> {
    let coarse = metric::COARSE.iter().map(|row| format!("M{}", row.size));
    let fine = metric::FINE.iter().map(|row| format!("M{}x{}", row.size, row.pitch));
    let unc = inch::COARSE.iter().map(|row| format!("{}-{} UNC", row.size, row.count));
    let unf = inch::FINE.iter().map(|row| format!("{}-{} UNF", row.size, row.count));
    coarse.chain(fine).chain(unc).chain(unf)
}

/// A name in capitals without any blanks.
fn compact(name: &str) -> String {
    name.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_uppercase()).collect()
}

/// The nominal diameter of a metric size name, or `None` if the name is no such name.
fn metric_size(name: &str) -> Option<f64> {
    compact(name).strip_prefix('M')?.parse().ok()
}

/// An inch size name as the tables write it: "1 1/2" for "1-1/2" and "1  1 / 2".
fn inch_size(name: &str) -> String {
    let words = name.replace('-', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    words.replace(" /", "/").replace("/ ", "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use num::Fault;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} is not {b}");
    }

    #[test]
    fn clearance_holes_rise_with_the_size_and_with_the_fit() {
        let mut last = (0.0, [0.0; 3]);
        for row in &metric::CLEARANCE {
            assert!(row.size > last.0 && row.size < row.close && row.close < row.normal && row.normal < row.loose);
            assert!(row.close > last.1[0] && row.normal > last.1[1] && row.loose > last.1[2]);
            last = (row.size, [row.close, row.normal, row.loose]);
        }
        let mut last = (0.0, [0.0; 3]);
        for row in &inch::CLEARANCE {
            let size = inch::DIAMETERS.iter().find(|d| d.size == row.size).expect("every size has a diameter").diameter;
            assert!(size > last.0 && size < row.close && row.close < row.normal && row.normal < row.loose);
            assert!(row.close > last.1[0] && row.normal > last.1[1] && row.loose > last.1[2]);
            last = (size, [row.close, row.normal, row.loose]);
        }
        for name in sizes() {
            assert!(clearance(&name, Fit::Normal).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_tapping_drill_lies_between_the_minor_and_the_nominal_diameter() {
        for name in threads() {
            let t = thread(&name).expect("a listed name is known");
            assert!(t.minor < t.drill + 0.05 && t.drill < t.diameter, "{name}: {t:?}");
        }
    }

    #[test]
    fn values_typed_again_from_the_charts() {
        let six = format!("m {}", 6);
        near(clearance(&six, Fit::Close).unwrap(), 6.4);
        near(clearance(&six, Fit::Loose).unwrap(), 7.0);
        near(clearance("1/4", Fit::Normal).unwrap(), 0.281 * 25.4);
        near(clearance("1-1/8", Fit::Loose).unwrap(), 1.312 * 25.4);
        near(thread(&six).unwrap().drill, 5.0);
        near(thread(&six).unwrap().minor, 6.0 - 1.0825317547305);
        near(thread("M8 × 1").unwrap().drill, 7.0);
        near(thread("1/4 - 20 unc").unwrap().drill, 0.201 * 25.4);
        near(thread("#4-40").unwrap().pitch, 0.635);
        near(thread("1 1/2-12 UNF").unwrap().diameter, 38.1);
        near(pipe("g1/4").unwrap().diameter, 13.157);
        near(pipe("Rc 1/4").unwrap().drill, 11.2);
        // ASME B1.20.1: E1 = 0.49163 in and h = 0.8 / 18 in for NPT 1/4.
        near(pipe("NPT 1/4").unwrap().diameter, (0.49163 + 0.8 / 18.0) * 25.4);
        let head = seat(&six, Head::Socket).unwrap();
        near(head.diameter, 11.0);
        near(head.depth, 6.0);
        near(seat(&six, Head::Flat).unwrap().diameter, 12.6);
        near(seat("#10", Head::Flat).unwrap().angle, 82_f64.to_radians());
        near(insert(&format!("M{}", 3)).unwrap().hole, 4.0);
        near(insert("1/4-20").unwrap().depth, 13.7);
    }

    /// Size, close, normal and loose fit, typed a second time and on its own, so that one wrong key shows. Neither copy was
    /// compared with the printed standards.
    const HOLES: &str = "
        M1.6 1.7 1.8 2    M2 2.2 2.4 2.6    M2.5 2.7 2.9 3.1  M3 3.2 3.4 3.6    M4 4.3 4.5 4.8    M5 5.3 5.5 5.8
        M6 6.4 6.6 7      M8 8.4 9 10       M10 10.5 11 12    M12 13 13.5 14.5  M14 15 15.5 16.5  M16 17 17.5 18.5
        M18 19 20 21      M20 21 22 24      M22 23 24 26      M24 25 26 28      M27 28 30 32      M30 31 33 35
        M33 34 36 38      M36 37 39 42      M39 40 42 45      M42 43 45 48      M45 46 48 52      M48 50 52 56
        M52 54 56 62      M56 58 62 66      M64 66 70 74
        #0 .067 .076 .094    #1 .081 .089 .104    #2 .094 .102 .116    #3 .106 .116 .128    #4 .120 .128 .144
        #5 .141 .156 .172    #6 .154 .170 .185    #8 .180 .196 .213    #10 .206 .221 .238   1/4 .266 .281 .297
        5/16 .328 .344 .359  3/8 .391 .406 .422   7/16 .453 .469 .484  1/2 .531 .562 .609   5/8 .656 .688 .734
        3/4 .781 .812 .906   7/8 .906 .938 1.031  1 1.031 1.094 1.156  1-1/8 1.156 1.219 1.312";

    #[test]
    fn holes_for_screws_typed_again() {
        let words: Vec<&str> = HOLES.split_whitespace().collect();
        assert_eq!(words.len(), 4 * 46);
        for row in words.chunks(4) {
            let unit = if row[0].starts_with('M') { 1.0 } else { INCH };
            for (fit, wanted) in [Fit::Close, Fit::Normal, Fit::Loose].into_iter().zip(&row[1..]) {
                let found = clearance(row[0], fit).unwrap() / unit;
                assert!((found - wanted.parse::<f64>().unwrap()).abs() < 1e-9, "{} {fit:?}: {found}", row[0]);
            }
        }
    }

    #[test]
    fn what_no_table_holds_is_refused() {
        for name in ["", "M", "6", "M0.5", "M11", "Mnan", "#7", "2", "M6x2"] {
            assert_eq!(clearance(name, Fit::Normal).unwrap_err().fault, Fault::Refused, "{name}");
            assert_eq!(thread(name).unwrap_err().fault, Fault::Refused, "{name}");
            assert_eq!(seat(name, Head::Socket).unwrap_err().fault, Fault::Refused, "{name}");
            assert_eq!(seat(name, Head::Flat).unwrap_err().fault, Fault::Refused, "{name}");
            assert_eq!(insert(name).unwrap_err().fault, Fault::Refused, "{name}");
            assert_eq!(pipe(name).unwrap_err().fault, Fault::Refused, "{name}");
        }
        assert_eq!(thread("1/4-20 UNF").unwrap_err().fault, Fault::Refused);
        assert_eq!(pipe("G 9").unwrap_err().fault, Fault::Refused);
        assert_eq!(seat("1/4", Head::Hexagon).unwrap_err().fault, Fault::Missing);
    }
}
