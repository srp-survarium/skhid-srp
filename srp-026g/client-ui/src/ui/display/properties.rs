//! Public display-object properties. Changes to scale, text, masking and
//! child order invalidate the same bounds used for hit testing and paint.
use super::*;
use swf::{Fixed8, Twips};

fn axes(m: Matrix) -> (f64, f64, f64) {
    let x = m.a.hypot(m.b);
    let y = m.c.hypot(m.d).copysign(m.determinant());
    (x.into(), y.into(), m.b.atan2(m.a).into())
}

fn resize(m: &mut Matrix, horizontal: bool, value: f64) {
    let (x, y, angle) = axes(*m);
    if horizontal {
        if x == 0. {
            m.a = (angle.cos() * value) as f32;
            m.b = (angle.sin() * value) as f32;
        } else {
            m.a *= (value / x) as f32;
            m.b *= (value / x) as f32;
        }
    } else if y == 0. {
        m.c = (-angle.sin() * value) as f32;
        m.d = (angle.cos() * value) as f32;
    } else {
        m.c *= (value / y) as f32;
        m.d *= (value / y) as f32;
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
            "x" | "y" | "scaleX" | "scaleY" | "rotation" => {
                let m = self.visual(id, |n| n.matrix).ok_or(Fault::Target)?;
                Number(match key {
                    "x" => m.tx.to_pixels(),
                    "y" => m.ty.to_pixels(),
                    "scaleX" => axes(m).0,
                    "scaleY" => axes(m).1,
                    _ => axes(m).2.to_degrees(),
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
                let (x, y) = self.local_point(id, x, y);
                Number(if key == "mouseX" { x } else { y })
            }
            "graphics" => self.bound_handle(id, "Graphics", Body::Graphics(id), "graphics")?,
            "transform" => self.bound_handle(id, "Transform", Body::Transform(id), "transform")?,
            "filters" => self.list(&[]),
            "mask" => self.visual(id, |n| n.mask).flatten().map_or(Null, Object),
            "scrollRect" => self
                .visual(id, |n| n.scroll)
                .flatten()
                .map_or(Null, |r| self.rectangle(r)),
            "blendMode" => self.text("normal"),
            "enabled" if self.is_class(obj, "MovieClip") => Flag(true),
            "mouseEnabled" | "mouseChildren" | "tabChildren" => Flag(true),
            "tabEnabled" | "buttonMode" | "doubleClickEnabled" | "cacheAsBitmap"
            | "trackAsMenu" => Flag(false),
            "useHandCursor" => Flag(true),
            "tabIndex" => Number(-1.),
            "hitArea" | "dropTarget" | "scale9Grid" | "focusRect" => Null,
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
                        "x" => d.matrix.tx = Twips::from_pixels(n),
                        "y" => d.matrix.ty = Twips::from_pixels(n),
                        "scaleX" | "scaleY" => resize(&mut d.matrix, key == "scaleX", n),
                        "alpha" => d.color.a_multiply = Fixed8::from_f64(n.clamp(0., 1.)),
                        _ => {
                            let (sx, sy, _) = axes(d.matrix);
                            let (sin, cos) = n.to_radians().sin_cos();
                            d.matrix.a = (cos * sx) as f32;
                            d.matrix.b = (sin * sx) as f32;
                            d.matrix.c = (-sin * sy) as f32;
                            d.matrix.d = (cos * sy) as f32;
                        }
                    })?;
                }
            }
            "width" | "height" => {
                let n = self.number(value);
                if n.is_finite()
                    && let Some(local) = self.bounds(id)
                {
                    self.update(id, |d| {
                        let horizontal = key == "width";
                        let extent = if horizontal {
                            local.width
                        } else {
                            local.height
                        };
                        if extent > 0. {
                            resize(&mut d.matrix, horizontal, n / extent);
                        }
                    })?;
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
                return Ok(false);
            }
            "blendMode" => {
                let blend = match self.describe(value).as_ref() {
                    "multiply" => BlendMode::Multiply,
                    "screen" => BlendMode::Screen,
                    "add" => BlendMode::Add,
                    "subtract" => BlendMode::Subtract,
                    "overlay" => BlendMode::Overlay,
                    "erase" => BlendMode::Erase,
                    "lighten" => BlendMode::Lighten,
                    "darken" => BlendMode::Darken,
                    "alpha" => BlendMode::Alpha,
                    "layer" => BlendMode::Layer,
                    _ => BlendMode::Normal,
                };
                self.update(id, |d| d.blend = blend)?;
                return Ok(false);
            }
            _ => return Ok(false),
        }
        Ok(true)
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
            "matrix" => self.matrix_value(self.visual(id, |d| d.matrix).ok_or(Fault::Target)?),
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
                self.update(id, |d| d.matrix = m)?;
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
            "getBounds" | "getRect" => Ok(self.rectangle(self.in_space(id, a.id()))),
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
