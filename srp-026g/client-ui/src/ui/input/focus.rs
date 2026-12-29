use super::*;

impl View {
    pub(in crate::ui) fn focus(&self) -> Option<Id> {
        self.input.focus.get()
    }

    fn focus_event(
        &self,
        id: Id,
        kind: Name,
        related: Option<Id>,
        key: u8,
        request: bool,
    ) -> Reply<bool> {
        let event = self.event("FocusEvent", kind, true, request);
        self.write_field(event, "relatedObject", related.map_or(Null, Object))?;
        self.write_field(event, "keyCode", Number(key.into()))?;
        self.write_field(event, "shiftKey", Flag(self.input.shift()))?;
        self.emit(id, event)
    }

    pub(in crate::ui) fn set_focus(&self, next: Option<Id>) -> Reply<()> {
        if let Some(id) = next
            && (!self.attached(id) || !self.is_class(Object(id), "InteractiveObject"))
        {
            return Ok(());
        }
        let previous = self.input.focus.replace(next);
        if previous == next {
            return Ok(());
        }
        if let Some(id) = previous {
            self.focus_event(id, "focusOut", next, 0, false)?;
        }
        if let Some(id) = next
            && self.focus() == next
        {
            self.focus_event(id, "focusIn", previous, 0, false)?;
        }
        Ok(())
    }

    pub(in crate::ui) fn focus_detached(&self, detached: Id) -> Reply<()> {
        if let Some(id) = self.focus()
            && (id == detached || !self.attached(id))
        {
            self.set_focus(None)?;
        }
        if let Some(drag) = self.input.drag.get()
            && !self.attached(drag.target)
        {
            self.input.drag.set(None);
        }
        if let Some((id, _)) = self.input.previous.get()
            && !self.attached(id)
        {
            self.input.previous.set(None);
        }
        Ok(())
    }

    pub(super) fn mouse_focus(&self, hit: Id) -> Reply<()> {
        let previous = self.focus();
        let related = (hit != self.stage).then_some(hit);
        if related == previous {
            return Ok(());
        }
        if !self.focus_event(
            previous.unwrap_or(self.stage),
            "mouseFocusChange",
            related,
            0,
            true,
        )? || self.focus() != previous
        {
            return Ok(());
        }
        let eligible = related.filter(|&id| {
            self.with_field(id, text::Field::selectable)
                .unwrap_or_default()
                || self
                    .field(Object(id), "tabEnabled")
                    .is_some_and(|v| self.truth(v))
        });
        self.set_focus(eligible)
    }

    fn tab(&self, previous: Option<Id>) -> Reply<()> {
        let choices = self.tab_candidates();
        if choices.is_empty() {
            return Ok(());
        }
        let count = choices.len();
        let current = choices.iter().position(|&id| Some(id) == previous);
        let index = if self.input.shift() {
            current.map_or(count - 1, |i| (i + count - 1) % count)
        } else {
            current.map_or(0, |i| (i + 1) % count)
        };
        let next = Some(choices[index]);
        if self.focus_event(
            previous.unwrap_or(self.stage),
            "keyFocusChange",
            next,
            9,
            true,
        )? && self.focus() == previous
        {
            self.set_focus(next)?;
        }
        Ok(())
    }

    pub(super) fn keyboard(&self, key: KeyDescriptor, down: bool) -> Reply<bool> {
        let code = key.physical_key as u8;
        self.input.set_key(code, down);
        let previous = self.focus();
        let target = previous.unwrap_or(self.stage);
        let kind = if down { "keyDown" } else { "keyUp" };
        let event = self.event("KeyboardEvent", kind, true, true);
        let char_code = match key.logical_key {
            LogicalKey::Character(c) => u32::from(c),
            _ if matches!(code, 8 | 9 | 13 | 27 | 32) => u32::from(code),
            _ => 0,
        };
        let location = match key.key_location {
            KeyLocation::Standard => 0.,
            KeyLocation::Left => 1.,
            KeyLocation::Right => 2.,
            KeyLocation::Numpad => 3.,
        };
        self.write_field(event, "keyCode", Number(code.into()))?;
        self.write_field(event, "charCode", Number(char_code.into()))?;
        self.write_field(event, "keyLocation", Number(location))?;
        self.modifiers(event)?;
        self.emit(target, event)?;
        // Most views drive Tab through their focus manager during this
        // key event. Never advance a second time on the same keystroke.
        if down && key.physical_key == PhysicalKey::Tab && self.focus() == previous {
            self.tab(previous)?;
        }
        Ok(previous.is_some() || self.listens(self.stage, kind))
    }
}
