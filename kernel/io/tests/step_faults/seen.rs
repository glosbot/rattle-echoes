// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A file as somebody else sees it.

use body::{Body, Shapes};
use geom::{Segment, Surface};
use io::exact::{self, Loop};
use io::step::{self, Header};
use io::{Item, Part, Scene};
use num::Vec3;
use std::path::Path;

/// So many places of an edge are held against its faces.
const PLACES: usize = 64;

pub struct File {
    pub bytes: Vec<u8>,
    pub notes: Vec<String>,
    pub step: step::Step,
    solid: bool,
    /// As the kernel measures the body before it is written.
    pub volume: f64,
    pub area: f64,
}

pub fn written(shapes: &Shapes, body: &Body) -> Result<File, String> {
    let part = Part { name: "part", body, look: None, faces: Vec::new() };
    let items = vec![Item { name: "part", part: 0, place: None }];
    let scene = Scene { name: "scene", program: "tests", shapes, looks: Vec::new(), parts: vec![part], items };
    let made = step::model(&scene).map_err(|error| error.to_string())?;
    let bytes = step::write(&made.model, &Header::default()).map_err(|error| error.to_string())?;
    let step = step::read(&bytes).map_err(|error| error.to_string())?;
    let own = body::measure(shapes, body).map_err(|error| error.text)?;
    Ok(File { bytes, notes: made.notes, step, solid: body.solid, volume: own.volume, area: own.area })
}

impl File {
    pub fn bodies(&self) -> &[exact::Body] {
        &self.step.model.products[0].bodies
    }

    /// The farthest that an edge of the file is from its faces or its corners, and where that is.
    pub fn gap(&self) -> (f64, Vec3) {
        self.bodies().iter().map(gap).fold((0.0, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a })
    }

    /// Whether a body made of the file is the same one, up to a part of 1e-5 of its volume and its area.
    pub fn comes_back(&self) -> Result<(), String> {
        let mut sums = [0.0; 2];
        for exact in self.bodies() {
            let mut shapes = Shapes::default();
            let body = body::faces::body(&mut shapes, exact).map_err(|error| error.text)?;
            let found = body::measure(&shapes, &body).map_err(|error| error.text)?;
            sums = [sums[0] + found.volume, sums[1] + found.area];
        }
        let own = [self.volume, self.area];
        let is_near = sums.iter().zip(own).all(|(a, b)| (a - b).abs() <= 1e-5 * b.abs().max(1e-3));
        if is_near { Ok(()) } else { Err(format!("{sums:?} instead of {own:?}")) }
    }

    /// `NAME.step`, and `NAME.txt` with what `judge.py` holds against it.
    pub fn keep(&self, folder: &Path, name: &str) {
        std::fs::write(folder.join(format!("{name}.step")), &self.bytes).unwrap();
        let solids = if self.solid { self.bodies().len() } else { 0 };
        std::fs::write(folder.join(format!("{name}.txt")), format!("{} {} {solids}\n", self.volume, self.area))
            .unwrap();
    }
}

fn gap(body: &exact::Body) -> (f64, Vec3) {
    let mut most = (body.gap, Vec3::ZERO);
    for face in &body.faces {
        let finder = if let Surface::Spline(spline) = &face.surface { Some(spline.finder()) } else { None };
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                let Segment { curve, start, end } = &body.edges[side.edge as usize].curve;
                for i in 0..=PLACES {
                    let p = curve.point(start + (end - start) * i as f64 / PLACES as f64);
                    let foot = finder.as_ref().map_or_else(|| face.surface.nearest(p), |finder| finder.nearest(p));
                    let far = (face.surface.point(foot.u, foot.v) - p).length();
                    if far > most.0 {
                        most = (far, p);
                    }
                }
            }
        }
    }
    most
}
