//! Random inputs for a program: the same ones for the same seed.

use std::error::Error;

use programs::code::{Block, Instruction, LevelFrom, TextureId};
use programs::image::{Address, Filter, Format, Grid, Image, Images, Placement, Settings};
use programs::{Attributes, ConstantKind, Constants, Element, ElementKind, Program, TextureKind};

/// Marsaglia's xorshift: the same numbers on every machine.
pub struct Random(u64);

impl Random {
    pub fn new(seed: u32) -> Self {
        Self(u64::from(seed) << 8 | 1)
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }

    fn below(&mut self, count: u32) -> u32 {
        self.next() % count
    }

    /// From −1 to 1.
    fn small(&mut self) -> f32 {
        self.next() as f32 / (1_u32 << 31) as f32 - 1.0
    }

    /// Mostly from −1 to 1, at times a 0, a 1 or a large number.
    fn float(&mut self) -> f32 {
        let x = self.small();
        match self.below(16) {
            0 => 0.0,
            1 => 1.0,
            2 => x * 1000.0,
            _ => x,
        }
    }
}

/// What a program reads besides its inputs.
pub struct Case {
    /// The words of each block of constants.
    pub blocks: Vec<Vec<u32>>,
    pub pictures: Vec<Picture>,
    pub samplers: Vec<Settings>,
}

pub struct Picture {
    pub kind: TextureKind,
    pub format: Format,
    pub components: usize,
    pub levels: Vec<Grid>,
}

impl Case {
    pub fn new(program: &Program, random: &mut Random) -> Self {
        let blocks = program.blocks.iter().map(|block| {
            let mut words = vec![0; 4 * block.rows as usize];
            for constant in &block.constants {
                for word in constant.first_word..constant.first_word + constant.words {
                    let value = match constant.kind {
                        // Counts and indices, so that loops end.
                        ConstantKind::Whole => random.below(5),
                        ConstantKind::Float | ConstantKind::Structure => random.float().to_bits(),
                    };
                    if let Some(slot) = words.get_mut(word) {
                        *slot = value;
                    }
                }
            }
            words
        });
        let blocks = blocks.collect();
        let depths = compared(&program.code.body);
        let pictures = program.textures.iter().zip(0..).map(|(texture, id)| {
            Picture::new(texture.kind, depths.contains(&TextureId(id)), random)
        });
        let pictures = pictures.collect();
        let samplers = program.samplers.iter().map(|_| {
            let filter = [Filter::Nearest, Filter::Linear][random.below(2) as usize];
            let address =
                [Address::Wrap, Address::Clamp, Address::Border][random.below(3) as usize];
            Settings::plain(filter, address)
        });
        let samplers = samplers.collect();
        Self {
            blocks,
            pictures,
            samplers,
        }
    }

    pub fn constants<'p>(&self, program: &'p Program) -> Result<Constants<'p>, Box<dyn Error>> {
        let mut constants = Constants::of(program);
        for (block, words) in program.blocks.iter().zip(&self.blocks) {
            constants.set_block(&block.name, words)?;
        }
        Ok(constants)
    }

    pub fn images(&self, program: &Program) -> Result<Images, Box<dyn Error>> {
        let mut images = Images::new(Placement::Card { fraction_bits: 8 });
        for (texture, picture) in program.textures.iter().zip(&self.pictures) {
            let Picture {
                kind,
                format,
                components,
                levels,
            } = picture;
            let image = Image::new(*kind, *format, *components, levels.clone())?;
            images = images.with_image(&texture.name, image);
        }
        for (sampler, settings) in program.samplers.iter().zip(&self.samplers) {
            images = images.with_sampler(&sampler.name, *settings);
        }
        Ok(images)
    }
}

impl Picture {
    /// A small picture with all its levels: floats, or 16-bit depths.
    fn new(kind: TextureKind, depths: bool, random: &mut Random) -> Self {
        let (width, height, depth, levels) = match kind {
            TextureKind::Buffer => (64, 1, 1, 1),
            TextureKind::Flat => (4, 4, 1, 3),
            TextureKind::Layers => (4, 4, 2, 3),
            TextureKind::Volume => (4, 4, 4, 3),
            TextureKind::Cube => (4, 4, 6, 3),
        };
        let mut texel = || {
            if depths {
                (random.below(1 << 16)) as f32
            } else {
                random.float()
            }
        };
        let levels = (0..levels).map(|level| {
            let depth = if kind == TextureKind::Volume {
                depth >> level
            } else {
                depth
            };
            let (width, height) = (width >> level, height >> level);
            let texels = (0..width * height * depth).map(|_| std::array::from_fn(|_| texel()));
            Grid {
                width,
                height,
                depth,
                texels: texels.collect(),
            }
        });
        let levels = levels.collect();
        let (format, components) = if depths {
            (Format::Unorm16, 1)
        } else {
            (Format::Float, 4)
        };
        Self {
            kind,
            format,
            components,
            levels,
        }
    }
}

/// The textures that comparing samples read.
fn compared(block: &Block) -> Vec<TextureId> {
    let mut all = Vec::new();
    for step in block {
        match &step.does {
            Instruction::If {
                then, otherwise, ..
            } => {
                all.extend(compared(then));
                all.extend(compared(otherwise));
            }
            Instruction::Loop(body) => all.extend(compared(body)),
            Instruction::Sample(sample) if matches!(sample.level, LevelFrom::FinestCompared(_)) => {
                all.push(sample.texture);
            }
            _ => {}
        }
    }
    all
}

/// The first four words of an input for one vertex or pixel.
pub fn attribute(element: &Element, random: &mut Random) -> [u32; 4] {
    match element.kind {
        // The side of a triangle: all ones for its front.
        ElementKind::Unsigned if element.is("SV_IsFrontFace", 0) => {
            [[0, u32::MAX][random.below(2) as usize]; 4]
        }
        ElementKind::Unsigned | ElementKind::Signed => std::array::from_fn(|_| random.below(3)),
        ElementKind::Float => std::array::from_fn(|_| random.float().to_bits()),
    }
}

pub fn attributes<'p, const N: usize>(
    program: &'p Program,
    random: &mut Random,
) -> Attributes<'p, N> {
    let mut attributes = Attributes::of(program);
    attributes.fill(|element| std::array::from_fn(|_| attribute(element, random)));
    attributes
}
