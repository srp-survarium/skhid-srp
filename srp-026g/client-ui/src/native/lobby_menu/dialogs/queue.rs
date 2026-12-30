//! Boxes in a line: one is up, the others wait.
use super::body::{Body, Manner};

/// Counts the boxes. A later one was asked for later.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct BoxId(pub(super) u32);

#[derive(Debug)]
pub(super) struct Dialog<T> {
    pub id: BoxId,
    pub body: Body<T>,
}

#[derive(Debug)]
pub(super) struct Queue<T> {
    pub up: Option<Dialog<T>>,
    /// The oldest comes next. Nobody waits while none is up.
    waiting: Vec<Dialog<T>>,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            up: None,
            waiting: Vec::new(),
        }
    }
}

impl<T> Queue<T> {
    pub fn add(&mut self, new: Dialog<T>, manner: Manner) {
        match (self.up.take(), manner) {
            (None, _) => self.up = Some(new),
            (Some(up), Manner::InTurn) => {
                self.up = Some(up);
                self.wait(new);
            }
            (Some(up), Manner::AtOnce) => {
                self.wait(up);
                self.up = Some(new);
            }
        }
    }

    fn wait(&mut self, dialog: Dialog<T>) {
        let turn = self.waiting.partition_point(|one| one.id < dialog.id);
        self.waiting.insert(turn, dialog);
    }

    fn advance(&mut self) {
        if self.up.is_none() && !self.waiting.is_empty() {
            self.up = Some(self.waiting.remove(0));
        }
    }

    /// The box that is up goes on as `step` says.
    pub fn step<R>(&mut self, step: impl FnOnce(Body<T>) -> (Option<Body<T>>, Vec<R>)) -> Vec<R> {
        let Some(Dialog { id, body }) = self.up.take() else {
            return Vec::new();
        };
        let (body, out) = step(body);
        self.up = body.map(|body| Dialog { id, body });
        self.advance();
        out
    }

    pub fn remove(&mut self, is_it: impl Fn(&Body<T>) -> bool) {
        self.up.take_if(|up| is_it(&up.body));
        self.waiting.retain(|one| !is_it(&one.body));
        self.advance();
    }

    pub fn bodies(&mut self) -> impl Iterator<Item = &mut Body<T>> {
        let all = self.up.iter_mut().chain(&mut self.waiting);
        all.map(|dialog| &mut dialog.body)
    }

    /// Those of the other line come in by their age, the one up there stays
    /// up.
    pub fn join(&mut self, other: Self) {
        for dialog in other.waiting {
            self.add(dialog, Manner::InTurn);
        }
        if let Some(up) = other.up {
            self.add(up, Manner::AtOnce);
        }
    }
}
