// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! OFF files (Object File Format of Geomview): the points, then the faces by the numbers of their points, as text.

use crate::model::{Corners, Unit};
use crate::text::{Words, count, decimal, number, whole};
use crate::{Error, Model, Triangles};
use num::Vec3;

/// The mesh in a file, in millimetres where its numbers are in `unit`: the format does not say which one it is.
///
/// Read are files that begin with OFF, with COFF and NOFF for points with colours and normals, with ST for places on a
/// picture, and without any word. Faces with more than three corners become triangles; the colour of a face becomes a look.
/// Refused are the binary kind and points with four and more numbers (4OFF, nOFF).
pub fn read(data: &[u8], unit: Unit) -> Result<Model, Error> {
    let mut words = Lines { words: Words::new(data) };
    let mut line = words.next().ok_or_else(|| Error::new("the OFF file", "it is empty"))?;
    let (mut has_places, mut has_colours, mut has_normals) = (false, false, false);
    let first = line.clone().next_here().unwrap_or_default();
    if !first.first().is_some_and(u8::is_ascii_digit) || first.ends_with(b"OFF") {
        let head = first.strip_suffix(b"OFF").ok_or_else(|| line.error("an OFF file begins with OFF"))?;
        let head = head.strip_prefix(b"ST").map_or(head, |rest| {
            has_places = true;
            rest
        });
        let head = head.strip_prefix(b"C").map_or(head, |rest| {
            has_colours = true;
            rest
        });
        let head = head.strip_prefix(b"N").map_or(head, |rest| {
            has_normals = true;
            rest
        });
        if !head.is_empty() {
            return Err(line.error("points with more than three numbers are not read"));
        }
        line.next_here();
        match line.clone().next_here() {
            Some(word) if word.eq_ignore_ascii_case(b"BINARY") => {
                return Err(line.error("the binary kind of OFF files is not read"));
            }
            Some(_) => {}
            None => line = words.next().ok_or_else(|| line.error("the file ends before the number of its points"))?,
        }
    }
    let mut size = || line.next_here().and_then(whole).ok_or_else(|| line.error("the numbers of points and faces"));
    let (points, faces) = (size()?, size()?);
    // A point has three numbers and a face four, so a small file cannot ask for much memory
    if points > data.len() / 5 || faces > data.len() / 4 {
        return Err(line.error("it says more points and faces than the file can have"));
    }
    let mut part = Triangles { points: Vec::with_capacity(points), ..Triangles::default() };
    let (mut normals, mut colours, mut places) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..points {
        let mut line = words.next().ok_or_else(|| words.words.error("the file ends within its points"))?;
        let mut value = || line.next_here().and_then(number);
        let mut some = |n: usize| -> Option<[f64; 3]> {
            let mut found = [0.0; 3];
            found[..n].iter_mut().try_for_each(|v| value().map(|x| *v = x))?;
            Some(found)
        };
        let wrong = "a point with too few numbers";
        let Some([x, y, z]) = some(3) else { return Err(line.error(wrong)) };
        part.points.push(Vec3::new(x, y, z) * unit.size());
        if has_normals {
            let Some(normal) = some(3) else { return Err(line.error(wrong)) };
            normals.push(normal.map(|v| v as f32));
        }
        if has_colours {
            // Two more numbers can follow for the place on a picture
            let behind = if has_places { 2 } else { 0 };
            let colour = colour(&mut line, behind)?.ok_or_else(|| line.error("a point without its colour"))?;
            colours.push(colour);
        }
        if has_places {
            let mut value = || line.next_here().and_then(number);
            let Some((u, v)) = value().zip(value()) else { return Err(line.error(wrong)) };
            places.push([u as f32, v as f32]);
        }
    }
    if !part.points.iter().all(|p| p.is_finite()) {
        return Err(Error::new("the OFF file", "a point is too far away"));
    }
    let mut model = Model::default();
    let mut corners = Corners::default();
    let (mut ring, mut around) = (Vec::new(), Vec::new());
    for face in 0..faces {
        let mut line = words.next().ok_or_else(|| words.words.error("the file ends within its faces"))?;
        let n =
            line.next_here().and_then(whole).ok_or_else(|| line.error("a face begins with its number of corners"))?;
        ring.clear();
        for _ in 0..n {
            let corner = line.next_here().and_then(whole).filter(|&corner| corner < points);
            ring.push(corner.ok_or_else(|| line.error("a corner of a face that is no point of the file"))? as u32);
        }
        if n < 3 {
            if n == 2 {
                part.lines.push(ring.clone());
            } else {
                model.leave_out("faces with fewer than two corners");
            }
            continue;
        }
        around.clear();
        around.extend(ring.iter().map(|&corner| part.points[corner as usize]));
        corners.cut(&around).map_err(|what| line.error(format!("face {face}: {what}")))?;
        let look = colour(&mut line, 0)?.map(|rgba| model.look_of(rgba) as u32);
        if look.is_some() {
            part.looks.resize(part.triangles.len(), None);
        }
        for triangle in &corners.triangles {
            let triangle = triangle.map(|i| ring[i as usize]);
            part.triangles.push(triangle);
            if look.is_some() || !part.looks.is_empty() {
                part.looks.push(look);
            }
            let at = triangle.map(|corner| corner as usize);
            if has_normals {
                part.normals.push(at.map(|i| normals[i]));
            }
            if has_colours {
                part.colours.push(at.map(|i| colours[i]));
            }
            if has_places {
                part.places.push(at.map(|i| places[i]));
            }
        }
    }
    model.add(part, None);
    if model.items.is_empty() { Err(Error::new("the OFF file", "it has no faces")) } else { Ok(model) }
}

/// Lines with something on them, without remarks.
struct Lines<'a> {
    words: Words<'a>,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Option<Words<'a>> {
        while self.words.at < self.words.data.len() {
            let start = self.words.at;
            self.words.line();
            // The line keeps its place in the file for the errors
            let mut line = Words { data: &self.words.data[..self.words.at], at: start };
            if let Some(length) = self.words.data[start..self.words.at].iter().position(|&b| b == b'#') {
                line.data = &self.words.data[..start + length];
            }
            if line.clone().next_here().is_some_and(|word| !word.is_empty()) {
                return Some(line);
            }
        }
        None
    }
}

/// The colour at the end of a line, of which the last `behind` words are something else: three or four numbers, up to 255
/// where they are whole and up to 1 where they have a point. `None` for nothing, and for the number of a colour in a list
/// that only the program knows.
fn colour(line: &mut Words, behind: usize) -> Result<Option<[u8; 4]>, Error> {
    let mut rest = line.clone();
    let count = std::iter::from_fn(|| rest.next_here()).filter(|word| !word.is_empty()).count().saturating_sub(behind);
    if count < 3 {
        return Ok(None);
    }
    let mut colour = [255; 4];
    let mut words = [&b""[..]; 4];
    let count = count.min(4);
    words[..count].iter_mut().for_each(|word| *word = line.next_here().unwrap_or_default());
    let is_part = words[..count].iter().any(|word| word.iter().any(|b| b".eE".contains(b)));
    for (byte, word) in colour.iter_mut().zip(&words[..count]) {
        let value = number(word).ok_or_else(|| line.error("a colour that is no number"))?;
        *byte = (if is_part { value * 255.0 } else { value }).round().clamp(0.0, 255.0) as u8;
    }
    Ok(Some(colour))
}

/// A model at its places as one mesh, with lengths in `unit` and a colour for each face where the model has looks. Points
/// are written to a millionth of a millimetre. Names, normals and lines are left out.
pub fn write(model: &Model, unit: Unit) -> Result<Vec<u8>, Error> {
    let all = model.joined()?;
    let mut out = b"OFF\n".to_vec();
    for value in [all.points.len(), all.triangles.len()] {
        count(&mut out, value);
        out.push(b' ');
    }
    out.extend_from_slice(b"0\n");
    for p in &all.points {
        let p = *p / unit.size();
        for (value, end) in [(p.x, b' '), (p.y, b' '), (p.z, b'\n')] {
            decimal(&mut out, value, unit.decimals());
            out.push(end);
        }
    }
    let colours: Vec<[u8; 4]> = model.looks.iter().map(crate::Look::bytes).collect();
    let mut faces = all.triangles.iter();
    for item in &model.items {
        let part = &model.parts[item.part];
        for number in 0..part.triangles.len() {
            let Some(corners) = faces.next() else { break };
            out.push(b'3');
            for corner in corners {
                out.push(b' ');
                count(&mut out, *corner as usize);
            }
            if let Some(look) = part.look_at(number) {
                let [r, g, b, cover] = colours[look];
                let parts = if cover == 255 { vec![r, g, b] } else { vec![r, g, b, cover] };
                for part in parts {
                    out.push(b' ');
                    count(&mut out, usize::from(part));
                }
            }
            out.push(b'\n');
        }
    }
    Ok(out)
}
