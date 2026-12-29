//! A box with a word beside it, checked or not. Clicking either turns it.
use super::button::{Event, Focused, Happened, Looks, State};
use super::skin::{Keep, Skin};
use crate::ui::{Clip, Label, Scene};
use ui_model::Reply;

pub(crate) struct CheckBox {
    skin: Skin,
    looks: Looks,
    checked_looks: Looks,
    label: Option<Label>,
    caption: Option<String>,
    checked: bool,
    state: State,
}

impl CheckBox {
    pub fn new(scene: &Scene<'_>, clip: Clip) -> Reply<Self> {
        let skin = Skin::read(scene, clip, Keep::All)?;
        let mut check_box = Self {
            looks: Looks::read(scene, &skin, "")?,
            checked_looks: Looks::read(scene, &skin, "selected_")?,
            skin,
            label: None,
            caption: None,
            checked: false,
            state: State::UP,
        };
        check_box.show(scene)?;
        Ok(check_box)
    }

    pub fn clip(&self) -> Clip {
        self.skin.clip
    }

    pub fn checked(&self) -> bool {
        self.checked
    }

    fn show(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let looks = if self.checked {
            &self.checked_looks
        } else {
            &self.looks
        };
        self.label = self.skin.show(scene, looks.frame(self.state.look))?;
        self.write(scene)
    }

    fn write(&self, scene: &Scene<'_>) -> Reply<()> {
        match (self.label, &self.caption) {
            (Some(label), Some(caption)) => scene.set_text(label, caption),
            _ => Ok(()),
        }
    }

    pub fn set_caption(&mut self, scene: &Scene<'_>, caption: String) -> Reply<()> {
        self.caption = Some(caption);
        self.write(scene)
    }

    pub fn set_checked(&mut self, scene: &Scene<'_>, checked: bool) -> Reply<()> {
        if checked == self.checked {
            return Ok(());
        }
        self.checked = checked;
        // As the movie, it rests even under the pointer until that moves.
        (self.state, _) = self.state.on(Event::Enable(true), Focused::StaysLit);
        self.show(scene)
    }

    /// Clicked is told after it turned.
    pub fn on(&mut self, scene: &Scene<'_>, event: Event) -> Reply<Option<Happened>> {
        let (state, happened) = self.state.on(event, Focused::StaysLit);
        let checked = self.checked ^ (happened == Some(Happened::Clicked));
        if (state, checked) != (self.state, self.checked) {
            self.state = state;
            self.checked = checked;
            self.show(scene)?;
        }
        Ok(happened)
    }
}

#[cfg(test)]
mod tests {
    use super::super::button::Look;
    use super::*;

    #[test]
    fn a_focused_box_stays_lit_while_the_pointer_passes() {
        let (state, _) = State::UP.on(Event::Focus, Focused::StaysLit);
        let (state, happened) = state.on(Event::Enter { held: false }, Focused::StaysLit);
        assert_eq!(
            (state.look, happened),
            (Look::Over, Some(Happened::Hovered))
        );
        let (state, _) = state.on(Event::Leave, Focused::StaysLit);
        assert_eq!(state.look, Look::Over);
    }
}
