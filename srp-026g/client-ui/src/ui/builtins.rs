//! Native classes used by the game panels. Their implementations live
//! beside the subsystem that owns the state (text, input, timers, drawing).
use super::*;
mod constants;
mod functions;

const DISPLAY: &[Name] = &[
    "getBounds",
    "getRect",
    "getChildAt",
    "getChildByName",
    "getChildIndex",
    "setChildIndex",
    "addChild",
    "addChildAt",
    "removeChild",
    "removeChildAt",
    "removeChildren",
    "contains",
    "swapChildren",
    "swapChildrenAt",
    "getObjectsUnderPoint",
    "localToGlobal",
    "globalToLocal",
    "hitTestObject",
    "hitTestPoint",
    "startDrag",
    "stopDrag",
    "invalidate",
    "unloadAndStop",
    "gotoAndPlay",
    "gotoAndStop",
    "stop",
    "play",
    "nextFrame",
    "prevFrame",
    "addFrameScript",
];
const TEXT: &[Name] = &[
    "setTextFormat",
    "getTextFormat",
    "setSelection",
    "appendText",
    "replaceText",
    "replaceSelectedText",
    "getCharBoundaries",
    "getCharIndexAtPoint",
    "getLineIndexAtPoint",
    "getLineIndexOfChar",
    "getLineLength",
    "getLineMetrics",
    "getLineOffset",
    "getLineText",
    "getParagraphLength",
    "getFirstCharInParagraph",
];
const DRAW: &[Name] = &[
    "beginBitmapFill",
    "beginFill",
    "beginGradientFill",
    "lineStyle",
    "lineTo",
    "moveTo",
    "curveTo",
    "drawCircle",
    "drawRect",
    "drawRoundRect",
    "drawEllipse",
    "endFill",
    "clear",
];
const LISTEN: &[Name] = &[
    "addEventListener",
    "removeEventListener",
    "dispatchEvent",
    "hasEventListener",
    "willTrigger",
];

impl View {
    pub(in crate::ui) fn row(&self, class: Name, fields: &[(&str, V)]) -> V {
        let mut store = self.store.borrow_mut();
        let mut node = Node::new(class, Body::Record);
        for &(name, value) in fields {
            node.fields.insert(store.intern(name), value);
        }
        store.add(node)
    }

    pub(in crate::ui) fn instantiate(&self, name: Name, args: &[V]) -> Reply {
        let class = self.library.native(name);
        if self.library.inherits(class, "DisplayObject") {
            return self.new_visual(name, args);
        }
        let body = match class {
            "Object" if name == "Object" && !arg(args, 0).missing() => return Ok(arg(args, 0)),
            "Array" | "Vector" => Body::Array(Vec::new()),
            "Dictionary" => Body::Dictionary {
                keys: if self.truth(arg(args, 0)) {
                    store::Keys::Weak
                } else {
                    store::Keys::Strong
                },
                entries: Default::default(),
            },
            "ByteArray" => Body::Bytes(Vec::new()),
            "BitmapData" => Body::Pixels(self.image(name, args)?),
            "String" => {
                return Ok(args
                    .first()
                    .map_or_else(|| self.text(""), |&v| self.string(v)));
            }
            "Number" | "int" | "uint" => {
                return Ok(Number(args.first().map_or(0., |&v| self.number(v))));
            }
            "Boolean" => return Ok(Flag(self.truth(arg(args, 0)))),
            _ if self.library.inherits(class, "Event") => Body::Event(events::Event::default()),
            _ => Body::Record,
        };
        let object = self.allocate(name, body);
        self.create(object, name, args)
    }

    fn fields(&self, object: V, args: &[V], fields: &[(&str, V)]) -> Reply<()> {
        for (i, &(name, default)) in fields.iter().enumerate() {
            let value = args.get(i).copied().unwrap_or(default);
            self.write_field(object, name, value)?;
        }
        Ok(())
    }

    pub(in crate::ui) fn init_native(&self, object: V, class: Name, args: &[V]) -> Reply {
        let first = arg(args, 0);
        let zero = Number(0.);
        let one = Number(1.);
        let no = Flag(false);
        match class {
            "Array" | "Vector" => {
                if let [Number(size)] = args {
                    if *size < 0. || size.fract() != 0. {
                        return Err(Fault::Range);
                    }
                    self.resize_array(object, *size as usize)?;
                } else if class == "Vector" {
                    self.resize_array(object, self.int(first).max(0) as usize)?;
                } else {
                    self.edit_array(object, |v| v.extend_from_slice(args))?;
                }
            }
            "EventDispatcher" if !first.missing() => {
                self.write_field(object, "$dispatcher", first)?;
            }
            "Point" => self.fields(object, args, &[("x", zero), ("y", zero)])?,
            "Rectangle" => self.fields(
                object,
                args,
                &[("x", zero), ("y", zero), ("width", zero), ("height", zero)],
            )?,
            "Matrix" => self.fields(
                object,
                args,
                &[
                    ("a", one),
                    ("b", zero),
                    ("c", zero),
                    ("d", one),
                    ("tx", zero),
                    ("ty", zero),
                ],
            )?,
            "ColorTransform" => self.fields(
                object,
                args,
                &[
                    ("redMultiplier", one),
                    ("greenMultiplier", one),
                    ("blueMultiplier", one),
                    ("alphaMultiplier", one),
                    ("redOffset", zero),
                    ("greenOffset", zero),
                    ("blueOffset", zero),
                    ("alphaOffset", zero),
                ],
            )?,
            "TextFormat" => self.fields(
                object,
                args,
                &[
                    ("font", Null),
                    ("size", Null),
                    ("color", Null),
                    ("bold", Null),
                    ("italic", Null),
                    ("underline", Null),
                    ("url", Null),
                    ("target", Null),
                    ("align", Null),
                    ("leftMargin", Null),
                    ("rightMargin", Null),
                    ("indent", Null),
                    ("leading", Null),
                    ("letterSpacing", Null),
                    ("kerning", Null),
                ],
            )?,
            "Bitmap" => {
                // A Bitmap subclass can be a named sheet in the archive.
                // Its constructor forwards a null default through BitmapAsset.
                // Keep the link until the control actually requests pixels.
                let pixels = if first.missing()
                    && let Some(symbol) = self.symbol_for(self.class_of(object))
                {
                    self.linked_image(symbol)?
                } else {
                    args.first().copied().unwrap_or(Null)
                };
                self.write_field(object, "bitmapData", pixels)?;
                self.fields(
                    object,
                    args.get(1..).unwrap_or_default(),
                    &[("pixelSnapping", self.text("auto")), ("smoothing", no)],
                )?;
            }
            "Timer" => self.fields(
                object,
                args,
                &[
                    ("delay", one),
                    ("repeatCount", zero),
                    ("currentCount", zero),
                ],
            )?,
            "Date" => {
                let ms = args.first().map_or_else(
                    || chrono::Local::now().timestamp_millis() as f64,
                    |&v| self.number(v),
                );
                self.write_field(object, "time", Number(ms))?;
            }
            "ColorMatrixFilter" => self.fields(object, args, &[("matrix", Null)])?,
            "BlurFilter" => self.fields(
                object,
                args,
                &[
                    ("blurX", Number(4.)),
                    ("blurY", Number(4.)),
                    ("quality", one),
                ],
            )?,
            "GlowFilter" => self.fields(
                object,
                args,
                &[
                    ("color", Number(16711680.)),
                    ("alpha", one),
                    ("blurX", Number(6.)),
                    ("blurY", Number(6.)),
                    ("strength", Number(2.)),
                    ("quality", one),
                    ("inner", no),
                    ("knockout", no),
                ],
            )?,
            "DropShadowFilter" => self.fields(
                object,
                args,
                &[
                    ("distance", Number(4.)),
                    ("angle", Number(45.)),
                    ("color", zero),
                    ("alpha", one),
                    ("blurX", Number(4.)),
                    ("blurY", Number(4.)),
                    ("strength", one),
                    ("quality", one),
                    ("inner", no),
                    ("knockout", no),
                    ("hideObject", no),
                ],
            )?,
            _ if self.library.inherits(class, "Event") => {
                let bubbles = Flag(matches!(
                    class,
                    "MouseEvent" | "FocusEvent" | "KeyboardEvent" | "TextEvent"
                ));
                self.fields(
                    object,
                    args,
                    &[
                        ("type", self.text("")),
                        ("bubbles", bubbles),
                        ("cancelable", no),
                    ],
                )?;
                self.write_field(object, "eventPhase", Number(2.))?;
                self.write_field(object, "target", Null)?;
                self.write_field(object, "currentTarget", Null)?;
                let rest = args.get(3..).unwrap_or_default();
                match class {
                    "MouseEvent" => self.fields(
                        object,
                        rest,
                        &[
                            ("localX", zero),
                            ("localY", zero),
                            ("relatedObject", Null),
                            ("ctrlKey", no),
                            ("altKey", no),
                            ("shiftKey", no),
                            ("buttonDown", no),
                            ("delta", zero),
                        ],
                    )?,
                    "KeyboardEvent" => self.fields(
                        object,
                        rest,
                        &[
                            ("charCode", zero),
                            ("keyCode", zero),
                            ("keyLocation", zero),
                            ("ctrlKey", no),
                            ("altKey", no),
                            ("shiftKey", no),
                        ],
                    )?,
                    "FocusEvent" => self.fields(
                        object,
                        rest,
                        &[("relatedObject", Null), ("shiftKey", no), ("keyCode", zero)],
                    )?,
                    "TextEvent" => self.fields(object, rest, &[("text", self.text(""))])?,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(object)
    }

    pub(in crate::ui) fn native_method(&self, scope: Scope, key: &str) -> Option<Name> {
        let class = self.library.native(scope.name());
        let methods: &[Name] = match scope {
            Scope::Shared(_) => match class {
                "ExternalInterface" => &["call"],
                "String" => &["fromCharCode"],
                "Math" => &[
                    "abs", "atan2", "ceil", "cos", "floor", "max", "min", "pow", "random", "round",
                    "sin", "sqrt", "tan",
                ],
                "Font" => &["enumerateFonts"],
                _ => &[],
            },
            Scope::Instance(_) => match class {
                "String" => &[
                    "charAt",
                    "charCodeAt",
                    "concat",
                    "indexOf",
                    "lastIndexOf",
                    "match",
                    "replace",
                    "search",
                    "slice",
                    "split",
                    "substr",
                    "substring",
                    "toLowerCase",
                    "toUpperCase",
                ],
                "Number" | "int" | "uint" => &["toFixed", "toPrecision"],
                "Array" | "Vector" => &[
                    "push",
                    "pop",
                    "shift",
                    "unshift",
                    "slice",
                    "splice",
                    "reverse",
                    "join",
                    "sort",
                    "sortOn",
                    "concat",
                    "indexOf",
                    "lastIndexOf",
                    "every",
                    "some",
                    "filter",
                    "forEach",
                    "map",
                ],
                "RegExp" => &["test"],
                "Function" => &["call", "apply"],
                "ApplicationDomain" => &["getDefinition", "hasDefinition"],
                "Date" => &[
                    "getTime",
                    "getHours",
                    "getMinutes",
                    "getSeconds",
                    "getMilliseconds",
                ],
                "Timer" => &["start", "stop", "reset"],
                "ByteArray" => &["writeUTFBytes", "writeByte"],
                "Point" => &["add", "subtract", "equals", "clone"],
                "Rectangle" => &[
                    "clone",
                    "contains",
                    "containsPoint",
                    "containsRect",
                    "intersects",
                    "intersection",
                    "isEmpty",
                    "union",
                    "inflate",
                    "offset",
                    "setEmpty",
                ],
                "Matrix" => &[
                    "clone",
                    "identity",
                    "invert",
                    "scale",
                    "rotate",
                    "translate",
                    "concat",
                    "createGradientBox",
                    "createBox",
                    "transformPoint",
                ],
                "StyleSheet" => &["setStyle", "getStyle", "clear"],
                "Graphics" => DRAW,
                "BitmapData" => &[
                    "clone",
                    "dispose",
                    "getColorBoundsRect",
                    "getPixel",
                    "getPixel32",
                    "setPixel",
                    "setPixel32",
                    "lock",
                    "unlock",
                    "draw",
                    "fillRect",
                    "copyPixels",
                    "applyFilter",
                ],
                "TextField" if TEXT.contains(&key) => TEXT,
                _ if self.library.inherits(class, "Event") => &[
                    "clone",
                    "formatToString",
                    "preventDefault",
                    "isDefaultPrevented",
                    "stopPropagation",
                    "stopImmediatePropagation",
                    "updateAfterEvent",
                ],
                _ if self.library.inherits(class, "DisplayObject") => DISPLAY,
                _ => &[],
            },
        };
        if let Some(method) = methods.iter().find(|&&s| s == key) {
            return Some(*method);
        }
        if matches!(scope, Scope::Instance(_))
            && LISTEN.contains(&key)
            && self.library.inherits(class, "IEventDispatcher")
        {
            return LISTEN.iter().copied().find(|&s| s == key);
        }
        [
            "toString",
            "hasOwnProperty",
            "setPropertyIsEnumerable",
            "valueOf",
        ]
        .into_iter()
        .find(|&s| s == key)
    }

    // A caller may reuse a format object for several classes. Both reads
    // and writes are snapshots, so editing one never alters another.
    fn copy_style(&self, style: V) -> V {
        let mut node = Node::new("Object", Body::Record);
        if let Some(id) = style.id() {
            node.fields.clone_from(&self.store.borrow().node(id).fields);
        }
        self.store.borrow_mut().add(node)
    }

    pub(in crate::ui) fn read_native(
        &self,
        target: V,
        scope: Scope,
        key: &str,
    ) -> Reply<Option<V>> {
        let class = self.library.native(scope.name());
        if key == "constructor" {
            return self.class(scope.class()).map(Some);
        }
        if let Scope::Shared(_) = scope {
            return Ok(None);
        }
        let result = match (class, key) {
            // Device events already carry the sampled coordinates. A
            // control forwarding a press (e.g. the presets popup) supplies
            // only the local point, even when a parent handles the event.
            ("MouseEvent", "stageX" | "stageY") => {
                let world = self
                    .field(target, "target")
                    .and_then(V::id)
                    .filter(|id| self.store.borrow().visual(*id).is_some())
                    .map(|id| self.world(id));
                let local = |name| self.number(self.field(target, name).unwrap_or_default());
                let (x, y) = geometry::stage_position(world, local("localX"), local("localY"));
                Some(Number(if key == "stageX" { x } else { y }))
            }
            ("String", "length") => Some(Number(strings::len(&self.describe(target)) as f64)),
            ("String", _) if let Ok(i) = key.parse::<usize>() => {
                let text = self.describe(target);
                Some(if i < strings::len(&text) {
                    self.text(&strings::range(&text, i, i + 1))
                } else {
                    Undefined
                })
            }
            ("Array" | "Vector", "length") => {
                Some(self.edit_array(target, |items| Number(items.len() as f64))?)
            }
            ("Array" | "Vector", _) if let Ok(i) = key.parse::<usize>() => {
                Some(self.edit_array(target, |items| items.get(i).copied().unwrap_or_default())?)
            }
            ("ByteArray", "length") => {
                let store = self.store.borrow();
                let Body::Bytes(bytes) = &store.node(target.id().ok_or(Fault::Target)?).body else {
                    return Err(Fault::Argument);
                };
                Some(Number(bytes.len() as f64))
            }
            ("StyleSheet", "styleNames") => Some(self.array(self.enumerate(target)?)),
            ("Date", _) => self.date(target, key),
            ("Timer", "running") => Some(Flag(self.running(target.id().ok_or(Fault::Target)?))),
            ("Point" | "Rectangle" | "ColorTransform", _) => self.geometry_read(target, class, key),
            ("BitmapData", _) => self.read_image(target, key)?,
            ("Transform", _) => self.transform_get(target, key)?,
            _ if self.library.inherits(class, "DisplayObject") => {
                self.display_read(target.id().ok_or(Fault::Target)?, key)?
            }
            _ => None,
        };
        Ok(result)
    }

    pub(in crate::ui) fn write_native(
        &self,
        id: Id,
        scope: Scope,
        key: &str,
        value: V,
    ) -> Reply<bool> {
        if let Scope::Shared(_) = scope {
            return Ok(false);
        }
        let class = self.library.native(scope.name());
        match (class, key) {
            ("Array" | "Vector", "length") => {
                self.resize_array(Object(id), self.int(value) as u32 as usize)?
            }
            ("Array" | "Vector", _)
                if let Ok(i) = key.parse::<u32>()
                    && i < u32::MAX =>
            {
                self.assign(Object(id), Number(i.into()), value)?;
            }
            ("ByteArray", "length") => {
                let len = self.int(value) as u32 as usize;
                if len > MAX_STRING {
                    return Err(Fault::Limit);
                }
                if let Body::Bytes(bytes) = &mut self.store.borrow_mut().node_mut(id).body {
                    bytes.resize(len, 0);
                }
            }
            ("Point" | "Rectangle" | "ColorTransform", _) => {
                return self.geometry_write(Object(id), class, key, value);
            }
            ("Transform", _) => return self.transform_set(Object(id), key, value),
            ("Timer", "delay") if self.running(id) => {
                self.timer_method(Object(id), "stop")?;
                self.write_field(Object(id), key, value)?;
                self.timer_method(Object(id), "start")?;
            }
            _ if self.library.inherits(class, "DisplayObject") => {
                return self.display_write(id, key, value);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(in crate::ui) fn send_native(
        &self,
        object: V,
        scope: Scope,
        method: Name,
        args: &[V],
    ) -> Reply {
        let class = self.library.native(scope.name());
        let a = arg(args, 0);
        match method {
            "hasOwnProperty" => return Ok(Flag(self.contains(object, a))),
            "setPropertyIsEnumerable" => return Ok(Undefined),
            "valueOf" => return Ok(object),
            "toString" if class != "Number" => return Ok(self.string(object)),
            _ => {}
        }
        if let Scope::Shared(_) = scope {
            return self.static_method(class, method, args);
        }
        if LISTEN.contains(&method) {
            return self.listen_method(object, method, args);
        }
        match class {
            "String" => self.string_method(object, method, args),
            "Number" | "int" | "uint" => self.format_number(self.number(object), method, a),
            "Array" | "Vector" => self.array_method(object, method, args),
            "Timer" => self.timer_method(object, method),
            "Function" => {
                if method == "apply" {
                    self.call(object, &self.items(arg(args, 1)).unwrap_or_default())
                } else {
                    self.call(object, args.get(1..).unwrap_or_default())
                }
            }
            "RegExp" => {
                let text = self.describe(a);
                let store = self.store.borrow();
                let Body::Pattern(re, _) = &store.node(object.id().ok_or(Fault::Target)?).body
                else {
                    return Err(Fault::Argument);
                };
                Ok(Flag(re.is_match(&text)))
            }
            "ApplicationDomain" => {
                let name = self.describe(a);
                if method == "getDefinition" {
                    self.class_for(&name)
                } else {
                    Ok(Flag(
                        self.library.name(&name.replace("::", ".")).is_some()
                            || data::name(&name).is_some(),
                    ))
                }
            }
            "Date" => self.date(object, method).ok_or(Fault::Argument),
            "ByteArray" => {
                let text = self.describe(a);
                let byte = self.int(a) as u8;
                let mut store = self.store.borrow_mut();
                let Body::Bytes(bytes) =
                    &mut store.node_mut(object.id().ok_or(Fault::Target)?).body
                else {
                    return Err(Fault::Argument);
                };
                if method == "writeByte" {
                    bytes.push(byte);
                } else {
                    bytes.extend_from_slice(text.as_bytes());
                }
                Ok(Undefined)
            }
            "Point" | "Rectangle" | "Matrix" => self.geometry_method(object, class, method, args),
            "StyleSheet" => match method {
                "setStyle" => {
                    let style = arg(args, 1);
                    let name = self.describe(a).to_lowercase();
                    if style.missing() {
                        self.delete(object, self.text(&name))?;
                    } else {
                        self.write_field(object, &name, self.copy_style(style))?;
                    }
                    Ok(Undefined)
                }
                "getStyle" => Ok(self.copy_style(
                    self.field(object, &self.describe(a).to_lowercase())
                        .unwrap_or_default(),
                )),
                "clear" => {
                    self.store
                        .borrow_mut()
                        .node_mut(object.id().ok_or(Fault::Target)?)
                        .fields
                        .clear();
                    Ok(Undefined)
                }
                _ => Err(Fault::UnknownMethod),
            },
            "Graphics" => self.graphics_method(object, method, args),
            "BitmapData" => self.image_method(object, method, args),
            "TextField" if TEXT.contains(&method) => {
                self.text_method(object.id().ok_or(Fault::Target)?, method, args)
            }
            _ if self.library.inherits(class, "Event") => self.event_method(object, method, args),
            _ if self.library.inherits(class, "DisplayObject") => {
                self.display_method(object.id().ok_or(Fault::Target)?, method, args)
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}
