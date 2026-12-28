// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lines of text against HarfBuzz. `font_shaping.py` wrote the table.

use io::font::Face;
use sketch::letters::{Font, Run, Shaping};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Every letter that HarfBuzz sets, at the same place, to a 64th of a unit and what the rounding of its sums adds.
/// `worst` is what lies beyond the rounding that is allowed for the letters of variable fonts.
#[test]
#[ignore = "needs free fonts and the table that font_shaping.py writes with HarfBuzz"]
fn the_same_as_harfbuzz() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out/shaped.txt");
    let table = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut faces: BTreeMap<String, Face> = BTreeMap::new();
    let mut counts: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    let (mut worst, mut letters) = (0.0f64, 0);
    let mut wrong = 0;
    for line in table.lines() {
        let parts: Vec<&str> = line.split('|').collect();
        let (file, features, language) = (parts[0], parts[3], parts[4]);
        let face = faces.entry(format!("{file} {}", parts[7])).or_insert_with(|| {
            let face = Face::read(std::fs::read(file).unwrap(), 0).unwrap_or_else(|error| panic!("{file}: {error}"));
            let place = parts[7].split(',').filter_map(|axis| axis.split_once('='));
            let place: Vec<(&str, f64)> = place.map(|(axis, value)| (axis, value.parse().unwrap())).collect();
            if place.is_empty() { face } else { face.varied(&place).unwrap() }
        });
        let text: Vec<char> =
            parts[1].split(' ').map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap()).collect();
        let mut shaping = Shaping::default();
        if features != "-" {
            for feature in features.split(',') {
                let (name, value) = feature.split_once('=').unwrap();
                shaping.features.push((name.to_string(), value.parse().unwrap()));
            }
        }
        if language == "sr" {
            shaping.language = Some("SRB ".to_string());
        }
        let run = Run {
            text: &text,
            from: 0,
            to: text.len(),
            right_to_left: parts[2] == "rtl",
            down: parts[2] == "ttb",
            shaping: &shaping,
        };
        let told: Vec<f64> = parts[6].split(' ').filter(|w| !w.is_empty()).map(|w| w.parse().unwrap()).collect();
        let count = counts.entry(file.rsplit('/').next().unwrap().to_string()).or_default();
        count[1] += 1;
        let words: String = text.iter().collect();
        let mut pen = 0.0;
        let mut ours = Vec::new();
        match face.shaped(&run) {
            Ok(sets) => {
                for set in sets {
                    let place =
                        if run.down { [set.shift.x, pen + set.shift.y] } else { [pen + set.shift.x, set.shift.y] };
                    ours.extend([f64::from(set.glyph), place[0], place[1]]);
                    pen += if run.down { -set.advance } else { set.advance };
                }
                ours.push(pen);
            }
            Err(error) => {
                // A mark for which the font has no place is refused; HarfBuzz guesses one.
                if error.text.contains("where the accent")
                    || error.text.contains("no letter for")
                    || error.text.contains("joins the letters beside it")
                {
                    count[0] += 1;
                    continue;
                }
                println!("{file} {words:?}: {error}");
                wrong += 1;
                continue;
            }
        }
        let mut told = told;
        told.push(parts[5].parse().unwrap());
        letters += ours.len() / 3;
        let glyphs = |list: &[f64]| list.chunks_exact(3).map(|c| c[0]).collect::<Vec<_>>();
        // Away from the usual place of a variable font, HarfBuzz rounds every width to whole units, and we do not.
        let rounding = if parts[7] == "-" { 0.0 } else { 0.5 };
        let far = ours.iter().zip(&told).enumerate().map(|(i, (a, b))| (a - b).abs() - rounding * (i / 3) as f64);
        let far = far.fold(0.0, f64::max);
        if glyphs(&ours) != glyphs(&told) || far > 0.6 {
            wrong += 1;
            println!("{file} {words:?} {} {features}\n  ours {ours:?}\n  told {told:?}", parts[1]);
        } else {
            worst = worst.max(far);
        }
    }
    for (file, [refused, all]) in &counts {
        println!("{file}: {all} lines, {refused} refused");
    }
    println!("{letters} letters, the largest difference is {worst} units, {wrong} lines differ");
    assert_eq!(wrong, 0);
}
