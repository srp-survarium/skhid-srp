//! A long text with a scroll bar beside it: by the wheel, by dragging the
//! thumb, and by the track, a line a press and more while it is held. With
//! Shift the track takes the thumb to the pointer.
//!
//! The text's first line is the one state. The bar is drawn from it. The
//! CLIK bar's arrows are not here: this art's are a pixel high and empty.
use super::button::{Event, Focused, Look, Looks, State};
use super::repeat::Repeat;
use super::skin::{Keep, Skin};
use crate::ui::{Clip, Item, Label, Lines, Point, Scene};
use std::time::Duration;
use ui_model::{Fault, Reply};

/// The shortest the thumb gets.
const THUMB: f64 = 10.;

/// What the pointer holds of the bar since it was pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Grip {
    /// The thumb, this far below its top.
    Thumb(f64),
    Track(Repeat),
}

pub(crate) struct ScrollText {
    skin: Skin,
    label: Label,
    bar: Bar,
}

struct Bar {
    clip: Clip,
    track: Clip,
    thumb: Clip,
    looks: Looks,
    state: State,
    height: f64,
}

/// The thumb on its track, in the bar's own pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Thumb {
    top: f64,
    height: f64,
}

impl Thumb {
    /// `None` when there is nothing to scroll.
    fn new(lines: Lines, track: f64) -> Option<Self> {
        if lines.end == 0 {
            return None;
        }
        let end = lines.end as f64;
        let page = (lines.last - lines.first) as f64;
        let height = (page / (end + page) * track).clamp(THUMB, track.max(THUMB));
        let way = track - height;
        let top = (lines.first as f64 / end * way + 0.5)
            .floor()
            .clamp(0., way);
        Some(Self { top, height })
    }

    /// The first line for the thumb's top at this height of the track.
    fn line_at(self, top: f64, lines: Lines, track: f64) -> usize {
        let share = top / (track - self.height);
        // The line is counted from 1 where it is rounded.
        let line = (1. + share * lines.end as f64 + 0.5).floor();
        (line.max(1.) as usize - 1).min(lines.end)
    }
}

impl Bar {
    fn new(scene: &Scene<'_>, clip: Clip, height: f64) -> Reply<Self> {
        let part = |name| scene.clip(clip, name).ok_or(Fault::Artwork);
        let (track, thumb) = (part("track")?, part("thumb")?);
        let looks = Looks::read(scene, &Skin::read(scene, thumb, Keep::All)?, "")?;
        scene.stop(track)?;
        scene.stop_at(thumb, looks.frame(Look::Up))?;
        scene.heighten(track, height)?;
        Ok(Self {
            clip,
            track,
            thumb,
            looks,
            state: State::UP,
            height,
        })
    }

    fn draw(&self, scene: &Scene<'_>, lines: Lines) -> Reply<()> {
        let thumb = Thumb::new(lines, self.height);
        scene.show(self.thumb, thumb.is_some())?;
        if let Some(thumb) = thumb {
            scene.heighten(self.thumb, thumb.height)?;
            scene.move_y(self.thumb, thumb.top)?;
        }
        Ok(())
    }
}

impl ScrollText {
    /// The text's clip takes this size, and the bar this height.
    pub fn new(
        scene: &Scene<'_>,
        text: Clip,
        size: (f64, f64),
        bar: Clip,
        bar_height: f64,
    ) -> Reply<Self> {
        let mut skin = Skin::read(scene, text, Keep::All)?;
        let frame = skin.frame(scene, "default")?;
        let label = skin.show(scene, frame)?.ok_or(Fault::Artwork)?;
        scene.set_text(label, "")?;
        skin.resize(scene, size)?;
        let bar = Bar::new(scene, bar, bar_height)?;
        bar.draw(scene, scene.lines(label)?)?;
        Ok(Self { skin, label, bar })
    }

    pub fn set_text(&mut self, scene: &Scene<'_>, text: &str) -> Reply<()> {
        scene.set_text(self.label, text)?;
        self.scroll(scene, 0)
    }

    /// What of it the pointer can be over.
    pub fn text(&self) -> Clip {
        self.skin.clip
    }

    pub fn letters(&self) -> Label {
        self.label
    }

    pub fn bar(&self) -> Clip {
        self.bar.clip
    }

    /// The track and the thumb, while there is something to scroll.
    pub fn grips(&self, scene: &Scene<'_>) -> Reply<Option<(Item, Item)>> {
        let scrolls = scene.lines(self.label)?.end > 0;
        Ok(scrolls.then(|| (self.bar.track.into(), self.bar.thumb.into())))
    }

    pub fn at_end(&self, scene: &Scene<'_>) -> Reply<bool> {
        let lines = scene.lines(self.label)?;
        Ok(lines.first == lines.end)
    }

    fn scroll(&self, scene: &Scene<'_>, first: usize) -> Reply<()> {
        scene.scroll_to(self.label, first)?;
        self.bar.draw(scene, scene.lines(self.label)?)
    }

    /// The wheel over the text, by the lines it turned.
    pub fn wheel(&self, scene: &Scene<'_>, lines: f64) -> Reply<()> {
        let first = scene.lines(self.label)?.first as f64 - lines;
        self.scroll(scene, first.max(0.) as usize)
    }

    /// The wheel over the bar, a line a turn.
    pub fn wheel_bar(&self, scene: &Scene<'_>, lines: f64) -> Reply<()> {
        self.step(scene, lines <= 0.)
    }

    fn step(&self, scene: &Scene<'_>, down: bool) -> Reply<()> {
        let first = scene.lines(self.label)?.first;
        let next = if down {
            first + 1
        } else {
            first.saturating_sub(1)
        };
        self.scroll(scene, next)
    }

    /// The thumb's looks follow the pointer. Held, it stays pressed
    /// wherever the pointer goes.
    pub fn over_thumb(&mut self, scene: &Scene<'_>, event: Event) -> Reply<()> {
        let (state, _) = self.bar.state.on(event, Focused::FollowsPointer);
        if state != self.bar.state {
            self.bar.state = state;
            scene.stop_at(self.bar.thumb, self.bar.looks.frame(state.look))?;
            self.bar.draw(scene, scene.lines(self.label)?)?;
        }
        Ok(())
    }

    pub fn grab_thumb(&mut self, scene: &Scene<'_>, at: Point) -> Reply<Grip> {
        self.over_thumb(scene, Event::Press)?;
        let y = scene.within(self.bar.clip, at).y;
        Ok(Grip::Thumb(y - scene.position(self.bar.thumb)?.y))
    }

    pub fn press_track(&mut self, scene: &Scene<'_>, at: Point, to_pointer: bool) -> Reply<Grip> {
        if to_pointer {
            let lines = scene.lines(self.label)?;
            let grab = Thumb::new(lines, self.bar.height).map_or(0., |thumb| thumb.height / 2.);
            self.drag(scene, at, grab)?;
            self.over_thumb(scene, Event::Press)?;
            return Ok(Grip::Thumb(grab));
        }
        self.turn_track(scene, at)?;
        Ok(Grip::Track(Repeat::new(scene.now())))
    }

    /// A line towards the pointer, until the thumb is under it.
    fn turn_track(&self, scene: &Scene<'_>, at: Point) -> Reply<()> {
        let Some(thumb) = Thumb::new(scene.lines(self.label)?, self.bar.height) else {
            return Ok(());
        };
        let y = scene.within(self.bar.clip, at).y;
        if y > thumb.top && y < thumb.top + thumb.height {
            return Ok(());
        }
        self.step(scene, thumb.top < y)
    }

    /// The pointer moved, holding the thumb this far below its top.
    pub fn drag(&self, scene: &Scene<'_>, at: Point, grab: f64) -> Reply<()> {
        let lines = scene.lines(self.label)?;
        let Some(thumb) = Thumb::new(lines, self.bar.height) else {
            return Ok(());
        };
        let top = scene.within(self.bar.clip, at).y - grab;
        self.scroll(scene, thumb.line_at(top, lines, self.bar.height))
    }

    /// The clock moved while the pointer holds the track.
    pub fn hold_track(
        &self,
        scene: &Scene<'_>,
        at: Point,
        repeat: &mut Repeat,
        now: Duration,
    ) -> Reply<()> {
        while repeat.due(now) {
            self.turn_track(scene, at)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(first: usize) -> Lines {
        Lines {
            first,
            last: first + 27,
            end: 62,
        }
    }

    #[test]
    fn the_thumb_shows_the_page_and_where_it_is() {
        let top = Thumb::new(lines(0), 544.).unwrap();
        assert_eq!(top.top, 0.);
        assert!((top.height - 165.0337).abs() < 0.001);
        let end = Thumb::new(lines(62), 544.).unwrap();
        assert_eq!(end.top + end.height, 544.);
        assert_eq!(
            Thumb::new(
                Lines {
                    first: 0,
                    last: 3,
                    end: 0
                },
                544.
            ),
            None
        );
    }

    #[test]
    fn dragging_covers_every_line_and_stops_at_the_ends() {
        let thumb = Thumb::new(lines(0), 544.).unwrap();
        let way = 544. - thumb.height;
        assert_eq!(thumb.line_at(-50., lines(0), 544.), 0);
        assert_eq!(thumb.line_at(way, lines(0), 544.), 62);
        assert_eq!(thumb.line_at(way + 50., lines(0), 544.), 62);
        for line in 0..=62 {
            let top = Thumb::new(lines(line), 544.).unwrap().top;
            assert_eq!(thumb.line_at(top, lines(0), 544.), line);
        }
    }
}
