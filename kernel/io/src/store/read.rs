// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use super::{BEGIN, CHECKSUM, HEAD, Stored, StoredItem, StoredPart, VERSION};
use crate::exact::Color;
use crate::{Assembly, Error, Look, Sha256, Use};
use body::{Body, Border, Edge, Face, Loop, Mesh, Shapes, Topology};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Matrix, Vec3};
use std::sync::Arc;

type Result<T> = std::result::Result<T, Error>;

/// Reads a whole file and checks everything in it. There is never a part of a scene.
///
/// An error for a file of another kind or version, for one that is cut off or longer than it says, for one in which a
/// single bit has changed, and for one whose content does not hold together.
pub fn read(data: &[u8]) -> Result<Stored> {
    let wrong = |message: String| Err(Error::new("the file", message));
    if !data.starts_with(&BEGIN) {
        return wrong("is not one of the store".to_string());
    }
    let mut head = File { data, at: BEGIN.len() };
    let version = head.whole()?;
    if version != VERSION {
        return wrong(format!("has the version {version}, and this program reads version {VERSION}"));
    }
    let length = u64::from_le_bytes(head.bytes()?);
    if length != data.len() as u64 {
        return wrong(format!("has {} bytes and says that they are {length}", data.len()));
    }
    let Some((all, checksum)) = data.split_last_chunk::<CHECKSUM>().filter(|(all, _)| all.len() >= HEAD) else {
        return wrong("ends before its content".to_string());
    };
    let mut hash = Sha256::new();
    hash.update(all);
    if hash.digest() != *checksum {
        return wrong("is damaged: its checksum is that of another content".to_string());
    }

    let mut file = File { data: all, at: HEAD };
    let stored = file.stored()?;
    if file.at != all.len() {
        return Err(file.wrong("something comes behind the last entry"));
    }
    stored.check()?;
    Ok(stored)
}

struct File<'a> {
    data: &'a [u8],
    at: usize,
}

impl File<'_> {
    fn wrong(&self, message: &str) -> Error {
        Error::new(format!("byte {}", self.at), message)
    }

    fn some(&mut self, count: usize) -> Result<&[u8]> {
        let end = self.at.checked_add(count).filter(|end| *end <= self.data.len());
        let end = end.ok_or_else(|| self.wrong("the content ends too early"))?;
        let bytes = &self.data[self.at..end];
        self.at = end;
        Ok(bytes)
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        bytes.copy_from_slice(self.some(N)?);
        Ok(bytes)
    }

    fn whole(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }

    fn count(&mut self) -> Result<usize> {
        Ok(self.whole()? as usize)
    }

    fn number(&mut self) -> Result<f64> {
        Ok(f64::from_le_bytes(self.bytes()?))
    }

    fn vector(&mut self) -> Result<Vec3> {
        Ok(Vec3 { x: self.number()?, y: self.number()?, z: self.number()? })
    }

    fn list<T>(&mut self, one: impl Fn(&mut Self) -> Result<T>) -> Result<Vec<T>> {
        let count = self.count()?;
        // Every entry has a byte at least, so a wrong count cannot ask for more memory than some times the file.
        if count > self.data.len() - self.at {
            return Err(self.wrong("a list is longer than the file"));
        }
        (0..count).map(|_| one(self)).collect()
    }

    fn option<T>(&mut self, one: impl Fn(&mut Self) -> Result<T>) -> Result<Option<T>> {
        Ok(if self.is()? { Some(one(self)?) } else { None })
    }

    fn is(&mut self) -> Result<bool> {
        match self.bytes()? {
            [0] => Ok(false),
            [1] => Ok(true),
            _ => Err(self.wrong("a yes or no is neither")),
        }
    }

    fn text(&mut self) -> Result<String> {
        let count = self.count()?;
        let text = std::str::from_utf8(self.some(count)?).map(str::to_string);
        text.map_err(|_| self.wrong("a text is not UTF-8"))
    }

    fn frame(&mut self) -> Result<Frame> {
        Ok(Frame { origin: self.vector()?, x: self.vector()?, y: self.vector()?, z: self.vector()? })
    }

    fn stored(&mut self) -> Result<Stored> {
        Ok(Stored {
            name: self.text()?,
            program: self.text()?,
            shapes: Shapes { surfaces: self.list(Self::surface)?, borders: self.list(Self::border)? },
            looks: self.list(Self::look)?,
            parts: self.list(Self::part)?,
            items: self.list(Self::item)?,
            assembly: self.option(Self::assembly)?,
        })
    }

    fn surface(&mut self) -> Result<Surface> {
        let [kind] = self.bytes()?;
        Ok(match kind {
            0 => Surface::Plane { frame: self.frame()? },
            1 => Surface::Cylinder { frame: self.frame()?, radius: self.number()? },
            2 => Surface::Cone { frame: self.frame()?, radius: self.number()?, half_angle: self.number()? },
            3 => Surface::Sphere { frame: self.frame()?, radius: self.number()? },
            4 => Surface::Torus { frame: self.frame()?, major: self.number()?, minor: self.number()? },
            5 => Surface::Spline(Arc::new(SplineSurface {
                degree_u: self.count()?,
                degree_v: self.count()?,
                knots_u: self.list(Self::number)?,
                knots_v: self.list(Self::number)?,
                points: self.list(Self::vector)?,
                weights: self.list(Self::number)?,
            })),
            _ => return Err(self.wrong("a surface of an unknown kind")),
        })
    }

    fn border(&mut self) -> Result<Border> {
        Ok(Border { surfaces: [self.whole()?, self.whole()?], curve: self.segment()? })
    }

    fn segment(&mut self) -> Result<Segment> {
        let [kind] = self.bytes()?;
        let curve = match kind {
            0 => Curve::Line { origin: self.vector()?, direction: self.vector()? },
            1 => Curve::Circle { frame: self.frame()?, radius: self.number()? },
            2 => Curve::Ellipse { frame: self.frame()?, major: self.number()?, minor: self.number()? },
            3 => Curve::Spline(Arc::new(Spline {
                degree: self.count()?,
                knots: self.list(Self::number)?,
                points: self.list(Self::vector)?,
                weights: self.list(Self::number)?,
            })),
            _ => return Err(self.wrong("a curve of an unknown kind")),
        };
        Ok(Segment { curve, start: self.number()?, end: self.number()? })
    }

    fn look(&mut self) -> Result<Look> {
        let name = self.text()?;
        let rgb = [self.number()?, self.number()?, self.number()?];
        let color = Color { name, rgb, opacity: self.number()? };
        Ok(Look { color, metalness: self.number()?, roughness: self.number()? })
    }

    fn part(&mut self) -> Result<StoredPart> {
        let (name, solid) = (self.text()?, self.is()?);
        let mesh = Mesh {
            points: self.list(Self::vector)?,
            triangles: self.list(|file| Ok([file.whole()?, file.whole()?, file.whole()?]))?,
            surfaces: self.list(Self::whole)?,
        };
        let faces = |file: &mut Self| Ok((file.whole()?, file.count()?));
        Ok(StoredPart {
            name,
            body: Body { mesh, solid },
            topology: self.option(Self::topology)?,
            look: self.option(Self::count)?,
            faces: self.list(faces)?,
        })
    }

    fn topology(&mut self) -> Result<Topology> {
        Ok(Topology { faces: self.list(Self::face)?, edges: self.list(Self::edge)?, corners: self.list(Self::vector)? })
    }

    fn face(&mut self) -> Result<Face> {
        let step = |file: &mut Self| Ok((file.whole()?, file.is()?));
        Ok(Face {
            surface: self.whole()?,
            reversed: self.is()?,
            triangles: self.list(Self::whole)?,
            loops: self.list(|file| Ok(Loop { outer: file.is()?, edges: file.list(step)? }))?,
            area: self.number()?,
            centre: self.vector()?,
        })
    }

    fn edge(&mut self) -> Result<Edge> {
        Ok(Edge {
            curve: self.segment()?,
            faces: self.list(Self::whole)?,
            corners: self.option(|file| Ok([file.whole()?, file.whole()?]))?,
            length: self.number()?,
        })
    }

    fn item(&mut self) -> Result<StoredItem> {
        let (name, part) = (self.text()?, self.count()?);
        Ok(StoredItem { name, part, place: self.option(Self::matrix)? })
    }

    fn matrix(&mut self) -> Result<Matrix> {
        Ok(Matrix { x: self.vector()?, y: self.vector()?, z: self.vector()?, origin: self.vector()? })
    }

    fn assembly(&mut self) -> Result<Assembly> {
        let one = |file: &mut Self| {
            let (name, component, around) = (file.text()?, file.count()?, file.option(Self::count)?);
            Ok(Use { name, component, around, place: file.matrix()? })
        };
        Ok(Assembly { components: self.list(Self::text)?, uses: self.list(one)?, items: self.list(Self::count)? })
    }
}
