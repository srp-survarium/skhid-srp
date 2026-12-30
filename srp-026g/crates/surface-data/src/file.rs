//! The file: little endian, each list after its length.

use std::fmt;

use crate::{Cut, Drawn, LAYERS, Layer, Leaves, Picture, Source, Surface, SurfaceData, There};

const MAGIC: [u8; 8] = *b"SRPSURFS";
const VERSION: u32 = 2;

/// Why a file is not surface data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Where in the file.
    pub at: usize,
    pub what: &'static str,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "surface data, byte {}: {}", self.at, self.what)
    }
}

impl std::error::Error for Fault {}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

type Read<T> = Result<T, Fault>;

impl<'a> Reader<'a> {
    fn fault<T>(&self, what: &'static str) -> Read<T> {
        Err(Fault { at: self.at, what })
    }

    fn take(&mut self, count: usize) -> Read<&'a [u8]> {
        match self.bytes.get(self.at..).and_then(|left| left.get(..count)) {
            Some(taken) => {
                self.at += count;
                Ok(taken)
            }
            None => self.fault("it ends too early"),
        }
    }

    fn array<const N: usize>(&mut self) -> Read<[u8; N]> {
        let taken = self.take(N)?;
        Ok(taken.try_into().expect("as many as were asked for"))
    }

    fn byte(&mut self) -> Read<u8> {
        self.array::<1>().map(|[byte]| byte)
    }

    fn number(&mut self) -> Read<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn float(&mut self) -> Read<f32> {
        self.array().map(f32::from_le_bytes)
    }

    fn floats<const N: usize>(&mut self) -> Read<[f32; N]> {
        let mut floats = [0.0; N];
        for float in &mut floats {
            *float = self.float()?;
        }
        Ok(floats)
    }

    /// A length of things that take at least `least` bytes each, so that a wrong one asks for no memory.
    fn length(&mut self, least: usize) -> Read<usize> {
        let length = self.number()? as usize;
        if length > (self.bytes.len() - self.at) / least {
            return self.fault("a list longer than the file");
        }
        Ok(length)
    }

    fn list<T>(&mut self, least: usize, mut one: impl FnMut(&mut Self) -> Read<T>) -> Read<Vec<T>> {
        (0..self.length(least)?).map(|_| one(self)).collect()
    }

    fn text(&mut self) -> Read<String> {
        let length = self.length(1)?;
        match std::str::from_utf8(self.take(length)?) {
            Ok(text) => Ok(text.to_owned()),
            Err(_) => self.fault("a name that is not UTF-8"),
        }
    }

    fn flag(&mut self) -> Read<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => self.fault("a flag that is neither 0 nor 1"),
        }
    }

    fn picture(&mut self) -> Read<Picture> {
        let [width, height] = [self.number()?, self.number()?];
        let texels = self.take(width as usize * height as usize)?.to_vec();
        match Picture::new(width, height, texels) {
            Some(picture) => Ok(picture),
            None => self.fault("a picture with no texel"),
        }
    }

    fn cut(&mut self, pictures: usize) -> Read<Cut> {
        let layers = self.list(28, |file| {
            let picture = file.number()?;
            if picture as usize >= pictures {
                return file.fault("a cut by a picture that is not there");
            }
            let along = [file.floats()?, file.floats()?];
            Ok(Layer { picture, along })
        })?;
        if layers.len() > LAYERS {
            return self.fault("a cut by too many pictures");
        }
        let there = (0..Cut::entries(layers.len()))
            .map(|_| {
                let [from, to, stops] = self.floats()?;
                Ok(There { from, to, stops })
            })
            .collect::<Read<_>>()?;
        Ok(Cut { layers, there })
    }

    fn surface(&mut self, cuts: usize) -> Read<Surface> {
        let [model, surface, material] = [self.text()?, self.text()?, self.text()?];
        let drawn = match (self.byte()?, self.number()?) {
            (0, _) => Drawn::After,
            (1, _) => Drawn::Whole,
            (2, cut) if (cut as usize) < cuts => Drawn::Cut(cut),
            _ => return self.fault("a surface drawn in no known way"),
        };
        let [both_sides, casts, thin] = [self.flag()?, self.flag()?, self.flag()?];
        let leaves = self.list(44, |file| {
            Ok(Leaves {
                back: file.float()?,
                through: file.float()?,
                tint: file.floats()?,
                mirror: file.floats()?,
                glow: file.floats()?,
            })
        })?;
        Ok(Surface {
            model,
            surface,
            material,
            drawn,
            both_sides,
            casts,
            thin,
            leaves,
        })
    }
}

impl SurfaceData {
    pub fn parse(bytes: &[u8]) -> Result<Self, Fault> {
        let mut file = Reader { bytes, at: 0 };
        if file.array()? != MAGIC {
            return file.fault("it is no surface data");
        }
        if file.number()? != VERSION {
            return file.fault("it is of another version");
        }
        let sources = file.list(12, |file| {
            Ok(Source {
                path: file.text()?,
                size: file.number()?,
                checksum: file.number()?,
            })
        })?;
        let pictures = file.list(9, Reader::picture)?;
        let cuts = file.list(16, |file| file.cut(pictures.len()))?;
        let surfaces = file.list(24, |file| file.surface(cuts.len()))?;
        if file.at != bytes.len() {
            return file.fault("more after its end");
        }
        Ok(Self {
            sources,
            pictures,
            cuts,
            surfaces,
        })
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(VERSION.to_le_bytes());
        length(&mut out, self.sources.len());
        for Source {
            path,
            size,
            checksum,
        } in &self.sources
        {
            text(&mut out, path);
            out.extend(size.to_le_bytes());
            out.extend(checksum.to_le_bytes());
        }
        length(&mut out, self.pictures.len());
        for picture in &self.pictures {
            out.extend(picture.width().to_le_bytes());
            out.extend(picture.height().to_le_bytes());
            out.extend(picture.texels());
        }
        length(&mut out, self.cuts.len());
        for Cut { layers, there } in &self.cuts {
            length(&mut out, layers.len());
            for Layer { picture, along } in layers {
                out.extend(picture.to_le_bytes());
                floats(&mut out, along.as_flattened());
            }
            assert_eq!(there.len(), Cut::entries(layers.len()));
            for There { from, to, stops } in there {
                floats(&mut out, &[*from, *to, *stops]);
            }
        }
        length(&mut out, self.surfaces.len());
        for Surface {
            model,
            surface,
            material,
            drawn,
            both_sides,
            casts,
            thin,
            leaves,
        } in &self.surfaces
        {
            for name in [model, surface, material] {
                text(&mut out, name);
            }
            let (kind, cut) = match drawn {
                Drawn::After => (0, 0),
                Drawn::Whole => (1, 0),
                Drawn::Cut(cut) => (2, *cut),
            };
            out.push(kind);
            out.extend(cut.to_le_bytes());
            out.extend([*both_sides, *casts, *thin].map(u8::from));
            length(&mut out, leaves.len());
            for Leaves {
                back,
                through,
                tint,
                mirror,
                glow,
            } in leaves
            {
                floats(&mut out, &[*back, *through]);
                for part in [tint, mirror, glow] {
                    floats(&mut out, part);
                }
            }
        }
        out
    }
}

fn length(out: &mut Vec<u8>, length: usize) {
    let length = u32::try_from(length).expect("a list of a file is shorter than 4 G");
    out.extend(length.to_le_bytes());
}

fn text(out: &mut Vec<u8>, text: &str) {
    length(out, text.len());
    out.extend(text.as_bytes());
}

fn floats(out: &mut Vec<u8>, floats: &[f32]) {
    out.extend(floats.iter().flat_map(|float| float.to_le_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> SurfaceData {
        let leaves = |back: f32| Leaves {
            back,
            through: 0.1,
            tint: [0.9, 1.1, 1.0],
            mirror: [0.04, 0.8, 0.5],
            glow: [0.0, 0.0, 2.0],
        };
        let surface = |surface: &str, drawn, leaves| Surface {
            model: "props/crate[2]".into(),
            surface: surface.into(),
            material: "wood/old".into(),
            drawn,
            both_sides: surface == "lid",
            casts: surface != "dirt",
            thin: false,
            leaves,
        };
        SurfaceData {
            sources: vec![Source {
                path: "textures/wood.dds".into(),
                size: 7,
                checksum: 0xDEAD_BEEF,
            }],
            pictures: vec![Picture::new(3, 2, (0..6).collect()).unwrap()],
            cuts: vec![
                Cut {
                    layers: Vec::new(),
                    there: vec![There {
                        from: 0.4,
                        to: 1.0,
                        stops: 1.0,
                    }],
                },
                Cut {
                    layers: vec![Layer::plain(0)],
                    there: vec![There::NOWHERE; 256],
                },
            ],
            surfaces: vec![
                surface("lid", Drawn::Cut(1), vec![leaves(0.2), leaves(0.3)]),
                surface("side", Drawn::Whole, vec![leaves(0.4)]),
                surface("stain", Drawn::After, Vec::new()),
            ],
        }
    }

    #[test]
    fn a_file_comes_back_as_it_was_written() {
        let data = some();
        assert_eq!(SurfaceData::parse(&data.bytes()), Ok(data));
    }

    #[test]
    fn a_file_cut_short_anywhere_or_too_long_is_refused() {
        let bytes = some().bytes();
        for end in (0..bytes.len()).filter(|end| end % 97 == 0 || end + 64 > bytes.len()) {
            assert!(SurfaceData::parse(&bytes[..end]).is_err(), "{end}");
        }
        let long = [&bytes[..], &[0]].concat();
        assert_eq!(
            SurfaceData::parse(&long).unwrap_err().what,
            "more after its end"
        );
    }

    #[test]
    fn a_cut_by_a_picture_that_is_not_there_is_refused() {
        let mut data = some();
        data.cuts[1].layers[0].picture = 1;
        assert!(SurfaceData::parse(&data.bytes()).is_err());
        let mut data = some();
        data.surfaces[0].drawn = Drawn::Cut(2);
        assert!(SurfaceData::parse(&data.bytes()).is_err());
    }
}
