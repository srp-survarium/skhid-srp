//! `R1;...` at the range's own address: how far the launch is.
use ui_model::range::Answer;
use ui_model::{Fault, Reply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Message {
    Answer(Answer),
}

impl Message {
    pub fn answer(line: &str) -> Reply<Self> {
        Answer::parse(line).map(Self::Answer).ok_or(Fault::Argument)
    }
}
