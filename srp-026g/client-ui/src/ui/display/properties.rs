//! Public display-object properties. Changes to scale, text, masking and
//! child order invalidate the same bounds used for hit testing and paint.
use super::*;
use swf::{Fixed8, Twips};

impl Display {
    // The text control reports the top-left of its field, which may have
    // a signed inset relative to the symbol's registration point.
    pub(super) fn field_origin(&self, fonts: &text::Fonts) -> (Twips, Twips) {
        if let Visual::Text(field) = &self.visual {
            let r = field.bounds(fonts);
            let (x, y) = self.pose.scale();
            (Twips::from_pixels(x * r.x), Twips::from_pixels(y * r.y))
        } else {
            (Twips::ZERO, Twips::ZERO)
        }
    }
}

impl Display {
    /// Its place in its parent, a text field's by the corner of its box.
    pub(super) fn position(&self, fonts: &text::Fonts) -> (f64, f64) {
        let (x, y) = self.field_origin(fonts);
        let m = self.pose.matrix();
        ((m.tx + x).to_pixels(), (m.ty + y).to_pixels())
    }

    pub(super) fn set_x(&mut self, x: f64, fonts: &text::Fonts) {
        self.pose
            .set_x(Twips::from_pixels(x) - self.field_origin(fonts).0);
    }

    pub(super) fn set_y(&mut self, y: f64, fonts: &text::Fonts) {
        self.pose
            .set_y(Twips::from_pixels(y) - self.field_origin(fonts).1);
    }

    pub(super) fn set_alpha(&mut self, alpha: f64) {
        self.color.a_multiply = Fixed8::from_f64(alpha.clamp(0., 1.));
    }
}

impl View {
    fn bound_handle(&self, id: Id, name: Name, body: Body, key: Name) -> Reply {
        let handle = self.allocate(name, body);
        self.write_field(Object(id), key, handle)
    }

    pub(in crate::ui) fn display_read(&self, id: Id, key: &str) -> Reply<Option<V>> {
        let obj = Object(id);
        if self.is_class(obj, "TextField")
            && let Some(v) = self.field_read(id, key)?
        {
            return Ok(Some(v));
        }
        let (w, h) = self.viewport.get().dimensions();
        let value = match key {
            "stage" => {
                if self.attached(id) {
                    Object(self.stage)
                } else {
                    Null
                }
            }
            "root" => {
                if self.attached(id) {
                    Object(self.root)
                } else {
                    Null
                }
            }
            "parent" => self.parent(id).map_or(Null, Object),
            "stageWidth" if id == self.stage => Number(w.into()),
            "stageHeight" if id == self.stage => Number(h.into()),
            "frameRate" if id == self.stage => Number(self.rate()),
            "focus" if id == self.stage => self.focus().map_or(Null, Object),
            "name" => self.text(&self.visual(id, |n| n.name.clone()).ok_or(Fault::Target)?),
            "numChildren" => {
                Number(self.visual(id, |n| n.children.len()).unwrap_or_default() as f64)
            }
            "visible" => Flag(self.visual(id, |n| n.visible).unwrap_or_default()),
            "alpha" => Number(
                self.visual(id, |n| n.color.a_multiply.to_f64())
                    .unwrap_or_default(),
            ),
            "x" | "y" => {
                let (x, y) = self
                    .visual(id, |n| n.position(&self.art.fonts))
                    .ok_or(Fault::Target)?;
                Number(if key == "x" { x } else { y })
            }
            "scaleX" | "scaleY" | "rotation" => {
                let pose = self.visual(id, |n| n.pose).ok_or(Fault::Target)?;
                Number(match key {
                    "scaleX" => pose.scale().0,
                    "scaleY" => pose.scale().1,
                    _ => pose.degrees(),
                })
            }
            "width" | "height" => {
                let rect = self.in_space(id, self.parent(id));
                Number(if key == "width" {
                    rect.width
                } else {
                    rect.height
                })
            }
            "mouseX" | "mouseY" => {
                let (x, y) = self.pointer();
                let (x, y) = PointerPixel::at(x, y).local(self.world(id));
                Number(if key == "mouseX" { x } else { y })
            }
            "graphics" => self.bound_handle(id, "Graphics", Body::Graphics(id), "graphics")?,
            "transform" => self.bound_handle(id, "Transform", Body::Transform(id), "transform")?,
            "filters" => {
                let filters = self
                    .visual(id, |n| n.filters.clone())
                    .ok_or(Fault::Target)?;
                self.describe_filters(&filters)?
            }
            "mask" => self.visual(id, |n| n.mask).flatten().map_or(Null, Object),
            "scrollRect" => self
                .visual(id, |n| n.scroll)
                .flatten()
                .map_or(Null, |r| self.rectangle(r)),
            "blendMode" => self.text(
                &self
                    .visual(id, |n| n.blend)
                    .ok_or(Fault::Target)?
                    .to_string(),
            ),
            "enabled" if self.is_class(obj, "MovieClip") => Flag(true),
            "mouseEnabled" | "mouseChildren" | "tabChildren" => Flag(true),
            "tabEnabled" | "buttonMode" | "doubleClickEnabled" | "cacheAsBitmap"
            | "trackAsMenu" => Flag(false),
            "useHandCursor" => Flag(true),
            "tabIndex" => Number(-1.),
            "hitArea" | "dropTarget" | "scale9Grid" | "focusRect" => Null,
            "isPlaying" => {
                let Some((_, _, motion)) = self.clip(id) else {
                    return Ok(None);
                };
                Flag(motion == Motion::Play)
            }
            "currentFrame" | "totalFrames" | "currentLabels" | "currentFrameLabel"
            | "currentLabel" | "framesLoaded" => {
                let Some((symbol, frame, _)) = self.clip(id) else {
                    return Ok(None);
                };
                let sprite = symbol.and_then(|symbol| self.art.sprite(symbol).ok());
                match key {
                    "currentFrame" => Number((frame + 1) as f64),
                    "currentLabels" => {
                        let labels = sprite
                            .into_iter()
                            .flat_map(|s| &s.labels)
                            .map(|(i, name)| {
                                self.record(&[
                                    ("name", self.text(name)),
                                    ("frame", Number((i + 1) as f64)),
                                ])
                            })
                            .collect();
                        self.array(labels)
                    }
                    "currentLabel" | "currentFrameLabel" => sprite
                        .and_then(|s| {
                            s.labels.iter().rev().find(|(i, _)| {
                                if key == "currentLabel" {
                                    *i <= frame
                                } else {
                                    *i == frame
                                }
                            })
                        })
                        .map_or(Null, |(_, l)| self.text(l)),
                    _ => Number(sprite.map_or(1, art::Sprite::frames) as f64),
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    pub(in crate::ui) fn display_write(&self, id: Id, key: &str, value: V) -> Reply<bool> {
        if self.is_class(Object(id), "TextField") && self.field_write(id, key, value)? {
            return Ok(true);
        }
        match key {
            "name" => {
                let name = self.describe(value).to_string();
                self.update(id, |d| d.name = name)?;
            }
            "focus" if id == self.stage => {
                self.set_focus(value.id())?;
            }
            "visible" => {
                let visible = self.truth(value);
                self.update(id, |d| d.visible = visible)?;
            }
            "x" | "y" | "scaleX" | "scaleY" | "alpha" | "rotation" => {
                let n = self.number(value);
                if n.is_finite() {
                    self.update(id, |d| match key {
                        "x" => d.set_x(n, &self.art.fonts),
                        "y" => d.set_y(n, &self.art.fonts),
                        "scaleX" | "scaleY" => d.pose.rescale(key == "scaleX", n),
                        "alpha" => d.set_alpha(n),
                        _ => d.pose.rotate(n),
                    })?;
                }
            }
            "width" | "height" => {
                let n = self.number(value);
                if n.is_finite() {
                    self.resize_node(id, key == "width", n)?;
                }
            }
            "scrollRect" => {
                let rect = (!value.missing()).then(|| self.rect(value));
                self.update(id, |d| d.scroll = rect)?;
            }
            "mask" => {
                let next = value.id();
                let mut store = self.store.borrow_mut();
                if let Some(mask) = next
                    && (id == mask || store.visual(mask).is_none())
                {
                    return Err(Fault::Argument);
                }
                if let Some(old) = store.visual(id).and_then(|d| d.mask) {
                    store.visual_mut(old)?.masked = None;
                }
                if let Some(mask) = next {
                    if let Some(previous) = store.visual(mask).and_then(|d| d.masked) {
                        store.visual_mut(previous)?.mask = None;
                    }
                    store.visual_mut(mask)?.masked = Some(id);
                }
                store.visual_mut(id)?.mask = next;
            }
            "bitmapData" => {
                self.update(id, |_| ())?;
                return Ok(false);
            }
            "filters" => {
                let filters = self.filters(value)?;
                self.update(id, |d| d.filters = filters)?;
            }
            "blendMode" => {
                let blend = self
                    .describe(value)
                    .parse::<BlendMode>()
                    .map_err(|_| Fault::Argument)?;
                self.update(id, |d| d.blend = blend)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Makes a node this wide or high in its parent. A text changes its
    /// box, in its own scale; anything else its scale, and what has nothing
    /// in it stays.
    pub(super) fn resize_node(&self, id: Id, horizontal: bool, pixels: f64) -> Reply<()> {
        if self.visual(id, |d| matches!(d.visual, Visual::Text(_))) == Some(true) {
            return self.size_text(id, horizontal, pixels);
        }
        match self.bounds(id) {
            Some(local) => self.update(id, |d| d.pose.resize(horizontal, local, pixels)),
            None => Ok(()),
        }
    }

    fn transform_owner(&self, obj: V) -> Reply<Id> {
        match self
            .store
            .borrow()
            .node(obj.id().ok_or(Fault::Target)?)
            .body
        {
            Body::Transform(id) => Ok(id),
            _ => Err(Fault::Argument),
        }
    }

    pub(in crate::ui) fn transform_get(&self, obj: V, key: &str) -> Reply<Option<V>> {
        let id = self.transform_owner(obj)?;
        let value = match key {
            "matrix" => {
                self.matrix_value(self.visual(id, |d| d.pose.matrix()).ok_or(Fault::Target)?)
            }
            "concatenatedMatrix" => self.matrix_value(self.world(id)),
            "colorTransform" => {
                self.color_value(self.visual(id, |d| d.color).ok_or(Fault::Target)?)
            }
            "pixelBounds" => self.rectangle(self.in_space(id, Some(self.stage))),
            _ => return Ok(None),
        };
        Ok(Some(value))
    }

    pub(in crate::ui) fn transform_set(&self, obj: V, key: &str, value: V) -> Reply<bool> {
        let id = self.transform_owner(obj)?;
        match key {
            "matrix" => {
                let m = self.matrix(value);
                self.update(id, |d| d.pose = m.into())?;
            }
            "colorTransform" => {
                let c = self.color(value);
                self.update(id, |d| d.color = c)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(in crate::ui) fn display_method(&self, id: Id, method: Name, args: &[V]) -> Reply {
        let a = arg(args, 0);
        let b = arg(args, 1);
        let at = |value| self.int(value) as usize;
        let child = |value: V| value.id().ok_or(Fault::Argument);
        let index = |target| {
            self.children(id)
                .iter()
                .position(|&id| id == target)
                .ok_or(Fault::Argument)
        };
        match method {
            "getChildAt" => self
                .children(id)
                .get(at(a))
                .copied()
                .map(Object)
                .ok_or(Fault::Range),
            "getChildIndex" => Ok(Number(index(child(a)?)? as f64)),
            "getChildByName" => {
                let name = self.describe(a);
                Ok(self
                    .children(id)
                    .into_iter()
                    .find(|&child| {
                        self.visual(child, |d| d.name == name.as_ref())
                            .unwrap_or(false)
                    })
                    .map_or(Null, Object))
            }
            "contains" => {
                Ok(Flag(a.id().is_some_and(|node| {
                    node == id || self.ancestors(node).contains(&id)
                })))
            }
            "addChild" => self.attach(id, child(a)?, self.children(id).len()),
            "addChildAt" => self.attach(id, child(a)?, at(b)),
            "removeChild" => self.detach(id, child(a)?),
            "removeChildAt" => self.detach(id, *self.children(id).get(at(a)).ok_or(Fault::Range)?),
            "removeChildren" | "unloadAndStop" => {
                let children = self.children(id);
                let from = if method == "unloadAndStop" { 0 } else { at(a) };
                let last = if b.missing() {
                    children.len()
                } else {
                    at(b).saturating_add(1).min(children.len())
                };
                for &child in children.get(from..last).unwrap_or_default().iter().rev() {
                    self.detach(id, child)?;
                }
                Ok(Undefined)
            }
            "setChildIndex" => {
                let target = child(a)?;
                index(target)?;
                self.attach(id, target, at(b))?;
                Ok(Undefined)
            }
            "swapChildren" | "swapChildrenAt" => {
                let (i, j) = if method == "swapChildren" {
                    (index(child(a)?)?, index(child(b)?)?)
                } else {
                    (at(a), at(b))
                };
                if i.max(j) >= self.children(id).len() {
                    return Err(Fault::Range);
                }
                self.update(id, |d| d.children.swap(i, j))?;
                Ok(Undefined)
            }
            "getBounds" | "getRect" => Ok(self.rectangle(self.control_bounds(id, a.id()))),
            "localToGlobal" | "globalToLocal" => {
                let (x, y) = self.xy(a);
                let (x, y) = if method == "localToGlobal" {
                    project(self.world(id), x, y)
                } else {
                    self.local_point(id, x, y)
                };
                Ok(self.point(x, y))
            }
            "hitTestObject" => Ok(Flag(
                self.in_space(id, Some(self.stage))
                    .intersection(self.in_space(child(a)?, Some(self.stage)))
                    .is_some(),
            )),
            "hitTestPoint" => {
                let (x, y) = (self.number(a), self.number(b));
                if self.truth(arg(args, 2)) {
                    return Ok(Flag(self.coverage(id, x, y)));
                }
                let (x, y) = self.local_point(id, x, y);
                Ok(Flag(self.bounds(id).is_some_and(|r| r.contains(x, y))))
            }
            "getObjectsUnderPoint" => {
                let (x, y) = self.xy(a);
                Ok(self.array(self.objects_under(id, x, y)))
            }
            "startDrag" | "stopDrag" => self.set_drag(id, method, args),
            "invalidate" => {
                self.invalidation.set(Invalidation::Pending);
                Ok(Undefined)
            }
            _ => self.frame_method(id, method, args),
        }
    }
}
