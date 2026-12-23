//! The way to a card and back. `draw.c` runs each case on a Direct3D 11 device: a vertex program for one point,
//! a pixel program for a triangle over a target of 2 x 2 pixels.
//!
//! What a pixel program reads is not what its vertices were given, for the card interpolates. So the card first
//! draws the same triangle with a program for each input that only shows it, and those pictures are the inputs
//! of the run here.
//!
//! The file of cases and the file of answers are 32-bit words, little-endian; `draw.c` reads the one and writes
//! the other in the order of `write_case` and `Answers`.

use std::error::Error;
use std::path::Path;

use programs::image::{Address, Filter, Format, Settings};
use programs::{
    Attributes, Element, ElementKind, ElementPlace, Fate, Lane, Program, Run, Shaded, Shipped,
    TextureKind,
};

use crate::Entry;
use crate::case::{self, Case, Picture, Random};

/// The colour of a target before the draw: no program here gives it.
const UNTOUCHED: f32 = -12345.0;

type Outcome = Result<(), Box<dyn Error>>;

/// A pixel program that `draw.c` cannot feed: only a geometry program gives this input.
#[derive(Debug, thiserror::Error)]
#[error("nothing is drawn for a program that reads {0}")]
pub struct NotDrawn(String);

/// Refuses a program that the card is not asked about. One that does not end would hang it.
fn check(entry: &Entry) -> Outcome {
    crate::run(entry)?;
    if let Shipped::Pixel(it) = Shipped::read(&entry.compiled)? {
        let mut inputs = it.program().inputs.iter();
        let known =
            |e: &Element| is_given(e) || e.is("SV_Position", 0) || e.is("SV_IsFrontFace", 0);
        if let Some(input) = inputs.find(|e| !known(e)) {
            return Err(NotDrawn(input.name.clone()).into());
        }
    }
    Ok(())
}

pub fn write(entries: Vec<Entry>, file: &Path, mut done: impl FnMut(&Entry, Outcome)) -> Outcome {
    let mut out = Words::default();
    for entry in &entries {
        let before = out.0.len();
        let result = write_case(entry, &mut out);
        if result.is_err() {
            out.0.truncate(before);
        }
        done(entry, result);
    }
    std::fs::write(file, out.0)?;
    Ok(())
}

pub fn compare(entries: Vec<Entry>, file: &Path, mut done: impl FnMut(&Entry, Outcome)) -> Outcome {
    let bytes = std::fs::read(file)?;
    let mut answers = Answers(
        bytes
            .as_chunks()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect::<Vec<_>>()
            .into_iter(),
    );
    let mut tally = Tally::default();
    for entry in &entries {
        // Only a program that passes was written, and has an answer.
        done(
            entry,
            check(entry).and_then(|()| compare_case(entry, &mut answers, &mut tally)),
        );
    }
    let Tally {
        numbers,
        sure,
        after_open_branch,
    } = tally;
    println!(
        "{numbers} numbers of the card lie in their sets, {sure} of them the only one allowed; {after_open_branch} more follow an open branch"
    );
    Ok(())
}

#[derive(Default)]
struct Tally {
    numbers: usize,
    sure: usize,
    after_open_branch: usize,
}

#[derive(Default)]
struct Words(Vec<u8>);

impl Words {
    fn word(&mut self, word: u32) {
        self.0.extend(word.to_le_bytes());
    }

    fn words(&mut self, words: impl IntoIterator<Item = u32>) {
        words.into_iter().for_each(|word| self.word(word));
    }

    /// The number of bytes, then the bytes and a zero, up to a whole word.
    fn bytes(&mut self, bytes: &[u8]) {
        self.word(bytes.len() as u32);
        self.0.extend(bytes);
        self.0.push(0);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
    }
}

struct Answers(std::vec::IntoIter<u32>);

impl Answers {
    fn word(&mut self) -> Result<u32, Box<dyn Error>> {
        self.0
            .next()
            .ok_or_else(|| "the file of answers ends too early".into())
    }

    fn four(&mut self) -> Result<[u32; 4], Box<dyn Error>> {
        Ok([self.word()?, self.word()?, self.word()?, self.word()?])
    }

    /// Four components for each pixel of a target.
    fn target(&mut self) -> Result<[[u32; 4]; 4], Box<dyn Error>> {
        Ok([self.four()?, self.four()?, self.four()?, self.four()?])
    }
}

/// How many components an element has.
fn width(element: &Element) -> u32 {
    match element.place {
        ElementPlace::Register { components, .. } => components.count_ones(),
        ElementPlace::Depth => 1,
    }
}

/// The inputs a vertex gives, against those the card makes.
fn is_given(element: &Element) -> bool {
    !element.name.to_ascii_uppercase().starts_with("SV_")
}

fn write_case(entry: &Entry, out: &mut Words) -> Outcome {
    check(entry)?;
    let shipped = Shipped::read(&entry.compiled)?;
    let program = shipped.program();
    let mut random = Random::new(entry.seed);
    let case = Case::new(program, &mut random);

    let is_vertex = matches!(shipped, Shipped::Vertex(_));
    out.word(u32::from(is_vertex));
    out.bytes(&entry.compiled);
    if is_vertex {
        let outputs = &program.outputs;
        out.word(outputs.len() as u32);
        for element in outputs {
            out.bytes(element.name.as_bytes());
            out.words([element.index, width(element)]);
        }
    } else {
        out.bytes(feeder(program, entry.seed.is_multiple_of(2)).as_bytes());
        out.word(program.inputs.len() as u32);
        for shown in 0..program.inputs.len() {
            out.bytes(shower(program, shown).as_bytes());
        }
        out.word(program.code.outputs);
        out.word(u32::from(has_depth(program)));
    }

    // Three vertices, or the one point.
    let given: Vec<(usize, &Element)> = program
        .inputs
        .iter()
        .enumerate()
        .filter(|(_, e)| is_given(e))
        .collect();
    out.word(given.len() as u32);
    for (n, element) in &given {
        // The feeder of a pixel program has names of its own.
        let (name, index) = if is_vertex {
            (element.name.as_str(), element.index)
        } else {
            ("GIVEN", *n as u32)
        };
        out.bytes(name.as_bytes());
        let kind = match element.kind {
            ElementKind::Unsigned => 1,
            ElementKind::Signed => 2,
            ElementKind::Float => 3,
        };
        out.words([index, kind]);
    }
    for _ in 0..if is_vertex { 1 } else { 3 } {
        for (_, element) in &given {
            out.words(case::attribute(element, &mut random));
        }
    }

    out.word(program.blocks.len() as u32);
    for (block, words) in program.blocks.iter().zip(&case.blocks) {
        out.words([block.register, words.len() as u32]);
        out.words(words.iter().copied());
    }
    out.word(program.textures.len() as u32);
    for (texture, picture) in program.textures.iter().zip(&case.pictures) {
        write_picture(texture.register, picture, out);
    }
    out.word(program.samplers.len() as u32);
    for (sampler, settings) in program.samplers.iter().zip(&case.samplers) {
        let Settings {
            texels,
            address,
            border,
            ..
        } = settings;
        out.words([
            sampler.register,
            u32::from(sampler.compares),
            u32::from(*texels == Filter::Linear),
        ]);
        // The numbers of D3D11_TEXTURE_ADDRESS_MODE.
        out.words(address.map(|address| match address {
            Address::Wrap => 1,
            Address::Clamp => 3,
            Address::Border => 4,
        }));
        out.words(border.map(f32::to_bits));
    }
    Ok(())
}

fn write_picture(register: u32, picture: &Picture, out: &mut Words) {
    let Picture {
        kind,
        format,
        levels,
        ..
    } = picture;
    let kind = match kind {
        TextureKind::Buffer => 0,
        TextureKind::Flat => 1,
        TextureKind::Layers => 2,
        TextureKind::Volume => 3,
        TextureKind::Cube => 4,
    };
    let depths = *format == Format::Unorm16;
    out.words([register, kind, u32::from(depths), levels.len() as u32]);
    for grid in levels {
        out.words([grid.width, grid.height, grid.depth]);
        for texel in &grid.texels {
            out.words(texel.map(|x| if depths { x as u32 } else { x.to_bits() }));
        }
    }
}

fn has_depth(program: &Program) -> bool {
    program
        .outputs
        .iter()
        .any(|element| element.place == ElementPlace::Depth)
}

/// The members of a structure with the inputs of a pixel program, in their order: so both compilers put them
/// into the same registers.
fn members(program: &Program, for_vertices: bool) -> String {
    let mut text = String::new();
    for (n, element) in program.inputs.iter().enumerate() {
        // The side of a triangle is made after the vertices.
        if for_vertices && element.is("SV_IsFrontFace", 0) {
            continue;
        }
        let flat = matches!(element.place, ElementPlace::Register { number, .. }
            if program.code.flat_inputs.contains(&number));
        let kind = match element.kind {
            ElementKind::Float if flat => "nointerpolation float",
            ElementKind::Float => "float",
            ElementKind::Unsigned => "nointerpolation uint",
            ElementKind::Signed => "nointerpolation int",
        };
        text += &format!(
            "{kind}{} x{n} : {}{};\n",
            width(element),
            element.name,
            element.index
        );
    }
    text
}

/// A vertex program that hands its inputs on, for a triangle over the whole target seen from either side.
fn feeder(program: &Program, front: bool) -> String {
    let mut inputs = String::new();
    let mut body = String::new();
    let mut position = "place".to_owned();
    for (n, element) in program.inputs.iter().enumerate() {
        if element.is("SV_Position", 0) {
            position = format!("result.x{n}");
        } else if is_given(element) {
            let kind = if element.kind == ElementKind::Float {
                "float4"
            } else {
                "uint4"
            };
            inputs += &format!("{kind} x{n} : GIVEN{n}, ");
            body += &format!(
                "result.x{n} = x{n}.{};\n",
                &"xyzw"[..width(element) as usize]
            );
        }
    }
    let place = if position == "place" {
        ", out float4 place : SV_Position"
    } else {
        ""
    };
    let (right, top) = if front { (2, 1) } else { (1, 2) };
    format!(
        "struct Pixel {{\n{}}};\nvoid main({inputs}uint number : SV_VertexID, out Pixel result{place}) {{\n{body}\
         {position} = float4(number == {right} ? 3 : -1, number == {top} ? 3 : -1, 0.5, 1);\n}}\n",
        members(program, true),
    )
}

/// A pixel program that shows one input. A whole number is shown as a float, which holds the small ones here,
/// and the side of a triangle as 1 or 0.
fn shower(program: &Program, shown: usize) -> String {
    let element = &program.inputs[shown];
    let value = match width(element) {
        _ if element.is("SV_IsFrontFace", 0) => format!("float4(pixel.x{shown} ? 1 : 0, 0, 0, 0)"),
        4 => format!("pixel.x{shown}"),
        width => format!("float4(pixel.x{shown}{})", ", 0".repeat(4 - width as usize)),
    };
    let members = members(program, false);
    format!(
        "struct Pixel {{\n{members}}};\nfloat4 main(Pixel pixel) : SV_Target {{ return {value}; }}\n"
    )
}

fn compare_case(entry: &Entry, answers: &mut Answers, tally: &mut Tally) -> Outcome {
    let shipped = Shipped::read(&entry.compiled)?;
    let program = shipped.program();
    let mut random = Random::new(entry.seed);
    let case = Case::new(program, &mut random);
    let (constants, mut images) = (case.constants(program)?, case.images(program)?);
    let failed = answers.word()?;
    if failed != 0 {
        return Err(format!("the device refused it: {failed:#x}").into());
    }
    match &shipped {
        Shipped::Vertex(it) => {
            let mut attributes = Attributes::of(program);
            // Vertex 0 of instance 0.
            attributes.fill(|element| {
                [if is_given(element) {
                    case::attribute(element, &mut random)
                } else {
                    [0; 4]
                }]
            });
            let mut card = Vec::new();
            for element in &program.outputs {
                card.push(
                    (0..width(element))
                        .map(|_| answers.word())
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            let run = it.run(&attributes, &constants, &mut images)?;
            for (element, card) in program.outputs.iter().zip(card) {
                let [ours] = run
                    .output(&element.name, element.index)
                    .ok_or("an output without a place")?;
                for (lane, card) in ours.into_iter().zip(card) {
                    hold(&run, element, 0, lane, card, tally)?;
                }
            }
        }
        Shipped::Pixel(it) => {
            let shown = program
                .inputs
                .iter()
                .map(|_| answers.target())
                .collect::<Result<Vec<_>, _>>()?;
            let targets = (0..program.code.outputs)
                .map(|_| answers.target())
                .collect::<Result<Vec<_>, _>>()?;
            let depths = if has_depth(program) {
                Some(answers.four()?)
            } else {
                None
            };
            if shown
                .iter()
                .any(|target| f32::from_bits(target[0][0]) == UNTOUCHED)
            {
                return Err("the card did not draw the inputs".into());
            }
            let mut attributes = Attributes::of(program);
            let mut shown = program.inputs.iter().zip(shown);
            attributes.fill(|_| {
                let Some((element, shown)) = shown.next() else {
                    return [[0; 4]; 4];
                };
                shown.map(|pixel| {
                    pixel.map(|bits| match element.kind {
                        ElementKind::Float => bits,
                        _ if element.is("SV_IsFrontFace", 0) => {
                            if bits == 0 {
                                0
                            } else {
                                u32::MAX
                            }
                        }
                        ElementKind::Unsigned | ElementKind::Signed => f32::from_bits(bits) as u32,
                    })
                })
            });
            let run = it.run(&attributes, &constants, &mut images)?;
            for (
                pixel,
                Shaded {
                    outputs,
                    depth,
                    fate,
                },
            ) in run.shaded.iter().enumerate()
            {
                // A program without targets does not show whether a pixel was kept.
                let kept = match (targets.first(), fate) {
                    (Some(target), _) => f32::from_bits(target[pixel][0]) != UNTOUCHED,
                    (None, fate) => *fate == Fate::Kept,
                };
                match (kept, fate) {
                    (false, Fate::Kept) | (true, Fate::Discarded) => {
                        return Err(format!("pixel {pixel} should be {fate:?}").into());
                    }
                    (false, Fate::Discarded | Fate::Open { .. }) => continue,
                    (true, Fate::Kept | Fate::Open { .. }) => {}
                }
                for element in &program.outputs {
                    let ElementPlace::Register { number, .. } = element.place else {
                        continue;
                    };
                    for (lane, card) in outputs[number as usize]
                        .iter()
                        .zip(targets[number as usize][pixel])
                    {
                        hold(&run, element, pixel, *lane, card, tally)?;
                    }
                }
                // The viewport holds a depth between 0 and 1.
                if let (Some(depth), Some(depths)) = (depth, depths)
                    && depth
                        .number()
                        .may()
                        .numbers()
                        .is_some_and(|n| n.low() >= 0.0 && n.high() <= 1.0)
                {
                    let element = program
                        .outputs
                        .iter()
                        .find(|e| e.place == ElementPlace::Depth);
                    hold(
                        &run,
                        element.ok_or("no depth")?,
                        pixel,
                        Some(*depth),
                        depths[pixel],
                        tally,
                    )?;
                }
            }
        }
    }
    Ok(())
}

/// Whether the card's number is one that the documents allow. Nothing is promised of an output that was not
/// written.
fn hold<const N: usize>(
    run: &Run<N>,
    element: &Element,
    pixel: usize,
    lane: Option<Lane>,
    card: u32,
    tally: &mut Tally,
) -> Outcome {
    let Some(lane) = lane else { return Ok(()) };
    if !run.covers_every_card() {
        tally.after_open_branch += 1;
        return Ok(());
    }
    let card = f32::from_bits(card);
    if !lane.number().may().hold(card) {
        let Element { name, index, .. } = element;
        return Err(format!(
            "{name}{index} of pixel {pixel} is {card:?} on the card, and the set is {:?}",
            lane.number()
        )
        .into());
    }
    tally.numbers += 1;
    tally.sure += usize::from(lane.sure().is_some());
    Ok(())
}
