//! Store compressed image definitions once. Later passes over the
//! control tree only need the small placement, font and shape records.
#![forbid(unsafe_code)]

use super::Tag;
use crate::Result;
use ruffle_render::utils;
use std::{borrow::Cow, collections::BTreeMap};
use swf::{TagCode, read::Reader};

pub(crate) enum Encoded {
    Lossless(swf::DefineBitsLossless<'static>),
    Jpeg(Vec<u8>, Option<Vec<u8>>),
}

#[derive(Default)]
pub(super) struct Index {
    tables: Option<Vec<u8>>,
    pub images: BTreeMap<u16, Encoded>,
}

impl Index {
    /// JPEG tables apply only to subsequent images. Resolve them here
    /// while the order of definitions is still known.
    pub fn read(&mut self, tag: &Tag<'_>, version: u8) -> Result<bool> {
        let Some(code) = tag.kind else {
            return Ok(false);
        };
        let mut reader = Reader::new(tag.body, version);
        let bitmap = match code {
            TagCode::JpegTables => {
                self.tables = Some(tag.body.to_vec());
                return Ok(true);
            }
            TagCode::DefineBits => {
                let (id, bytes) = reader.read_define_bits()?;
                let data = utils::glue_tables_to_jpeg(bytes, self.tables.as_deref()).into_owned();
                Some((id, Encoded::Jpeg(data, None)))
            }
            TagCode::DefineBitsLossless | TagCode::DefineBitsLossless2 => {
                let bits =
                    reader.read_define_bits_lossless(if code == TagCode::DefineBitsLossless {
                        1
                    } else {
                        2
                    })?;
                Some((
                    bits.id,
                    Encoded::Lossless(swf::DefineBitsLossless {
                        version: bits.version,
                        id: bits.id,
                        format: bits.format,
                        width: bits.width,
                        height: bits.height,
                        data: Cow::Owned(bits.data.into_owned()),
                    }),
                ))
            }
            TagCode::DefineBitsJpeg2 => {
                let (id, data) = reader.read_define_bits_jpeg_2()?;
                Some((id, Encoded::Jpeg(data.to_owned(), None)))
            }
            TagCode::DefineBitsJpeg3 | TagCode::DefineBitsJpeg4 => {
                let bits = reader.read_define_bits_jpeg_3(if code == TagCode::DefineBitsJpeg3 {
                    3
                } else {
                    4
                })?;
                Some((
                    bits.id,
                    Encoded::Jpeg(bits.data.to_vec(), Some(bits.alpha_data.to_vec())),
                ))
            }
            _ => None,
        };

        if let Some((id, bits)) = bitmap {
            self.images.insert(id, bits);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}
