// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Packing of boxes and rectangles, proved by formulas, by a brute-force check of its own and by the comparison with a
//! simple packing in shelves that is written here.

use feature::{Arrangement, Board, Box3, Container, Packing, Poses, Rect, arrange_boxes, arrange_rectangles};
use num::{Fault, Vec3};

const ROUNDING: f64 = 1e-6;

fn boxes(length: f64, width: f64, height: f64, count: u32, poses: Poses) -> Box3 {
    Box3 { size: Vec3::new(length, width, height), count, poses, fragile: false }
}

fn crate_of(length: f64, width: f64, height: f64, count: u32) -> Container {
    Container { size: Vec3::new(length, width, height), count, open: None }
}

fn options(gap: f64, wall: f64, support: f64) -> Packing {
    Packing { gap, wall, support }
}

fn list(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// Looks at every pair and every wall in a second way: the answer must hold without knowing how it was made.
fn check(result: &Arrangement, kinds: &[Box3], containers: &[Container], options: &Packing) {
    for (i, a) in result.placed.iter().enumerate() {
        let (low, size) = (list(a.at), list(a.size));
        let container = containers[result.containers[a.container].kind];
        let inner = list(container.size);
        for k in 0..3 {
            let floor = if k == 2 && options.support > 0.0 { 0.0 } else { options.wall };
            assert!(low[k] >= floor - ROUNDING, "piece {i} goes below the start on axis {k}");
            assert!(low[k] + size[k] <= inner[k] - options.wall + ROUNDING, "piece {i} leaves on axis {k}");
        }
        // The size is a permutation of the kind's sizes, allowed by its poses.
        let own = list(kinds[a.item].size);
        let turned: [f64; 3] = a.pose.0.map(|j| own[j]);
        assert_eq!(turned, size, "piece {i}");
        match kinds[a.item].poses {
            Poses::Fixed => assert_eq!(size, own),
            Poses::Upright => assert_eq!(size[2], own[2]),
            Poses::All => {}
        }
        // All eight corners of the box at the origin go to the corners of its place, and the matrix only turns.
        assert!((a.place.determinant() - 1.0).abs() < 1e-12);
        for corner in 0..8 {
            let c = [0, 1, 2].map(|k| if corner >> k & 1 == 1 { own[k] } else { 0.0 });
            let p = list(a.place.point(Vec3::new(c[0], c[1], c[2])));
            for k in 0..3 {
                let to_low = (p[k] - low[k]).abs();
                let to_high = (p[k] - low[k] - size[k]).abs();
                assert!(to_low.min(to_high) < ROUNDING, "piece {i} corner {corner}");
            }
        }
        for (j, b) in result.placed.iter().enumerate().skip(i + 1) {
            if a.container != b.container {
                continue;
            }
            let (other, big) = (list(b.at), list(b.size));
            // The distance along each axis; below 0 the two share a stretch of it.
            let apart = [0, 1, 2].map(|k| (other[k] - low[k] - size[k]).max(low[k] - other[k] - big[k]));
            let need = [options.gap, options.gap, if options.support > 0.0 { 0.0 } else { options.gap }];
            assert!((0..3).any(|k| apart[k] >= need[k] - ROUNDING), "pieces {i} and {j}: {apart:?}");
        }
        if options.support > 0.0 && low[2] > ROUNDING {
            let mut held = 0.0;
            for b in result.placed.iter().filter(|b| b.container == a.container) {
                if (b.at.z + b.size.z - low[2]).abs() > ROUNDING {
                    continue;
                }
                let x = (low[0] + size[0]).min(b.at.x + b.size.x) - low[0].max(b.at.x);
                let y = (low[1] + size[1]).min(b.at.y + b.size.y) - low[1].max(b.at.y);
                if x > ROUNDING && y > ROUNDING {
                    held += x * y;
                    assert!(!kinds[b.item].fragile, "piece {i} stands on a fragile one");
                }
            }
            assert!(held >= (options.support - 1e-6) * size[0] * size[1], "piece {i} is held on {held}");
        }
    }
    let all: usize = kinds.iter().map(|k| k.count as usize).sum();
    assert_eq!(result.placed.len() + result.left.len(), all);
}

/// Arranges, checks in the second way, and runs twice: the same input gives the same answer.
fn arranged(kinds: &[Box3], containers: &[Container], options: &Packing) -> Arrangement {
    let result = arrange_boxes(kinds, containers, options).unwrap();
    check(&result, kinds, containers, options);
    assert_eq!(result, arrange_boxes(kinds, containers, options).unwrap());
    result
}

#[test]
fn cubes_fill_a_container() {
    let result =
        arranged(&[boxes(10.0, 10.0, 10.0, 24, Poses::Fixed)], &[crate_of(40.0, 30.0, 20.0, 1)], &Packing::default());
    assert_eq!((result.placed.len(), result.left.len()), (24, 0));
    assert!((result.containers[0].share - 1.0).abs() < 1e-12);
    assert_eq!(result.containers[0].used, Vec3::new(40.0, 30.0, 20.0));
}

/// floor((L - 2b + g) / (a + g)) cubes of side a stand on a length L with walls b and gap g.
#[test]
fn the_gap_and_the_walls_give_the_known_count() {
    let count = |room: f64, a: f64, g: f64| ((room + g) / (a + g)).floor() as u32;
    for (l, w, h, a, g, b) in
        [(100.0, 60.0, 35.0, 10.0, 2.0, 3.0), (120.0, 90.0, 40.0, 17.0, 1.5, 0.0), (34.0, 34.0, 34.0, 10.0, 2.0, 0.0)]
    {
        // In a build space the gap and the walls hold in all directions.
        let free = count(l - 2.0 * b, a, g) * count(w - 2.0 * b, a, g) * count(h - 2.0 * b, a, g);
        let result = arranged(&[boxes(a, a, a, free + 3, Poses::All)], &[crate_of(l, w, h, 1)], &options(g, b, 0.0));
        assert_eq!((result.placed.len() as u32, result.left.len()), (free, 3), "{l} {w} {h}");
        // Standing on each other they touch, and the floor is no wall.
        let stacked = count(l - 2.0 * b, a, g) * count(w - 2.0 * b, a, g) * count(h - b, a, 0.0);
        let result = arranged(&[boxes(a, a, a, stacked + 1, Poses::All)], &[crate_of(l, w, h, 1)], &options(g, b, 1.0));
        assert_eq!((result.placed.len() as u32, result.left.len()), (stacked, 1), "{l} {w} {h}");
    }
}

#[test]
fn bricks_fill_a_cube_in_every_pose() {
    let result =
        arranged(&[boxes(10.0, 20.0, 20.0, 16, Poses::All)], &[crate_of(40.0, 40.0, 40.0, 1)], &Packing::default());
    assert_eq!(result.left, []);
    assert!((result.containers[0].share - 1.0).abs() < 1e-12);
}

#[test]
fn turning_is_only_what_is_allowed() {
    for (poses, placed) in [(Poses::All, 1), (Poses::Upright, 0), (Poses::Fixed, 0)] {
        let result = arranged(&[boxes(5.0, 5.0, 30.0, 1, poses)], &[crate_of(30.0, 5.0, 5.0, 1)], &Packing::default());
        assert_eq!(result.placed.len(), placed, "{poses:?}");
    }
    for (poses, placed) in [(Poses::Upright, 1), (Poses::Fixed, 0)] {
        let result = arranged(&[boxes(30.0, 5.0, 5.0, 1, poses)], &[crate_of(5.0, 30.0, 5.0, 1)], &Packing::default());
        assert_eq!(result.placed.len(), placed, "{poses:?}");
    }
    let plate = [Board { width: 10.0, height: 30.0, count: 1, open: None }];
    for (turn, placed) in [(true, 1), (false, 0)] {
        let result =
            arrange_rectangles(&[Rect { width: 30.0, height: 10.0, count: 1, turn }], &plate, 0.0, 0.0).unwrap();
        assert_eq!(result.placed.len(), placed);
    }
}

#[test]
fn support_and_fragile_boxes() {
    let room = [crate_of(30.0, 10.0, 20.0, 1)];
    let block = boxes(20.0, 10.0, 10.0, 1, Poses::Fixed);
    let plank = boxes(30.0, 10.0, 10.0, 1, Poses::Fixed);
    // The plank cannot rest on the block with two thirds of its base, so it lies below.
    let result = arranged(&[block, plank], &room, &options(0.0, 0.0, 0.75));
    assert_eq!(result.left, []);
    assert_eq!(result.placed[1].at.z, 0.0);
    // Now nothing may stand on the plank, so it goes on the block; that needs a support of two thirds at most.
    let fragile = [block, Box3 { fragile: true, ..plank }];
    let result = arranged(&fragile, &room, &options(0.0, 0.0, 0.75));
    assert_eq!(result.left.len(), 1);
    let result = arranged(&fragile, &room, &options(0.0, 0.0, 0.5));
    assert_eq!(result.left, []);
    assert_eq!(result.placed[1].at.z, 10.0);
    // Two fragile cubes have no place on top of each other.
    let cube = Box3 { fragile: true, ..boxes(10.0, 10.0, 10.0, 2, Poses::All) };
    let result = arranged(&[cube], &[crate_of(10.0, 10.0, 30.0, 1)], &Packing::default());
    assert_eq!(result.left.len(), 1);
}

#[test]
fn a_build_space_keeps_the_gap_above_too() {
    let cube = [boxes(10.0, 10.0, 10.0, 2, Poses::All)];
    let tower = [crate_of(10.0, 10.0, 25.0, 1)];
    let result = arranged(&cube, &tower, &options(2.0, 0.0, 0.0));
    assert_eq!(result.left, []);
    assert!((result.placed[1].at.z - 12.0).abs() < ROUNDING || (result.placed[0].at.z - 12.0).abs() < ROUNDING);
    assert_eq!(arranged(&cube, &tower, &options(6.0, 0.0, 0.0)).left.len(), 1);
}

#[test]
fn containers_are_used_in_order_and_only_when_needed() {
    // A container of 20 x 20 x 10 holds four cubes of 10.
    for (cubes, used) in [(4, 1), (5, 2), (8, 2), (9, 3)] {
        let result = arranged(
            &[boxes(10.0, 10.0, 10.0, cubes, Poses::All)],
            &[crate_of(20.0, 20.0, 10.0, 3)],
            &Packing::default(),
        );
        assert_eq!((result.containers.len(), result.left.len()), (used, 0), "{cubes}");
    }
    let result =
        arranged(&[boxes(10.0, 10.0, 10.0, 14, Poses::All)], &[crate_of(20.0, 20.0, 10.0, 3)], &Packing::default());
    assert_eq!((result.placed.len(), result.left.len()), (12, 2));
    // A box too large for the first kind goes to the second one; small ones still go into the first.
    let kinds = [
        boxes(30.0, 30.0, 30.0, 1, Poses::All),
        boxes(10.0, 10.0, 10.0, 2, Poses::All),
        boxes(50.0, 50.0, 50.0, 1, Poses::All),
    ];
    let containers = [crate_of(20.0, 20.0, 10.0, 1), crate_of(30.0, 30.0, 30.0, 1)];
    let result = arranged(&kinds, &containers, &Packing::default());
    assert_eq!(result.left, [(2, 0)]);
    assert_eq!(result.containers.iter().map(|c| c.kind).collect::<Vec<_>>(), [0, 1]);
    assert!(result.placed.iter().all(|p| p.container == usize::from(p.item == 0)));
}

#[test]
fn an_open_axis_stays_short() {
    let squares = [Rect { width: 10.0, height: 10.0, count: 4, turn: false }];
    let roll = [Board { width: 20.0, height: 1000.0, count: 1, open: Some(1) }];
    let result = arrange_rectangles(&squares, &roll, 0.0, 0.0).unwrap();
    assert_eq!(result.containers[0].used.y, 20.0);
    assert!((result.containers[0].share - 1.0).abs() < 1e-12);
    // In a printer with a free height the same four cubes stay in one layer.
    let open = [Container { open: Some(2), ..crate_of(20.0, 20.0, 500.0, 1) }];
    let result = arranged(&[boxes(10.0, 10.0, 10.0, 4, Poses::All)], &open, &options(0.0, 0.0, 0.0));
    assert_eq!(result.containers[0].used.z, 10.0);
}

/// Cuts a box again and again at random places, so that a perfect packing of the pieces exists.
fn cut_up(seed: u64, size: [f64; 3], pieces: usize) -> Vec<[f64; 3]> {
    let mut state = seed;
    let mut random = move |n: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (state >> 33) % n
    };
    let mut parts = vec![size];
    while parts.len() < pieces {
        let largest = (0..parts.len()).max_by(|&a, &b| volume(parts[a]).total_cmp(&volume(parts[b]))).unwrap();
        let part = parts.swap_remove(largest);
        let axis = (0..3).max_by(|&a, &b| part[a].total_cmp(&part[b])).unwrap();
        let cut = (part[axis] * (30 + random(41)) as f64 / 100.0).round();
        let (mut one, mut two) = (part, part);
        one[axis] = cut;
        two[axis] = part[axis] - cut;
        parts.push(one);
        parts.push(two);
    }
    parts
}

fn volume(s: [f64; 3]) -> f64 {
    s[0] * s[1] * s[2]
}

/// The simple way to compare with: rows along x, rows along y, layers along z, largest first, as given.
fn shelves(pieces: &[[f64; 3]], room: [f64; 3]) -> f64 {
    let mut sorted = pieces.to_vec();
    sorted.sort_by(|a, b| b[2].total_cmp(&a[2]).then(volume(*b).total_cmp(&volume(*a))));
    let (mut x, mut y, mut z, mut row, mut layer, mut placed) = (0.0, 0.0, 0.0, 0.0_f64, 0.0_f64, 0.0);
    for p in sorted {
        if x + p[0] > room[0] {
            (x, y, row) = (0.0, y + row, 0.0);
        }
        if y + p[1] > room[1] {
            (x, y, z, row, layer) = (0.0, 0.0, z + layer, 0.0, 0.0);
        }
        if p[0] <= room[0] && p[1] <= room[1] && z + p[2] <= room[2] {
            (x, row, layer, placed) = (x + p[0], row.max(p[1]), layer.max(p[2]), placed + volume(p));
        }
    }
    placed / volume(room)
}

#[test]
fn cut_up_boxes_are_packed_again() {
    let room = [100.0, 80.0, 60.0];
    let (mut full, mut lowest) = (0, 1.0_f64);
    for (seed, count) in [(1, 10), (2, 15), (3, 20), (4, 25), (5, 30), (6, 40)] {
        let parts = cut_up(seed, room, count);
        let kinds: Vec<Box3> = parts.iter().map(|p| boxes(p[0], p[1], p[2], 1, Poses::All)).collect();
        let result = arranged(&kinds, &[crate_of(room[0], room[1], room[2], 1)], &Packing::default());
        let share = result.containers[0].share;
        let simple = shelves(&parts, room);
        println!("guillotine seed {seed}: {count} boxes, filled {share:.4}, shelves {simple:.4}");
        assert!(share <= 1.0 + 1e-9 && share >= simple, "seed {seed}");
        full += u32::from(share > 1.0 - 1e-9);
        lowest = lowest.min(share);
    }
    println!("guillotine: {full} of 6 filled completely, the lowest {lowest:.4}");
}

/// The smallest perfect squared square: 21 squares of different sizes fill a square of side 112 (Duijvestijn 1978).
#[test]
fn the_squared_square_of_order_21() {
    let sides = [
        50.0, 35.0, 27.0, 8.0, 19.0, 15.0, 17.0, 11.0, 6.0, 24.0, 29.0, 25.0, 9.0, 2.0, 7.0, 18.0, 16.0, 42.0, 4.0,
        37.0, 33.0,
    ];
    assert_eq!(sides.iter().map(|s| s * s).sum::<f64>(), 112.0 * 112.0);
    let rects: Vec<Rect> = sides.iter().map(|&s| Rect { width: s, height: s, count: 1, turn: false }).collect();
    let plate = [Board { width: 112.0, height: 112.0, count: 1, open: None }];
    let result = arrange_rectangles(&rects, &plate, 0.0, 0.0).unwrap();
    let kinds: Vec<Box3> = sides.iter().map(|&s| boxes(s, s, 1.0, 1, Poses::Fixed)).collect();
    check(&result, &kinds, &[crate_of(112.0, 112.0, 1.0, 1)], &options(0.0, 0.0, 0.0));
    let parts: Vec<[f64; 3]> = sides.iter().map(|&s| [s, s, 1.0]).collect();
    let simple = shelves(&parts, [112.0, 112.0, 1.0]);
    let share = result.containers[0].share;
    println!("squared square: filled {share:.4}, {} left, shelves {simple:.4}", result.left.len());
    assert!(share >= simple && share <= 1.0 + 1e-9);
}

#[test]
fn mixed_pieces_with_gap_walls_and_support() {
    let kinds = [
        boxes(60.0, 40.0, 30.0, 12, Poses::Upright),
        boxes(35.0, 35.0, 35.0, 10, Poses::All),
        Box3 { fragile: true, ..boxes(50.0, 30.0, 20.0, 5, Poses::Upright) },
        boxes(90.0, 20.0, 15.0, 6, Poses::All),
        boxes(25.0, 25.0, 60.0, 8, Poses::Fixed),
    ];
    let containers = [crate_of(200.0, 150.0, 120.0, 3)];
    for o in [options(0.0, 0.0, 0.75), options(3.0, 5.0, 1.0), options(2.0, 4.0, 0.0), options(0.5, 0.0, 0.3)] {
        let result = arranged(&kinds, &containers, &o);
        println!(
            "mixed {o:?}: {} placed in {} containers, {} left",
            result.placed.len(),
            result.containers.len(),
            result.left.len()
        );
        assert!(result.left.is_empty());
    }
}

#[test]
fn two_hundred_boxes_are_quick() {
    let kinds: Vec<Box3> = (0..20)
        .map(|i| {
            boxes(
                20.0 + f64::from(i % 7) * 7.0,
                15.0 + f64::from(i % 5) * 9.0,
                10.0 + f64::from(i % 3) * 11.0,
                10,
                Poses::All,
            )
        })
        .collect();
    let containers = [crate_of(300.0, 250.0, 200.0, 5)];
    let start = std::time::Instant::now();
    let result = arrange_boxes(&kinds, &containers, &options(1.0, 2.0, 0.75)).unwrap();
    let time = start.elapsed().as_secs_f64();
    check(&result, &kinds, &containers, &options(1.0, 2.0, 0.75));
    println!("200 boxes: {time:.2} s, {} containers, {} left", result.containers.len(), result.left.len());
    assert!(result.left.is_empty());
    assert!(cfg!(debug_assertions) || time < 8.0, "{time}");
}

#[test]
fn wrong_input_is_refused() {
    let good = boxes(10.0, 10.0, 10.0, 1, Poses::All);
    let room = crate_of(50.0, 50.0, 50.0, 1);
    let fault =
        |kinds: &[Box3], containers: &[Container], o: &Packing| arrange_boxes(kinds, containers, o).unwrap_err().fault;
    let o = Packing::default();
    for bad in [f64::NAN, f64::INFINITY, 0.0, -1.0, 2e7] {
        assert_eq!(fault(&[Box3 { size: Vec3::new(bad, 1.0, 1.0), ..good }], &[room], &o), Fault::Refused, "{bad}");
        assert_eq!(
            fault(&[good], &[Container { size: Vec3::new(50.0, bad, 50.0), ..room }], &o),
            Fault::Refused,
            "{bad}"
        );
    }
    assert_eq!(fault(&[Box3 { count: 0, ..good }], &[room], &o), Fault::Refused);
    assert_eq!(fault(&[], &[room], &o), Fault::Refused);
    assert_eq!(fault(&[good], &[], &o), Fault::Refused);
    for o in [
        options(-1.0, 0.0, 0.5),
        options(0.0, -0.1, 0.5),
        options(f64::NAN, 0.0, 0.5),
        options(0.0, 0.0, 1.5),
        options(0.0, 0.0, -0.1),
    ] {
        assert_eq!(fault(&[good], &[room], &o), Fault::Refused, "{o:?}");
    }
    assert_eq!(fault(&[good], &[room], &options(0.0, 25.0, 0.5)), Fault::Refused);
    assert_eq!(fault(&[good], &[Container { open: Some(3), ..room }], &o), Fault::Argument);
    assert_eq!(fault(&[Box3 { count: 100_000, ..good }], &[room], &o), Fault::Limit);
    assert_eq!(fault(&[good], &[Container { count: 100_000, ..room }], &o), Fault::Limit);
    let rect = Rect { width: 5.0, height: 5.0, count: 1, turn: true };
    let plate = Board { width: 20.0, height: 20.0, count: 1, open: None };
    let fault = |r: Rect, p: Board, gap: f64| arrange_rectangles(&[r], &[p], gap, 0.0).unwrap_err().fault;
    assert_eq!(fault(Rect { width: f64::NAN, ..rect }, plate, 0.0), Fault::Refused);
    assert_eq!(fault(rect, Board { height: -3.0, ..plate }, 0.0), Fault::Refused);
    assert_eq!(fault(rect, plate, -1.0), Fault::Refused);
    assert_eq!(fault(rect, Board { open: Some(2), ..plate }, 0.0), Fault::Argument);
}
