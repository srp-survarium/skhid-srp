//! Resolve authored names once for a screen. Placement, input, and nested
//! game calls all use this same dispatch table.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Read {
    Field(Kind),
    Method(Handler),
    Getter(Handler),
}

#[derive(Clone, Copy)]
pub(super) enum Write {
    Field(Kind),
    Setter(Handler),
}

#[derive(Default, Clone, Copy)]
struct Property {
    read: Option<Read>,
    write: Option<Write>,
}

#[derive(Default)]
struct Members(FxHashMap<Name, Property>);

impl Members {
    fn new(members: &[Member]) -> Self {
        let mut table = Self::default();
        for member in members {
            match *member {
                Member::Field(key, kind) => {
                    table.0.insert(
                        key,
                        Property {
                            read: Some(Read::Field(kind)),
                            write: Some(Write::Field(kind)),
                        },
                    );
                }
                Member::Read(key, get) => {
                    table.0.entry(key).or_default().read = Some(Read::Getter(get))
                }
                Member::Write(key, set) => {
                    table.0.entry(key).or_default().write = Some(Write::Setter(set))
                }
                Member::Method(key, call) => {
                    table.0.entry(key).or_default().read = Some(Read::Method(call))
                }
            }
        }
        table
    }
}

struct Definition {
    panel: &'static Panel,
    instance: Members,
    shared: Members,
}

pub(super) struct Library(FxHashMap<Name, Definition>);

/// A class object owns static storage. Its instances share just the
/// declarations, so changing a field cannot change another view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Scope {
    Instance(Name),
    Shared(Name),
}

impl Scope {
    pub fn name(self) -> Name {
        match self {
            Self::Instance(name) | Self::Shared(name) => name,
        }
    }

    pub fn class(self) -> Name {
        match self {
            Self::Instance(name) => name,
            Self::Shared(_) => "Class",
        }
    }
}

impl Library {
    pub fn new(movie: Movie) -> Self {
        let panels = match movie {
            Movie::Cursor => ui_panels::CURSOR,
            Movie::Hud => ui_panels::HUD,
            Movie::LobbyMenu => ui_panels::LOBBY_MENU,
            Movie::LoginMenu => ui_panels::LOGIN_MENU,
            Movie::MainMenu => ui_panels::MAIN_MENU,
            Movie::DebugAnimations => ui_panels::DEBUG_ANIMATIONS,
            Movie::PlayerIcons => ui_panels::PLAYER_ICONS,
            Movie::ReplayPlayer => ui_panels::REPLAY_PLAYER,
        };
        Self(
            panels
                .iter()
                .chain(ui_panels::SHARED)
                .map(|panel| {
                    (
                        panel.name,
                        Definition {
                            panel,
                            instance: Members::new(panel.instance),
                            shared: Members::new(panel.shared),
                        },
                    )
                })
                .collect(),
        )
    }

    pub fn panel(&self, name: &str) -> Option<&'static Panel> {
        self.0.get(name).map(|d| d.panel)
    }

    pub fn name(&self, name: &str) -> Option<Name> {
        self.panel(name)
            .map(|p| p.name)
            .or_else(|| NATIVE.iter().copied().find(|&s| s == name))
    }

    pub fn native(&self, mut class: Name) -> Name {
        while let Some(panel) = self.panel(class) {
            class = panel.base;
        }
        class
    }

    pub fn inherits(&self, mut class: Name, requested: Name) -> bool {
        loop {
            if class == requested || requested == "Object" {
                return true;
            }
            if let Some(panel) = self.panel(class) {
                if panel
                    .interfaces
                    .iter()
                    .any(|&i| self.inherits(i, requested))
                {
                    return true;
                }
                class = panel.base;
                continue;
            }
            class = match class {
                "MovieClip" | "Loader" | "Stage" => "Sprite",
                "Sprite" => "DisplayObjectContainer",
                "DisplayObjectContainer" | "TextField" | "SimpleButton" => "InteractiveObject",
                "InteractiveObject" | "Shape" | "Bitmap" | "StaticText" => "DisplayObject",
                "DisplayObject" | "Timer" | "LoaderInfo" | "StyleSheet" => "EventDispatcher",
                "EventDispatcher" => "IEventDispatcher",
                "MouseEvent" | "KeyboardEvent" | "FocusEvent" | "TextEvent" | "TimerEvent" => {
                    "Event"
                }
                "int" | "uint" => "Number",
                _ => return false,
            };
        }
    }

    fn lookup<T>(
        &self,
        scope: Scope,
        key: &str,
        get: impl Fn(&Property) -> Option<T>,
    ) -> Option<(Name, T)> {
        let mut name = scope.name();
        while let Some(d) = self.0.get(name) {
            let table = match scope {
                Scope::Instance(_) => &d.instance,
                Scope::Shared(_) => &d.shared,
            };
            if let Some((&name, property)) = table.0.get_key_value(key)
                && let Some(result) = get(property)
            {
                return Some((name, result));
            }
            if matches!(scope, Scope::Shared(_)) {
                break;
            }
            name = d.panel.base;
        }
        None
    }

    pub fn read(&self, scope: Scope, key: &str) -> Option<(Name, Read)> {
        self.lookup(scope, key, |property| property.read)
    }

    pub fn write(&self, scope: Scope, key: &str) -> Option<Write> {
        self.lookup(scope, key, |property| property.write)
            .map(|(_, write)| write)
    }
}

const NATIVE: &[Name] = &[
    "Object",
    "Class",
    "Boolean",
    "String",
    "Number",
    "int",
    "uint",
    "Function",
    "Array",
    "Vector",
    "Dictionary",
    "Error",
    "TypeError",
    "ArgumentError",
    "RangeError",
    "ReferenceError",
    "SecurityError",
    "RegExp",
    "Date",
    "Math",
    "ByteArray",
    "EventDispatcher",
    "IEventDispatcher",
    "EventPhase",
    "Event",
    "TextEvent",
    "TimerEvent",
    "MouseEvent",
    "KeyboardEvent",
    "FocusEvent",
    "Timer",
    "Keyboard",
    "Shape",
    "Stage",
    "Sprite",
    "InteractiveObject",
    "DisplayObject",
    "DisplayObjectContainer",
    "MovieClip",
    "SimpleButton",
    "Bitmap",
    "BitmapData",
    "ColorTransform",
    "Transform",
    "Matrix",
    "Point",
    "Rectangle",
    "Graphics",
    "ColorMatrixFilter",
    "DropShadowFilter",
    "GlowFilter",
    "BlurFilter",
    "BlendMode",
    "PixelSnapping",
    "GradientType",
    "StageScaleMode",
    "StageAlign",
    "ApplicationDomain",
    "ExternalInterface",
    "Loader",
    "LoaderInfo",
    "Font",
    "StaticText",
    "TextField",
    "TextFieldAutoSize",
    "TextFieldType",
    "TextFormat",
    "TextFormatAlign",
    "StyleSheet",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_authored_inheritance_chains_terminate_in_native_types() {
        for movie in Movie::ALL {
            let lib = Library::new(movie);
            for &class in lib.0.keys() {
                let mut name = class;
                let mut seen = std::collections::BTreeSet::new();
                while let Some(panel) = lib.panel(name) {
                    assert!(seen.insert(name), "{movie:?} {class} {name}");
                    name = panel.base;
                }
                assert!(NATIVE.contains(&name), "{movie:?} {class} {name}");
            }
        }
    }
}
