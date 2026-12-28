// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! From a scene to coloured dots.

use crate::camera::{Camera, View};
use crate::corners::Corners;
use crate::light::{Light, Screen, Values, nearest, plain};
use crate::line::lines;
use crate::normal::{Normals, Triangle};
use crate::paint::Paint;
use crate::raster::{Band, EDGE, Facet, Layer, NOTHING, PATTERN, PLACES, ROWS, Shelves, facets};
use crate::room::Room;
use crate::scene::Scene;
use io::png::Picture;
use material::Colour;
use num::{Error, Result, Vec3};

/// The widest and highest picture, in dots.
const LARGEST: usize = 16384;

/// What a picture shows besides the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The colour behind the scene.
    pub background: Colour,
    /// Light on the floor below the scene.
    pub floor: Option<Floor>,
    /// Whether there are thin black lines where faces of a body meet, as far as nothing opaque hides them.
    pub edges: bool,
    /// Whether walls get darker towards inner corners and in gaps, as if less of the light around came there.
    pub corners: bool,
}

/// A round patch of light on a level floor. It is seen from above only, hides nothing, and changes nothing in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// The colour of the patch in its middle.
    pub colour: Colour,
    /// The middle of the patch; its z is the height of the floor.
    pub middle: Vec3,
    /// From this distance on, in millimetres, the colour changes to that behind the scene.
    pub from: f64,
    /// At this distance the patch ends. It is larger than `from`.
    pub to: f64,
}

/// Draws a scene, this many dots wide and high.
///
/// Dots at an edge mix what is seen in 16 places of each, so edges are soft. Refused is a size without dots or with more
/// than 16384 in one direction, a camera that says nothing, a patch on the floor that ends before it begins, and a body
/// that stands distorted.
pub fn draw(scene: &Scene, camera: &Camera, width: usize, height: usize, style: &Style) -> Result<Picture> {
    if !(1..=LARGEST).contains(&width) || !(1..=LARGEST).contains(&height) {
        return Err(Error::refused(format!("a picture of {width} x {height} dots cannot be drawn")));
    }
    scene.check()?;
    if style.floor.is_some_and(|floor| !(floor.from < floor.to && floor.to.is_finite())) {
        return Err(Error::argument("the light on the floor ends farther away than it begins to fade"));
    }
    let view = View::new(camera, width, height)?;
    let mut painter = Painter::new(scene, view);
    let clear: Vec<bool> = painter.paints.iter().map(|paint| paint.clear > 0.0).collect();
    painter.facets = facets(scene, &view, &clear, width, height);
    painter.corners = style.corners.then(|| Corners::new(scene, &view, &clear, width, height));
    let edges = if style.edges { lines(scene, &view, width, height) } else { Shelves::new(width, height) };
    let mut band = Band::new(width);
    let mut dots = Vec::with_capacity(width * height);
    for top in (0..height).step_by(ROWS) {
        band.fill(&painter.facets, &edges, &view, top);
        for row in 0..ROWS.min(height - top) {
            for column in 0..width {
                let Colour([red, green, blue]) = painter.dot(band.at(column, row), [column, top + row], style);
                dots.push([red, green, blue, 255]);
            }
        }
    }
    Ok(Picture { width, height, dots })
}

struct Painter<'a> {
    scene: &'a Scene<'a>,
    view: View,
    screen: Screen,
    normals: Normals<'a>,
    room: Room,
    /// For each look of the scene.
    paints: Vec<Paint>,
    facets: Shelves<Facet>,
    corners: Option<Corners>,
}

/// What is seen in some places of a dot: a face of a body.
struct Spot {
    /// The body, the surface, and the look.
    face: (u32, u32, usize),
    /// The triangle in which the middle of these places lies, or the one that is seen next to it.
    facet: u32,
    /// The middle of the places, from the middle of the dot.
    middle: [f64; 2],
    /// In how many places the face is seen.
    count: usize,
    light: Light,
    /// How far the face turns to the eye: the cosine of the angle between its normal and the line of sight.
    straight: f64,
}

impl<'a> Painter<'a> {
    fn new(scene: &'a Scene<'a>, view: View) -> Painter<'a> {
        let screen = Screen::new();
        let paints = scene.looks.iter().map(|look| Paint::new(look, &screen)).collect();
        let (normals, room) = (Normals::new(scene), Room::new(&view));
        Painter { scene, view, screen, normals, room, paints, facets: Shelves::new(0, 0), corners: None }
    }

    /// What is seen behind the scene in the middle of a dot. The colours change evenly on the screen, not in their light.
    fn behind(&self, style: &Style, at: [usize; 2]) -> Values {
        let colour = plain(style.background);
        let Some(floor) = style.floor else { return colour };
        let (from, direction) = self.view.ray(at[0] as f64 + 0.5, at[1] as f64 + 0.5);
        let way = (floor.middle.z - from.z) / direction.z;
        if direction.z >= 0.0 || (self.view.has_front() && way < 0.0) {
            return colour;
        }
        let away = (from + direction * way - floor.middle).length();
        let share = ((away - floor.from) / (floor.to - floor.from)).clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let patch = plain(floor.colour);
        std::array::from_fn(|i| patch[i] + (colour[i] - patch[i]) * share)
    }

    fn dot(&mut self, (seen, near, layers): (&[u32], &[f64], &[Layer]), at: [usize; 2], style: &Style) -> Colour {
        let nothing = seen.iter().filter(|&&number| number == NOTHING).count();
        let behind = if nothing > 0 { self.behind(style, at) } else { [0.0; 3] };
        if nothing == PLACES && layers.is_empty() {
            return nearest(behind);
        }
        let (spots, whose) = self.spots(|place| (seen[place] < EDGE).then_some(seen[place]), at);
        let mut sum = [0.0; 3];
        if layers.is_empty() {
            // Edges are black
            add(&mut sum, behind, nothing as f64);
            for spot in &spots {
                add(&mut sum, self.screen.values(spot.light), spot.count as f64);
            }
        } else {
            let behind = self.screen.light_of(behind);
            let mut lights: [Light; PLACES] = std::array::from_fn(|place| match seen[place] {
                NOTHING => behind,
                EDGE => [0.0; 3],
                _ => spots[whose[place]].light,
            });
            self.look_through(near, layers, &mut lights, at);
            for light in lights {
                add(&mut sum, self.screen.values(light), 1.0);
            }
        }
        // The mean of what the screen shows and not of the light, so that a black line on a light wall is as wide as on a dark
        // one
        nearest(sum.map(|part| part / PLACES as f64))
    }

    /// The faces that are seen in a dot, each with its light, and for each place the number of its face. `shown` gives the
    /// number of the triangle at a place. Light is worked out once for a face, not for each of the 16 places.
    fn spots(&mut self, shown: impl Fn(usize) -> Option<u32>, at: [usize; 2]) -> (Vec<Spot>, [usize; PLACES]) {
        let mut spots: Vec<Spot> = Vec::with_capacity(1);
        let mut whose = [usize::MAX; PLACES];
        for (place, whose) in whose.iter_mut().enumerate() {
            let Some(number) = shown(place) else { continue };
            *whose = spots.iter().position(|spot| spot.facet == number).unwrap_or_else(|| {
                let Facet { item, triangle, .. } = self.facets.all[number as usize];
                let face = (item, self.scene.surface(item, triangle), self.scene.look(item, triangle));
                spots.iter().position(|spot| spot.face == face).unwrap_or_else(|| {
                    spots.push(Spot {
                        face,
                        facet: number,
                        middle: [0.0; 2],
                        count: 0,
                        light: [0.0; 3],
                        straight: 1.0,
                    });
                    spots.len() - 1
                })
            });
            let spot = &mut spots[*whose];
            spot.count += 1;
            spot.middle = [0, 1].map(|axis| spot.middle[axis] + PATTERN[place][axis]);
        }
        for (own, spot) in spots.iter_mut().enumerate() {
            spot.middle = spot.middle.map(|sum| sum / spot.count as f64);
            // Where facets are smaller than a dot, any other of them would shift the light, from dot to dot another way
            let mut least = f64::INFINITY;
            for place in (0..PLACES).filter(|&place| whose[place] == own) {
                let [x, y] = [0, 1].map(|axis| PATTERN[place][axis] - spot.middle[axis]);
                if let Some(number) = shown(place).filter(|_| x * x + y * y < least) {
                    (least, spot.facet) = (x * x + y * y, number);
                }
            }
            let [x, y] = [0, 1].map(|axis| at[axis] as f64 + 0.5 + spot.middle[axis]);
            (spot.light, spot.straight) = self.light(spot.facet, spot.face.2, x, y);
        }
        (spots, whose)
    }

    /// Puts what is clear before the lights at the places of a dot. `near` tells how near that is which gives the lights.
    fn look_through(&mut self, near: &[f64], layers: &[Layer], lights: &mut [Light; PLACES], at: [usize; 2]) {
        // For each place the bodies whose back side was passed, and how far away that is
        let mut entered: [Vec<(u32, f64)>; PLACES] = std::array::from_fn(|_| Vec::new());
        // From the back to the front: at each place one clear face, then the next one at each place
        let mut rest = layers.to_vec();
        while !rest.is_empty() {
            let mut before: [Option<(u32, f64)>; PLACES] = [None; PLACES];
            let mut later = Vec::new();
            for layer in rest {
                let place = layer.place();
                let facet = &self.facets.all[layer.number as usize];
                let depth = self.view.beyond(layer.near).0;
                if before[place].is_some() {
                    later.push(layer);
                } else if facet.back {
                    entered[place].push((facet.item, depth));
                } else {
                    let own = entered[place].iter().rposition(|(item, _)| *item == facet.item);
                    let back = match own {
                        Some(own) => entered[place].remove(own).1,
                        // What is opaque lies inside the body, or hides its back side
                        None if self.scene.items[facet.item as usize].body.solid && near[place].is_finite() => {
                            self.view.beyond(near[place]).0
                        }
                        None => depth,
                    };
                    before[place] = Some((layer.number, (back - depth).max(0.0)));
                }
            }
            let (spots, whose) = self.spots(|place| before[place].map(|(number, _)| number), at);
            for (place, before) in before.into_iter().enumerate() {
                if let Some((_, way)) = before {
                    let spot = &spots[whose[place]];
                    let left = self.paints[spot.face.2].left(way, spot.straight);
                    let share = self.scene.items[spot.face.0 as usize].opacity;
                    lights[place] = std::array::from_fn(|i| {
                        let behind = lights[place][i];
                        behind + (behind * left[i] + spot.light[i] - behind) * share
                    });
                }
            }
            rest = later;
        }
    }

    /// The light from a triangle with this look at a place in the picture, and how far it turns to the eye there.
    fn light(&mut self, number: u32, look: usize, x: f64, y: f64) -> (Light, f64) {
        let facet = &self.facets.all[number as usize];
        let triangle = self.normals.triangle(facet.item, facet.triangle);
        let (from, direction) = self.view.ray(x, y);
        let place = crossing(&triangle, from, direction);
        let normal = self.normals.at(&triangle, place);
        // The inside of a surface body is as light as its outside
        let normal = if triangle.across.dot(direction) > 0.0 { -normal } else { normal };
        let straight = -normal.dot(direction);
        let paint = &self.paints[look];
        let mut light = paint.seen(&self.room, normal, -direction);
        let corners = self.corners.as_ref().filter(|_| !facet.clear);
        if let Some(share) = corners.map(|corners| corners.at(x, y, place, normal)).filter(|&share| share < 1.0) {
            light = self.screen.darker(light, share);
        }
        add(&mut light, paint.glow, 1.0);
        (light, straight.clamp(0.0, 1.0))
    }
}

fn add(sum: &mut Light, light: Light, times: f64) {
    for (sum, light) in sum.iter_mut().zip(light) {
        *sum += light * times;
    }
}

/// Where a line meets a triangle. One that runs along it meets it somewhere within its box.
pub(crate) fn crossing(triangle: &Triangle, from: Vec3, direction: Vec3) -> Vec3 {
    let [a, b, c] = triangle.corners;
    let place = from + direction * ((a - from).dot(triangle.across) / direction.dot(triangle.across));
    let within = |at: f64, a: f64, b: f64, c: f64| at.max(a.min(b).min(c)).min(a.max(b).max(c));
    Vec3::new(within(place.x, a.x, b.x, c.x), within(place.y, a.y, b.y, c.y), within(place.z, a.z, b.z, c.z))
}
