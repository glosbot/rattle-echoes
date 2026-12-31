// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Records of every kind in the sample files, damaged one at a time: a reader that is told to go on reaches the end of the file.

use io::step::{Reading, read, read_with};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What is put before the first value of a record: letters that are none, a record that is not there, one value more.
const DAMAGE: [&str; 3] = ["$$,", "#99999999,", "'x',"];
/// No more records than this of one kind in one file.
const RECORDS: usize = 3;

#[test]
fn one_damaged_record_ends_no_reading() {
    let folder = std::fs::read_dir("tests/step").expect("the samples are there");
    let mut files: Vec<PathBuf> = folder.map(|file| file.expect("a file").path()).collect();
    files.sort();
    let (mut tried, mut ended) = (0, Vec::new());
    for path in files {
        let bytes = std::fs::read(&path).expect("the file can be read");
        let Ok(text) = std::str::from_utf8(&bytes) else { continue };
        if bytes.len() > 150_000 || read(&bytes).is_err() {
            continue;
        }
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for (start, _) in text.match_indices("\n#") {
            let Some(open) = text[start..].find('(') else { continue };
            let kind = text[start..start + open].split('=').next_back().unwrap_or_default();
            let count = kinds.entry(kind.trim()).or_default();
            *count += 1;
            if *count > RECORDS {
                continue;
            }
            let (before, after) = text.split_at(start + open + 1);
            for damage in DAMAGE {
                tried += 1;
                let data = format!("{before}{damage}{after}");
                let way = Reading { keep_going: true, ..Reading::default() };
                if let Err(error) = read_with(data.as_bytes(), &way) {
                    ended.push(format!("{} {damage} {}: {error}", path.display(), before[start..].trim()));
                }
            }
        }
    }
    assert!(tried > 10_000, "only {tried} files were damaged");
    assert!(ended.is_empty(), "{} of {tried} ended:\n{}", ended.len(), ended[..ended.len().min(20)].join("\n"));
}
