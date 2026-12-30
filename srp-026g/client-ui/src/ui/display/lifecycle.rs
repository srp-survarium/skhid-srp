//! Construction and placement use the same path for a child on a
//! timeline and a panel made by a handler. Named children must exist by
//! the time the parent constructor calls its base initializer.
use super::*;

impl Display {
    fn place(&mut self, placed: Rc<Placed>) {
        let old = self.placed.as_ref();
        if old.is_none_or(|p| p.matrix != placed.matrix) {
            self.pose = placed.matrix.into();
        }
        if old.is_none_or(|p| p.color != placed.color) {
            self.color = placed.color;
        }
        if old.is_none_or(|p| p.visible != placed.visible) {
            self.visible = placed.visible;
        }
        if old.is_none_or(|p| p.blend != placed.blend) {
            self.blend = placed.blend;
        }
        if old.is_none_or(|p| p.filters != placed.filters) {
            self.filters = placed.filters.clone();
        }
        if let Visual::Art { ratio, .. } = &mut self.visual {
            *ratio = placed.ratio;
        }
        self.placed = Some(placed);
    }
}

impl View {
    pub(in crate::ui) fn symbol_for(&self, mut class: Name) -> Option<u16> {
        while let Some(panel) = self.library.panel(class) {
            if let Some(&symbol) = self.art.symbols.get(class) {
                return Some(symbol);
            }
            class = panel.base;
        }
        None
    }

    fn visual_kind(&self, class: Name, symbol: Option<u16>) -> Reply<Visual> {
        if let Some(symbol) = symbol {
            return Ok(
                match self.art.characters.get(&symbol).ok_or(Fault::Artwork)? {
                    Character::Sprite(_) => Display::clip(Some(symbol)),
                    Character::Edit(field) => Visual::Text(Box::new(field.clone())),
                    Character::Bitmap => Visual::Bitmap,
                    _ => Visual::Art { symbol, ratio: 0 },
                },
            );
        }
        Ok(match self.library.native(class) {
            "TextField" => Visual::Text(Box::default()),
            "MovieClip" => Display::clip(None),
            "Bitmap" => Visual::Bitmap,
            _ => Visual::Group,
        })
    }

    fn symbol_class(&self, symbol: u16) -> Reply<Name> {
        if let Some(name) = self.art.links.get(&symbol)
            && let Some(panel) = self.library.panel(name)
            && self.library.inherits(panel.name, "DisplayObject")
        {
            return Ok(panel.name);
        }
        Ok(
            match self.art.characters.get(&symbol).ok_or(Fault::Artwork)? {
                Character::Sprite(_) => "MovieClip",
                Character::Bitmap => "Bitmap",
                Character::Edit(_) => "TextField",
                Character::Static(_) => "StaticText",
                Character::Shape(..) | Character::Morph(..) => "Shape",
            },
        )
    }

    fn allocate_visual(
        &self,
        class: Name,
        symbol: Option<u16>,
        placed: Option<Rc<Placed>>,
    ) -> Reply<Id> {
        self.iteration()?;
        let visual = self.visual_kind(class, symbol)?;
        let name = placed
            .as_ref()
            .and_then(|p| p.name.clone())
            .unwrap_or_else(|| {
                let next = self.timeline.serial.get().wrapping_add(1);
                self.timeline.serial.set(next);
                format!("instance{next}")
            });
        let mut node = Display::new(visual, name);
        if let Some(p) = placed {
            node.place(p);
        }
        let id = self
            .allocate(class, Body::Display(Box::new(node)))
            .id()
            .ok_or(Fault::Target)?;
        if let Some(symbol) = symbol
            && let Ok(sprite) = self.art.sprite(symbol)
            && sprite.frames() > 1
        {
            self.timeline.staged.borrow_mut().push(id);
        }
        Ok(id)
    }

    pub(in crate::ui) fn new_visual(&self, class: Name, args: &[V]) -> Reply {
        let symbol = self.symbol_for(class);
        let id = self.allocate_visual(class, symbol, None)?;
        self.populate(id, symbol, 0)?;
        self.create(Object(id), class, args)
    }

    /// A detached instance of an exported symbol with its first frame's
    /// children, as a timeline placement makes one.
    pub(super) fn instance_of(&self, symbol: u16) -> Reply<Id> {
        let class = self.symbol_class(symbol)?;
        self.class(class)?;
        let id = self.allocate_visual(class, Some(symbol), None)?;
        self.populate(id, Some(symbol), 0)?;
        self.create(Object(id), class, &[])?;
        Ok(id)
    }

    fn place_child(&self, parent: Id, p: Rc<Placed>, depth: u8) -> Reply<()> {
        let class = self.symbol_class(p.character)?;
        self.class(class)?;
        let child = self.allocate_visual(class, Some(p.character), Some(p.clone()))?;
        {
            let mut store = self.store.borrow_mut();
            let at = store
                .visual(parent)
                .ok_or(Fault::Target)?
                .children
                .iter()
                .position(|&id| {
                    store
                        .visual(id)
                        .and_then(|n| n.placed.as_ref())
                        .is_some_and(|earlier| earlier.key.depth > p.key.depth)
                });
            let siblings = &mut store.visual_mut(parent)?.children;
            siblings.insert(at.unwrap_or(siblings.len()), child);
            store.visual_mut(child)?.parent = Some(parent);
            if let Some(name) = &p.name {
                store.set(parent, name, Object(child));
            }
            store.invalidate_bounds(parent);
        }
        self.populate(child, Some(p.character), depth)?;
        if class == "Bitmap" {
            let image = self.linked_image(p.character)?;
            self.create(Object(child), class, &[image])?;
        } else {
            self.create(Object(child), class, &[])?;
        }
        if self.parent(child) == Some(parent) {
            self.notify(child, "added", true)?;
            if self.attached(child) {
                self.notify(child, "addedToStage", false)?;
            }
        }
        Ok(())
    }

    pub(super) fn populate(&self, parent: Id, symbol: Option<u16>, depth: u8) -> Reply<()> {
        let Some(symbol) = symbol else {
            return Ok(());
        };
        let Ok(sprite) = self.art.sprite(symbol) else {
            return Ok(());
        };
        let Some(frame) = sprite.frame(0) else {
            return Ok(());
        };
        if depth >= 96 {
            return Err(Fault::Artwork);
        }
        for child in frame {
            self.place_child(parent, child.clone(), depth + 1)?;
        }
        Ok(())
    }

    fn tree_event(&self, node: Id, kind: Name) -> Reply<()> {
        let mut work = vec![node];
        while let Some(current) = work.pop() {
            self.iteration()?;
            self.notify(current, kind, false)?;
            work.extend(self.children(current).into_iter().rev());
        }
        Ok(())
    }

    pub(in crate::ui) fn detach(&self, parent: Id, child: Id) -> Reply {
        if self.parent(child) != Some(parent) {
            return Err(Fault::Argument);
        }
        self.notify(child, "removed", true)?;
        if self.attached(child) {
            self.tree_event(child, "removedFromStage")?;
        }
        if self.parent(child) == Some(parent) {
            self.update(parent, |p| p.children.retain(|&id| id != child))?;
            self.update(child, |c| {
                c.parent = None;
                c.placed = None;
            })?;
            self.focus_detached(child)?;
        }
        Ok(Object(child))
    }

    pub(in crate::ui) fn attach(&self, parent: Id, child: Id, index: usize) -> Reply {
        let path = self.ancestors(parent);
        if child == parent || path.contains(&child) || self.visual(child, |_| ()).is_none() {
            return Err(Fault::Argument);
        }
        if path.len() > 128 {
            return Err(Fault::Limit);
        }
        let old = self.parent(child);
        if old == Some(parent) {
            self.update(parent, |p| {
                p.children.retain(|&id| id != child);
                p.children.insert(index.min(p.children.len()), child);
            })?;
        } else {
            if let Some(previous) = old {
                self.detach(previous, child)?;
            }
            self.update(parent, |p| {
                p.children.insert(index.min(p.children.len()), child)
            })?;
            self.update(child, |c| c.parent = Some(parent))?;
            self.notify(child, "added", true)?;
            if self.attached(child) {
                self.tree_event(child, "addedToStage")?;
            }
        }
        Ok(Object(child))
    }

    pub(super) fn clip(&self, id: Id) -> Option<(Option<u16>, usize, Motion)> {
        self.visual(id, |d| match &d.visual {
            Visual::Clip(c) => Some((c.symbol, c.frame, c.motion)),
            _ => None,
        })
        .flatten()
    }

    pub(super) fn set_frame(&self, id: Id, frame: usize, motion: Motion) -> Reply<()> {
        // A playhead update does not move the display object. Placement,
        // removal and child transforms already invalidate bounds when
        // something in the picture changes.
        let (symbol, previous) = {
            let mut store = self.store.borrow_mut();
            let Visual::Clip(c) = &mut store.visual_mut(id)?.visual else {
                return Ok(());
            };
            c.motion = motion;
            let Some(symbol) = c.symbol else {
                return Ok(());
            };
            if c.frame == frame {
                return Ok(());
            }
            (symbol, std::mem::replace(&mut c.frame, frame))
        };
        let sprite = self.art.sprite(symbol).map_err(|_| Fault::Artwork)?;
        let Some(places) = sprite.frame(frame) else {
            return Err(Fault::Artwork);
        };
        if let Some(old) = sprite.frame(previous)
            && old.len() == places.len()
            && places.iter().zip(old).all(|(a, b)| Rc::ptr_eq(a, b))
        {
            self.queue_frame(id);
            return Ok(());
        }
        let mut kept = BTreeMap::new();
        for child in self.children(id) {
            let Some(before) = self.visual(child, |n| n.placed.clone()).flatten() else {
                continue;
            };
            if places
                .iter()
                .any(|next| next.key == before.key && next.character == before.character)
            {
                kept.insert(before.key.depth, (child, before));
            } else {
                // Removal listeners still address the outgoing control by
                // its instance name (e.g. the gamma calibration overlay).
                self.detach(id, child)?;
                if let Some(name) = &before.name
                    && self.field(Object(id), name) == Some(Object(child))
                {
                    self.write_field(Object(id), name, Null)?;
                }
            }
        }
        for place in places {
            if let Some((child, before)) = kept.get(&place.key.depth) {
                if !Rc::ptr_eq(before, place) {
                    self.update(*child, |node| node.place(place.clone()))?;
                }
            } else {
                self.place_child(id, place.clone(), 0)?;
            }
        }
        self.queue_frame(id);
        Ok(())
    }

    fn queue_frame(&self, id: Id) {
        if self.visual(
            id,
            |node| matches!(&node.visual,Visual::Clip(c) if c.callbacks.contains_key(&c.frame)),
        ) == Some(true)
        {
            self.timeline.pending.borrow_mut().insert(id);
        }
    }

    pub(super) fn frame_method(&self, id: Id, method: Name, args: &[V]) -> Reply {
        if method == "addFrameScript" {
            self.update(id, |node| {
                if let Visual::Clip(clip) = &mut node.visual {
                    for pair in args.as_chunks::<2>().0 {
                        if let Number(index) = pair[0] {
                            if pair[1].missing() {
                                clip.callbacks.remove(&(index as usize));
                            } else {
                                clip.callbacks.insert(index as usize, pair[1]);
                            }
                        }
                    }
                }
            })?;
            self.queue_frame(id);
            return Ok(Undefined);
        }
        let Some((symbol, current, _)) = self.clip(id) else {
            return Ok(Undefined);
        };
        let motion = if matches!(method, "play" | "gotoAndPlay") {
            Motion::Play
        } else {
            Motion::Stop
        };
        let sprite = symbol.and_then(|symbol| self.art.sprite(symbol).ok());
        let max = sprite.map_or(1, art::Sprite::frames).saturating_sub(1);
        let frame = match method {
            "nextFrame" => (current + 1).min(max),
            "prevFrame" => current.saturating_sub(1),
            "gotoAndPlay" | "gotoAndStop" => {
                let value = arg(args, 0);
                if let V::Text(text) = value {
                    let store = self.store.borrow();
                    let label = store.text(text);
                    if let Some((frame, _)) = sprite
                        .and_then(|s| s.labels.iter().find(|(_, l)| l.eq_ignore_ascii_case(label)))
                    {
                        *frame
                    } else if let Ok(index) = label.parse::<usize>() {
                        index.saturating_sub(1).min(max)
                    } else {
                        current
                    }
                } else {
                    (self.int(value).max(1) as usize - 1).min(max)
                }
            }
            _ => current,
        };
        // A tab switch can be followed by the game's data immediately.
        // Apply its destination defaults before the caller binds those data.
        // A seek from the clip's own callback waits until the callback
        // returns. Plain play/stop only change motion, even during a seek.
        if !matches!(method, "play" | "stop") {
            let mut store = self.store.borrow_mut();
            if let Visual::Clip(clip) = &mut store.visual_mut(id)?.visual
                && let FrameCallback::Running { seek } = &mut clip.callback
            {
                clip.motion = motion;
                *seek = Some(frame);
                return Ok(Undefined);
            }
        }
        self.set_frame(id, frame, motion)?;
        if frame != current {
            self.run_branch(id)?;
        }
        Ok(Undefined)
    }

    /// The new frame's callbacks of a clip and of all it holds. The game
    /// runs them before `gotoAndStop` returns (0x7602B0), and its next call
    /// uses what they set up: the match bar's slots.
    fn run_branch(&self, id: Id) -> Reply<()> {
        loop {
            let mut order = self.timeline.frame_order(&self.store.borrow());
            order.retain(|&node| node == id || self.ancestors(node).contains(&id));
            if order.is_empty() {
                return Ok(());
            }
            for node in order {
                self.run_frame(node)?;
            }
        }
    }

    pub(super) fn next_frames(&self) -> Reply<()> {
        let ids = self.timeline.clips.borrow().clone();
        for id in ids {
            let Some((Some(symbol), frame, motion)) = self.clip(id) else {
                continue;
            };
            if motion != Motion::Stop && self.attached(id) {
                let length = self
                    .art
                    .sprite(symbol)
                    .map_err(|_| Fault::Artwork)?
                    .frames();
                let next = (frame + 1) % length;
                self.set_frame(id, next, motion)?;
                if let Motion::Section(playing) = motion {
                    self.arrive(id, playing, next)?;
                }
            }
        }
        Ok(())
    }

    fn run_frame(&self, id: Id) -> Reply<()> {
        // A parent may already have run a child's new frame. Consume only
        // pending work and resolve the callback against the current frame.
        while self.timeline.pending.borrow_mut().swap_remove(&id) {
            let function = {
                let mut store = self.store.borrow_mut();
                let Visual::Clip(clip) = &mut store.visual_mut(id)?.visual else {
                    break;
                };
                let Some(&function) = clip.callbacks.get(&clip.frame) else {
                    break;
                };
                clip.callback = FrameCallback::Running { seek: None };
                function
            };
            let result = self.call(function, &[]);
            let (action, motion) = {
                let mut store = self.store.borrow_mut();
                let Visual::Clip(clip) = &mut store.visual_mut(id)?.visual else {
                    return Err(Fault::Target);
                };
                (std::mem::take(&mut clip.callback), clip.motion)
            };
            self.callback_result(result)?;
            if let FrameCallback::Running { seek: Some(frame) } = action {
                self.set_frame(id, frame, motion)?;
            }
        }
        Ok(())
    }

    pub(super) fn flush_frames(&self) -> Reply<()> {
        while !self.timeline.pending.borrow().is_empty() {
            let order = self.timeline.frame_order(&self.store.borrow());
            for id in order {
                self.run_frame(id)?;
            }
        }
        Ok(())
    }
}

impl Timeline {
    /// Named children must be present before their parent's constructor
    /// runs. Frame callbacks have the opposite order, parent first and
    /// then siblings in display order. Visit only branches with work.
    fn frame_order(&self, store: &Store) -> Vec<Id> {
        let pending = self.pending.borrow();
        if pending.len() <= 1 {
            return pending.iter().copied().collect();
        }
        let mut branches = rustc_hash::FxHashSet::default();
        let mut roots = vec![];
        for &id in pending.iter() {
            let mut at = id;
            while branches.insert(at) {
                if let Some(parent) = store.visual(at).and_then(|d| d.parent) {
                    at = parent;
                } else {
                    roots.push(at);
                    break;
                }
            }
        }
        roots.reverse();
        let mut order = Vec::with_capacity(pending.len());
        while let Some(id) = roots.pop() {
            if pending.contains(&id) {
                order.push(id);
            }
            if let Some(node) = store.visual(id) {
                roots.extend(
                    node.children
                        .iter()
                        .rev()
                        .copied()
                        .filter(|child| branches.contains(child)),
                );
            }
        }
        order
    }
}
