// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Crumbs: pieces and rooms that are too small to count.

use num::Vec3;

/// Takes the crumbs out of a mesh, see [`kept`]. `marks` holds something for each triangle.
pub fn sweep<T>(points: &mut Vec<Vec3>, triangles: &mut Vec<[u32; 3]>, marks: &mut Vec<T>, limit: f64) {
    let kept = kept(points, triangles, limit);
    if kept.iter().all(|&stays| stays) {
        return;
    }
    let mut stays = triangles.iter().map(|t| kept[t[0] as usize]);
    marks.retain(|_| stays.next() == Some(true));
    triangles.retain(|t| kept[t[0] as usize]);
    let mut numbers = Vec::with_capacity(points.len());
    let mut next = 0;
    for &stays in &kept {
        numbers.push(next);
        next += u32::from(stays);
    }
    for corner in triangles.iter_mut().flatten() {
        *corner = numbers[*corner as usize];
    }
    let mut stays = kept.iter();
    points.retain(|_| stays.next() == Some(&true));
}

/// Which points stay without the closed pieces and rooms that are smaller than the limit in every direction, or on the
/// average thinner than a tenth of it. In a shallow corner a single corner of the net can come to lie on the other side by
/// its last digits, and leaves a room of a thousandth of the limit around itself. Where surfaces meet in one line such a
/// room can be longer.
fn kept(points: &[Vec3], triangles: &[[u32; 3]], limit: f64) -> Vec<bool> {
    // Each point leads to another one of its piece, and the last one to itself.
    let mut leads: Vec<u32> = (0..points.len() as u32).collect();
    for t in triangles {
        let first = top(&mut leads, t[0]);
        for &corner in &t[1..] {
            let other = top(&mut leads, corner);
            leads[other as usize] = first;
        }
    }
    let mut boxes = vec![[Vec3::ZERO; 2]; points.len()];
    let tops: Vec<u32> = (0..points.len() as u32).map(|point| top(&mut leads, point)).collect();
    for (point, &top) in tops.iter().enumerate() {
        boxes[point] = [points[top as usize]; 2];
    }
    for (p, &top) in points.iter().zip(&tops) {
        let [low, high] = &mut boxes[top as usize];
        *low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
        *high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
    }
    // Six times the volume and twice the area of each piece
    let mut sizes = vec![(0.0, 0.0); points.len()];
    for t in triangles {
        let top = tops[t[0] as usize] as usize;
        let [a, b, c] = t.map(|corner| points[corner as usize] - points[top]);
        sizes[top].0 += a.dot(b.cross(c));
        sizes[top].1 += (b - a).cross(c - a).length();
    }
    let stays = |point: u32| {
        let top = tops[point as usize] as usize;
        let ([low, high], (volume, area)) = (boxes[top], sizes[top]);
        // A plate has two sides: its thickness is twice the volume by the area.
        (high - low).length() >= limit && 2.0 / 3.0 * f64::abs(volume) >= 0.1 * limit * area
    };
    (0..points.len() as u32).map(stays).collect()
}

/// The point that stands for the piece of this one.
fn top(leads: &mut [u32], mut point: u32) -> u32 {
    while leads[point as usize] != point {
        leads[point as usize] = leads[leads[point as usize] as usize];
        point = leads[point as usize];
    }
    point
}
