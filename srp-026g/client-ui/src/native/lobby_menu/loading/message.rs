//! Calls to the loading screen.
use super::super::ids::PictureId;
use super::super::wire::{flag, narrow, one, text, uint};
use crate::Value;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Percent(u8);

impl Percent {
    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Message {
    /// A match loads: the picture of its map. Everything open closes.
    Open(PictureId),
    Title {
        map: String,
        mode: String,
        icon: u32,
    },
    Hint(String),
    Progress(Percent),
    /// Shown, or gone and its picture let go of.
    Shown(bool),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "set_loading_level" => Ok(Self::Open(PictureId(uint(one(args)?)?))),
            "set_mm_level" => match args {
                [map, mode, icon] => Ok(Self::Title {
                    map: text(map)?,
                    mode: text(mode)?,
                    icon: uint(icon)?,
                }),
                _ => Err(Fault::Argument),
            },
            "set_mm_description" => Ok(Self::Hint(text(one(args)?)?)),
            "set_mm_percent" => match narrow(one(args)?)? {
                percent @ 0..=100 => Ok(Self::Progress(Percent(percent))),
                _ => Err(Fault::Argument),
            },
            "show_loading_screen" => Ok(Self::Shown(flag(one(args)?)?)),
            _ => Err(Fault::UnknownMethod),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_ends_at_a_hundred() {
        let percent = |n: u32| Message::parse("set_mm_percent", &[n.into()]);
        assert_eq!(percent(100), Ok(Message::Progress(Percent(100))));
        assert_eq!(percent(101), Err(Fault::Argument));
    }

    #[test]
    fn a_title_is_a_map_a_mode_and_an_icon() {
        let title = [Value::from("Rudnya"), "Battery".into(), 4u32.into()];
        assert_eq!(
            Message::parse("set_mm_level", &title),
            Ok(Message::Title {
                map: "Rudnya".into(),
                mode: "Battery".into(),
                icon: 4
            })
        );
        assert_eq!(
            Message::parse("set_mm_level", &title[..2]),
            Err(Fault::Argument)
        );
        assert_eq!(
            Message::parse("set_loading_level", &["4".into()]),
            Err(Fault::Argument)
        );
    }
}
