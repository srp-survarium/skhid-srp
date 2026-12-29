use super::*;

fn button_index(button: MouseButton) -> Option<usize> {
    match button {
        MouseButton::Left => Some(0),
        MouseButton::Right => Some(1),
        MouseButton::Middle => Some(2),
        MouseButton::Unknown => None,
    }
}

impl View {
    pub(in crate::ui) fn pointer(&self) -> (f64, f64) {
        self.input.pointer.get().map_or((0., 0.), |p| (p.x, p.y))
    }

    fn mouse(
        &self,
        id: Id,
        kind: Name,
        related: Option<Id>,
        button: usize,
        delta: f64,
    ) -> Reply<bool> {
        let bubbles = !matches!(kind, "rollOver" | "rollOut");
        if !bubbles && !self.listens(id, kind) {
            return Ok(true);
        }
        let class = if matches!(kind, "mouseDown" | "mouseUp" | "click" | "doubleClick")
            && self.library.panel("scaleform.gfx.MouseEventEx").is_some()
        {
            "scaleform.gfx.MouseEventEx"
        } else {
            "MouseEvent"
        };
        let event = self.event(class, kind, bubbles, kind == "mouseWheel");
        let (x, y) = self.pointer();
        let (local_x, local_y) = self.local_point(id, x, y);
        for (key, value) in [
            ("buttonIdx", Number(button as f64)),
            ("mouseIdx", Number(0.)),
            ("localX", Number(local_x)),
            ("localY", Number(local_y)),
            ("stageX", Number(x)),
            ("stageY", Number(y)),
            ("relatedObject", related.map_or(Null, Object)),
            ("delta", Number(delta)),
            ("buttonDown", Flag(self.input.buttons[0].get().is_some())),
        ] {
            self.write_field(event, key, value)?;
        }
        self.modifiers(event)?;
        self.emit(id, event)
    }

    fn hover(&self, previous: Option<Id>, next: Option<Id>) -> Reply<()> {
        if previous == next {
            return Ok(());
        }
        let path = |target: Option<Id>| {
            let mut list = target.map_or_else(Vec::new, |id| self.ancestors(id));
            if let Some(id) = target {
                list.insert(0, id);
            }
            list
        };
        let mut old = path(previous);
        let mut new = path(next);
        while !old.is_empty() && old.last() == new.last() {
            old.pop();
            new.pop();
        }
        if let Some(id) = previous {
            self.mouse(id, "mouseOut", next, 0, 0.)?;
        }
        for id in old {
            self.mouse(id, "rollOut", next, 0, 0.)?;
        }
        for id in new.into_iter().rev() {
            self.mouse(id, "rollOver", previous, 0, 0.)?;
        }
        if let Some(id) = next {
            self.mouse(id, "mouseOver", previous, 0, 0.)?;
        }
        Ok(())
    }

    fn cursor_at(&self, over: Id, x: f64, y: f64) -> LoginCursor {
        if !matches!(self.movie, Movie::LoginMenu | Movie::LobbyMenu) {
            return LoginCursor::Arrow;
        }
        if let Some(cursor) = self.with_field(over, |field| {
            let (x, y) = self.local_point(over, x, y);
            if field.link(&self.art.fonts, x, y).is_some() {
                LoginCursor::Button
            } else if field.selectable() {
                LoginCursor::IBeam
            } else {
                LoginCursor::Arrow
            }
        }) {
            return cursor;
        }
        if self
            .field(Object(over), "buttonMode")
            .is_some_and(|v| self.truth(v))
            && self
                .field(Object(over), "useHandCursor")
                .is_none_or(|v| self.truth(v))
        {
            LoginCursor::Button
        } else {
            LoginCursor::Arrow
        }
    }

    fn set_pointer(&self, pointer: Option<Pointer>) -> Reply<()> {
        let previous = self.input.pointer.replace(pointer);
        self.hover(previous.map(|p| p.over), pointer.map(|p| p.over))?;
        let cursor = |p: Option<Pointer>| p.map_or(LoginCursor::Arrow, |p| p.cursor) as u32;
        let next = cursor(pointer);
        if cursor(previous) != next {
            self.external("set_mouse_cursor", &[Number(f64::from(next))])?;
        }
        Ok(())
    }

    fn update_pointer(&self, x: f64, y: f64) -> Reply<Id> {
        let over = self.target_at(x, y);
        let cursor = self.cursor_at(over, x, y);
        self.set_pointer(Some(Pointer { x, y, over, cursor }))?;
        Ok(over)
    }

    pub fn retarget(&self) -> Reply<()> {
        if let Some(p) = self.input.pointer.get() {
            self.update_pointer(p.x, p.y)?;
        }
        Ok(())
    }

    pub(super) fn leave(&self) -> Reply<bool> {
        if self.input.pointer.get().is_some() {
            self.set_pointer(None)?;
            self.notify(self.stage, "mouseLeave", false)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn move_pointer(&self, x: f64, y: f64) -> Reply<bool> {
        if let Some(drag) = self.input.drag.get() {
            let (mut left, mut top) = self
                .parent(drag.target)
                .map_or((x, y), |p| self.local_point(p, x, y));
            left += drag.offset.0;
            top += drag.offset.1;
            if let Some(r) = drag.limit {
                left = left.max(r.x).min(r.right());
                top = top.max(r.y).min(r.bottom());
            }
            self.set(Object(drag.target), "x", Number(left))?;
            self.set(Object(drag.target), "y", Number(top))?;
        }
        let target = self.update_pointer(x, y)?;
        if let Some(Press {
            target,
            selection: Some(anchor),
            ..
        }) = self.input.buttons[0].get()
            && self.attached(target)
        {
            let (px, py) = self.local_point(target, x, y);
            if let Some(caret) = self.with_field(target, |f| f.char_at(&self.art.fonts, px, py)) {
                self.select_text(target, text::Selection { anchor, caret })?;
            }
        }
        self.mouse(target, "mouseMove", None, 0, 0.)?;
        Ok(target != self.stage)
    }

    pub(super) fn press(
        &self,
        x: f64,
        y: f64,
        button: MouseButton,
        index: Option<usize>,
    ) -> Reply<bool> {
        let Some(button) = button_index(button) else {
            return Ok(false);
        };
        let target = self.update_pointer(x, y)?;
        let selection = if button == 0 {
            let (px, py) = self.local_point(target, x, y);
            if let Some((caret, old)) = self
                .with_field(target, |f| {
                    f.selectable()
                        .then(|| (f.char_at(&self.art.fonts, px, py), f.selection()))
                })
                .flatten()
            {
                let anchor = if self.input.shift() {
                    old.anchor
                } else {
                    caret
                };
                self.select_text(target, text::Selection { anchor, caret })?;
                Some(anchor)
            } else {
                None
            }
        } else {
            None
        };
        self.input.buttons[button].set(Some(Press {
            target,
            selection,
            index,
        }));
        let before = self.focus();
        self.mouse(target, "mouseDown", None, button, 0.)?;
        if button == 0 && self.focus() == before && self.attached(target) {
            self.mouse_focus(target)?;
        }
        Ok(target != self.stage)
    }

    fn common_target(&self, a: Id, b: Id) -> Option<Id> {
        if a == b {
            return Some(a);
        }
        let parents = self.ancestors(b);
        std::iter::once(a)
            .chain(self.ancestors(a))
            .find(|id| *id == b || parents.contains(id))
    }

    pub(super) fn release(&self, x: f64, y: f64, button: MouseButton) -> Reply<bool> {
        let Some(button) = button_index(button) else {
            return Ok(false);
        };
        let target = self.update_pointer(x, y)?;
        let press = self.input.buttons[button].take();
        self.mouse(target, "mouseUp", None, button, 0.)?;
        if let Some(press) = press
            && let Some(control) = self.common_target(press.target, target)
        {
            let now = self.elapsed();
            let double = button == 0
                && self
                    .field(Object(control), "doubleClickEnabled")
                    .is_some_and(|v| self.truth(v))
                && press.index.map_or_else(
                    || {
                        self.input.previous.get().is_some_and(|(previous, at)| {
                            previous == control
                                && now.saturating_sub(at) < Duration::from_millis(500)
                        })
                    },
                    |i| i % 2 == 1,
                );
            if button == 0 {
                self.input.previous.set((!double).then_some((control, now)));
            }
            if double {
                self.mouse(control, "doubleClick", None, 0, 0.)?;
            } else {
                self.mouse(control, "click", None, button, 0.)?;
                // Chat records the button on click. Deliver the link
                // afterwards, for right-click menus as well as replies.
                let (px, py) = self.local_point(control, x, y);
                if self.attached(control)
                    && let Some(link) = self
                        .with_field(control, |f| f.link(&self.art.fonts, px, py))
                        .flatten()
                {
                    let event = self.event("TextEvent", "link", true, false);
                    self.write_field(event, "text", self.text(&link))?;
                    self.emit(control, event)?;
                }
            }
        }
        Ok(target != self.stage)
    }

    pub(super) fn wheel(&self, lines: f64) -> Reply<bool> {
        let target = self.input.pointer.get().map_or(self.stage, |p| p.over);
        if self.mouse(target, "mouseWheel", None, 0, lines)?
            && self.is_class(Object(target), "TextField")
            && self.truth(self.get(Object(target), "mouseWheelEnabled")?)
        {
            let first = self.number(self.get(Object(target), "scrollV")?);
            self.set(Object(target), "scrollV", Number(first - lines))?;
        }
        Ok(target != self.stage)
    }

    pub(in crate::ui) fn set_drag(&self, target: Id, method: Name, args: &[V]) -> Reply {
        if method == "stopDrag" {
            self.input.drag.set(None);
            return Ok(Undefined);
        }
        let (x, y) = self.pointer();
        let (x, y) = self
            .parent(target)
            .map_or((x, y), |p| self.local_point(p, x, y));
        let offset = if self.truth(arg(args, 0)) {
            (0., 0.)
        } else {
            (
                self.number(self.get(Object(target), "x")?) - x,
                self.number(self.get(Object(target), "y")?) - y,
            )
        };
        let limit = arg(args, 1);
        let limit = (!limit.missing()).then(|| self.rect(limit));
        self.input.drag.set(Some(Drag {
            target,
            offset,
            limit,
        }));
        Ok(Undefined)
    }
}
