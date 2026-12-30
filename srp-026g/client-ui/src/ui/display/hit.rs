//! Hit test from the front of the display list. A shape belongs to its
//! interactive parent. An explicitly disabled control lets the pointer
//! reach the next eligible sibling. A mask supplies coverage only.
use super::*;

enum Hit {
    Empty,
    Geometry,
    Target(Id),
}

enum Probe<'a> {
    Pointer,
    Stencil,
    Collect(Vec<V>),
    /// The nodes a screen cares about. Everything else is air.
    Among(&'a [Id]),
}

struct Test<'a> {
    view: &'a View,
    store: &'a Store,
    stage: (f64, f64),
}

impl Test<'_> {
    fn flag(&self, id: Id, name: &str) -> bool {
        self.store
            .field(id, name)
            .is_none_or(|value| self.view.truth(value))
    }

    fn covers(&self, id: Id) -> bool {
        let p = self.view.local_point(id, self.stage.0, self.stage.1);
        !matches!(self.pick(id, p, &mut Probe::Stencil), Hit::Empty)
    }

    fn pick(&self, id: Id, (x, y): (f64, f64), probe: &mut Probe<'_>) -> Hit {
        let Some(node) = self.store.visual(id) else {
            return Hit::Empty;
        };
        let stencil = matches!(probe, Probe::Stencil);
        if (!stencil && (!node.visible || node.masked.is_some()))
            || node.scroll.is_some_and(|r| !r.contains(x, y))
        {
            return Hit::Empty;
        }
        let area = if !stencil {
            self.store.field(id, "hitArea").and_then(V::id)
        } else {
            None
        };
        let inside = id == self.view.stage
            || id == self.view.root
            || node.scroll.is_some()
            || self
                .view
                .measure(self.store, id)
                .is_some_and(|r| r.contains(x, y));
        if !inside && area.is_none() {
            return Hit::Empty;
        }
        if !stencil && node.mask.is_some_and(|mask| !self.covers(mask)) {
            return Hit::Empty;
        }
        let pointer = matches!(probe, Probe::Pointer);
        let children = !pointer || self.flag(id, "mouseChildren");
        let mut own = false;
        if inside {
            for (index, &child) in node.children.iter().enumerate().rev() {
                let Some(c) = self.store.visual(child) else {
                    continue;
                };
                if c.placed.as_ref().is_some_and(|p| p.clip_depth.is_some()) {
                    continue;
                }
                let Some(inverse) = c.local().inverse() else {
                    continue;
                };
                let point = project(inverse, x, y);
                if !stencil
                    && let Some(place) = &c.placed
                    && node.children[..index].iter().any(|&earlier| {
                        self.store
                            .visual(earlier)
                            .and_then(|d| d.placed.as_ref())
                            .is_some_and(|p| {
                                p.clip_depth.is_some_and(|end| place.key.depth <= end)
                                    && !self.covers(earlier)
                            })
                    })
                {
                    continue;
                }
                match self.pick(child, point, probe) {
                    Hit::Target(target) if children => return Hit::Target(target),
                    Hit::Geometry | Hit::Target(_) => {
                        // Flash searches interactive siblings first. An
                        // authored decoration over a text box is part of
                        // the panel's hit area only if no control wins.
                        own = true;
                        if stencil || (pointer && !children) {
                            break;
                        }
                    }
                    Hit::Empty => {}
                }
            }
        }
        let drawn = inside
            && (match &node.visual {
                Visual::Art { symbol, ratio } => {
                    self.view.art.hit(*symbol, *ratio, x, y, node.local())
                }
                Visual::Text(field) => field.bounds(&self.view.art.fonts).contains(x, y),
                Visual::Bitmap => self
                    .view
                    .bitmap_rect(self.store, id)
                    .is_some_and(|r| r.contains(x, y)),
                _ => false,
            } || node
                .drawing
                .as_ref()
                .is_some_and(|drawing| drawing.hit(x, y, node.local())));
        if let Probe::Collect(found) = probe {
            if drawn {
                found.push(Object(id));
            }
            return Hit::Empty;
        }
        if !area.map_or(own || drawn, |area| self.covers(area)) {
            return Hit::Empty;
        }
        if let Probe::Among(nodes) = probe {
            return if nodes.contains(&id) {
                Hit::Target(id)
            } else {
                Hit::Geometry
            };
        }
        if stencil
            || !self
                .view
                .library
                .inherits(self.store.node(id).class, "InteractiveObject")
        {
            return Hit::Geometry;
        }
        if self.flag(id, "mouseEnabled") {
            Hit::Target(id)
        } else {
            Hit::Geometry
        }
    }
}

impl View {
    pub(in crate::ui) fn target_at(&self, x: f64, y: f64) -> Id {
        let probe = Test {
            view: self,
            store: &self.store.borrow(),
            stage: (x, y),
        };
        match probe.pick(self.stage, (x, y), &mut Probe::Pointer) {
            Hit::Target(id) => id,
            _ => self.stage,
        }
    }

    /// The frontmost of these nodes that has something drawn under the
    /// point of the window, itself or in a part of it.
    pub(super) fn pick(&self, (x, y): (f64, f64), among: &[Id]) -> Option<Id> {
        let probe = Test {
            view: self,
            store: &self.store.borrow(),
            stage: (x, y),
        };
        match probe.pick(self.stage, (x, y), &mut Probe::Among(among)) {
            Hit::Target(id) => Some(id),
            _ => None,
        }
    }

    pub(super) fn coverage(&self, id: Id, x: f64, y: f64) -> bool {
        Test {
            view: self,
            store: &self.store.borrow(),
            stage: (x, y),
        }
        .covers(id)
    }

    pub(super) fn objects_under(&self, id: Id, x: f64, y: f64) -> Vec<V> {
        let mut probe = Probe::Collect(Vec::new());
        Test {
            view: self,
            store: &self.store.borrow(),
            stage: (x, y),
        }
        .pick(id, self.local_point(id, x, y), &mut probe);
        let Probe::Collect(mut found) = probe else {
            unreachable!()
        };
        found.reverse();
        found
    }

    pub(in crate::ui) fn tab_candidates(&self) -> Vec<Id> {
        let mut nodes = vec![self.stage];
        let store = self.store.borrow();
        let mut choices = Vec::new();
        while let Some(id) = nodes.pop() {
            let Some(d) = store.visual(id) else {
                continue;
            };
            if !d.visible || d.masked.is_some() {
                continue;
            }
            if store.field(id, "tabChildren").is_none_or(|v| self.truth(v)) {
                nodes.extend(d.children.iter().rev());
            }
            if store.field(id, "tabEnabled").map_or_else(
                || d.field().is_some_and(text::Field::accepts_input),
                |v| self.truth(v),
            ) {
                let index = store
                    .field(id, "tabIndex")
                    .map(|v| self.int(v))
                    .filter(|&n| n >= 0);
                let r = self.in_space(id, Some(self.stage));
                choices.push((id, index, r));
            }
        }
        if choices.iter().any(|(_, index, _)| index.is_some()) {
            choices.retain(|(_, index, _)| index.is_some());
            choices.sort_by_key(|(_, index, _)| *index);
        } else {
            choices.sort_by(|(_, _, a), (_, _, b)| {
                a.y.total_cmp(&b.y).then_with(|| a.x.total_cmp(&b.x))
            });
        }
        choices.into_iter().map(|(id, _, _)| id).collect()
    }
}
