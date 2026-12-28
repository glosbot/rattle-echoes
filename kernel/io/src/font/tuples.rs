// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The tuple variations of 'gvar' and 'cvar': for some places of a variable font, how far the points of a letter or the
//! distances of its programs have moved.

use super::Result;
use super::bytes::Bytes;
use super::store::{fixed14, scalar};

/// The changes of one set for a place: which items, and by how much each.
pub(crate) struct Set {
    /// How much the set counts at the place.
    pub scalar: f64,
    /// The items that have a change, `None` for all of them.
    pub items: Option<Vec<usize>>,
    /// One list for each number that an item has (x and y for a point).
    pub deltas: Vec<Vec<f64>>,
}

/// Where the sets lie and what they share.
pub(crate) struct Sets<'a> {
    /// The data from which the offset to the sets' numbers counts.
    pub data: Bytes<'a>,
    /// Where the count of sets stands; the offset follows, and after it the sets' descriptions.
    pub at: usize,
    pub axes: usize,
    /// The peaks that sets of 'gvar' can name, one number for each axis, one after the other.
    pub shared: &'a [f64],
}

/// All sets that count at `place`. `items` is how many items there are, and `each` how many numbers one item has.
pub(crate) fn read(sets: &Sets<'_>, place: &[f64], items: usize, each: usize) -> Result<Vec<Set>> {
    let Sets { data, at, axes, shared } = *sets;
    if axes != place.len() {
        return Err(data.wrong("has variations for another number of axes"));
    }
    let count = data.u16(at)?;
    let mut numbers = data.from(usize::from(data.u16(at + 2)?))?;
    let shared_points = if count & 0x8000 != 0 {
        let (points, used) = packed_points(numbers)?;
        numbers = numbers.from(used)?;
        Some(points)
    } else {
        None
    };
    let mut header = at + 4;
    let mut out = Vec::new();
    for _ in 0..count & 0x0FFF {
        let size = usize::from(data.u16(header)?);
        let index = data.u16(header + 2)?;
        header += 4;
        let mut region = vec![[0.0; 3]; axes];
        if index & 0x8000 != 0 {
            for (axis, numbers) in region.iter_mut().enumerate() {
                numbers[1] = fixed14(data, header + 2 * axis)?;
            }
            header += 2 * axes;
        } else {
            let start = usize::from(index & 0x0FFF) * axes;
            let Some(peaks) = shared.get(start..start + axes) else {
                return Err(data.wrong("names a place that it does not list"));
            };
            for (numbers, &peak) in region.iter_mut().zip(peaks) {
                numbers[1] = peak;
            }
        }
        if index & 0x4000 != 0 {
            for (axis, numbers) in region.iter_mut().enumerate() {
                numbers[0] = fixed14(data, header + 2 * axis)?;
                numbers[2] = fixed14(data, header + 2 * axes + 2 * axis)?;
            }
            header += 4 * axes;
        } else {
            for numbers in &mut region {
                (numbers[0], numbers[2]) = (numbers[1].min(0.0), numbers[1].max(0.0));
            }
        }
        let own = numbers.part(0, size)?;
        numbers = numbers.from(size)?;
        let scalar = scalar(&region, place);
        if scalar == 0.0 {
            continue;
        }
        let (mut points, mut used) = (shared_points.clone().flatten(), 0);
        if index & 0x2000 != 0 {
            let (own_points, length) = packed_points(own)?;
            (points, used) = (own_points, length);
        }
        if let Some(points) = &points
            && points.iter().any(|&point| point >= items)
        {
            return Err(data.wrong("moves a point that a letter does not have"));
        }
        let n = points.as_ref().map_or(items, Vec::len);
        let values = packed_deltas(own.from(used)?, n * each)?;
        let deltas = (0..each).map(|k| values[k * n..(k + 1) * n].to_vec()).collect();
        out.push(Set { scalar, items: points, deltas });
    }
    Ok(out)
}

/// A packed list of numbers of items, and how many bytes it took. `None` means all.
fn packed_points(data: Bytes<'_>) -> Result<(Option<Vec<usize>>, usize)> {
    let mut count = usize::from(data.u8(0)?);
    let mut at = 1;
    if count == 0 {
        return Ok((None, at));
    }
    if count & 0x80 != 0 {
        count = (count & 0x7F) << 8 | usize::from(data.u8(at)?);
        at += 1;
    }
    let mut out = Vec::with_capacity(count);
    let mut last = 0usize;
    while out.len() < count {
        let control = data.u8(at)?;
        at += 1;
        for _ in 0..=control & 0x7F {
            let step = if control & 0x80 != 0 {
                at += 2;
                usize::from(data.u16(at - 2)?)
            } else {
                at += 1;
                usize::from(data.u8(at - 1)?)
            };
            last += step;
            out.push(last);
        }
    }
    if out.len() != count {
        return Err(data.wrong("has more points than it says"));
    }
    Ok((Some(out), at))
}

fn packed_deltas(data: Bytes<'_>, count: usize) -> Result<Vec<f64>> {
    let mut out = Vec::with_capacity(count);
    let mut at = 0;
    while out.len() < count {
        let control = data.u8(at)?;
        at += 1;
        for _ in 0..=control & 0x3F {
            out.push(match control & 0xC0 {
                0x80 => 0.0,
                0x40 => {
                    at += 2;
                    f64::from(data.i16(at - 2)?)
                }
                0xC0 => {
                    at += 4;
                    f64::from(data.u32(at - 4)? as i32)
                }
                _ => {
                    at += 1;
                    f64::from(data.u8(at - 1)? as i8)
                }
            });
        }
    }
    if out.len() != count {
        return Err(data.wrong("has more variations than points"));
    }
    Ok(out)
}
