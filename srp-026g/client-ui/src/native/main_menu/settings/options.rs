//! Our settings as the player has them. The game hears of a change only on
//! Apply, but for the microphone, which is used from the pick on.
#![forbid(unsafe_code)]
use super::super::{
    call::Call,
    ours::{
        Answer, Device, FrameLimit, Hdr, HitMarkers, Languages, List, Listed, Microphones, Name,
        Occlusion, Overlay, RenderScale, Slid, Slider, Switch, Switched, ToneMapping, Value,
    },
    scale::{Closed, Scale, Steps},
    stock::Tab,
};
use super::draft::Draft;
use ui_model::{Fault, Reply};

pub struct Toggle {
    pub caption: String,
    pub value: Draft<bool>,
    running: Option<bool>,
}

pub struct Menu<T> {
    pub caption: String,
    pub choices: Vec<String>,
    pub value: Draft<T>,
    running: Option<T>,
}

pub struct Slide {
    pub caption: String,
    pub value: Draft<Steps>,
    pub scale: Scale,
    pub default: Steps,
    pub tip: Option<String>,
}

/// The vertical sensitivity of its own. It has no change while the lock is
/// on: what the slider shows then is the other one's.
pub struct Vertical {
    pub caption: String,
    value: Draft<Steps>,
}

pub struct Language {
    pub caption: String,
    pub names: Vec<(String, String)>,
    pub value: Draft<String>,
    running: String,
}

pub struct Microphone {
    pub caption: String,
    pub devices: Vec<(Device, String)>,
    pub value: Draft<Device>,
}

/// Apply's order on each page. A lock is written before the value it frees.
pub fn on_page(tab: Tab) -> &'static [Name] {
    const fn switch(switch: Switch) -> Name {
        Name::Switch(switch)
    }
    const GAMEPLAY: &[Name] = &[
        switch(Switch::HideScores),
        switch(Switch::MapNames),
        switch(Switch::MinimapNames),
        switch(Switch::TankAutostart),
        Name::Slider(Slider::WorldFov),
        WEAPON_VIEW[0],
        WEAPON_VIEW[1],
        WEAPON_VIEW[2],
        WEAPON_VIEW[3],
        WEAPON_VIEW[4],
        Name::Language,
        Name::List(List::HitMarkers),
        switch(Switch::HideCrosshair),
    ];
    const CONTROLS: &[Name] = &[
        switch(Switch::LockVertical),
        Name::Vertical,
        Name::Slider(Slider::HoldTime),
        Name::Slider(Slider::AimSensitivity),
        Name::Slider(Slider::ScopeSensitivity),
        Name::Slider(Slider::Acceleration),
        Name::Slider(Slider::AccelerationStart),
        Name::Slider(Slider::AccelerationLimit),
    ];
    const GRAPHICS: &[Name] = &[
        switch(Switch::PerformanceReadout),
        Name::List(List::Overlay),
        switch(Switch::TearFree),
        switch(Switch::DedicatedGpu),
        switch(Switch::SunContact),
        switch(Switch::SpecularAa),
        switch(Switch::WideBloom),
        switch(Switch::SmoothReflections),
        Name::List(List::ToneMapping),
        Name::List(List::Hdr),
        Name::List(List::FrameLimit),
        Name::List(List::RenderScale),
        Name::List(List::Occlusion),
        switch(Switch::Borderless),
        switch(Switch::LowLatency),
        switch(Switch::Vulkan),
    ];
    match tab {
        Tab::Gameplay => GAMEPLAY,
        Tab::Controls => CONTROLS,
        Tab::Graphics => GRAPHICS,
        Tab::Sound => &[Name::Microphone],
    }
}

/// The settings of the Weapon view window, which has an Apply of its own.
pub const WEAPON_VIEW: &[Name] = &[
    Name::Switch(Switch::WeaponAtWorldFov),
    Name::Slider(Slider::WeaponHip),
    Name::Slider(Slider::WeaponAimed),
    Name::Slider(Slider::WeaponScope),
    Name::Slider(Slider::SightDistance),
];

/// A saved value told for the first time, or again.
fn told<T: Clone + PartialEq>(known: Option<Draft<T>>, saved: T) -> Draft<T> {
    match known {
        Some(mut value) => {
            value.told(saved);
            value
        }
        None => Draft::new(saved),
    }
}

impl<T: Closed> Menu<T> {
    fn answer(slot: &mut Option<Self>, listed: Listed<T>) {
        *slot = Some(Self {
            caption: listed.caption,
            choices: listed.choices,
            value: told(slot.take().map(|menu| menu.value), listed.saved),
            running: listed.running,
        });
    }
}

/// What every setting can be asked, whatever its values are.
pub trait Waiting {
    fn changed(&self) -> bool;
    fn cancel(&mut self);
    /// Whether the saved value is one that only the next start runs.
    fn restart(&self) -> bool {
        false
    }
}

impl Waiting for Toggle {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
    fn restart(&self) -> bool {
        self.running.is_some_and(|on| on != *self.value.saved())
    }
}

impl<T: Closed> Waiting for Menu<T> {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
    fn restart(&self) -> bool {
        self.running
            .is_some_and(|choice| choice != *self.value.saved())
    }
}

impl Waiting for Slide {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
}

impl Waiting for Vertical {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
}

impl Waiting for Language {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
    fn restart(&self) -> bool {
        self.running != *self.value.saved()
    }
}

impl Waiting for Microphone {
    fn changed(&self) -> bool {
        self.value.changed()
    }
    fn cancel(&mut self) {
        self.value.cancel();
    }
}

/// Each is `None` until the game has answered for it.
pub struct Options {
    switches: [Option<Toggle>; Switch::ALL.len()],
    sliders: [Option<Slide>; Slider::ALL.len()],
    pub hit_markers: Option<Menu<HitMarkers>>,
    pub occlusion: Option<Menu<Occlusion>>,
    pub frame_limit: Option<Menu<FrameLimit>>,
    pub render_scale: Option<Menu<RenderScale>>,
    pub overlay: Option<Menu<Overlay>>,
    pub tone_mapping: Option<Menu<ToneMapping>>,
    /// Gone again on a monitor without HDR.
    pub hdr: Option<Menu<Hdr>>,
    pub vertical: Option<Vertical>,
    pub language: Option<Language>,
    pub microphone: Option<Microphone>,
}

impl Options {
    pub fn new() -> Self {
        Self {
            switches: std::array::from_fn(|_| None),
            sliders: std::array::from_fn(|_| None),
            hit_markers: None,
            occlusion: None,
            frame_limit: None,
            render_scale: None,
            overlay: None,
            tone_mapping: None,
            hdr: None,
            vertical: None,
            language: None,
            microphone: None,
        }
    }

    pub fn switch(&self, switch: Switch) -> Option<&Toggle> {
        self.switches[switch as usize].as_ref()
    }

    pub fn on(&self, switch: Switch) -> bool {
        self.switch(switch)
            .is_some_and(|toggle| *toggle.value.shown())
    }

    pub fn slider(&self, slider: Slider) -> Option<&Slide> {
        self.sliders[slider as usize].as_ref()
    }

    pub fn answer(&mut self, answer: Answer) -> Option<Call> {
        match answer {
            Answer::Switch(switch, said) => self.switched(switch, said),
            Answer::HitMarkers(listed) => Menu::answer(&mut self.hit_markers, listed),
            Answer::Occlusion(listed) => Menu::answer(&mut self.occlusion, listed),
            Answer::FrameLimit(listed) => Menu::answer(&mut self.frame_limit, listed),
            Answer::RenderScale(listed) => Menu::answer(&mut self.render_scale, listed),
            Answer::Overlay(listed) => Menu::answer(&mut self.overlay, listed),
            Answer::ToneMapping(listed) => Menu::answer(&mut self.tone_mapping, listed),
            Answer::Hdr(listed) => Menu::answer(&mut self.hdr, listed),
            Answer::NoHdr => self.hdr = None,
            Answer::Slider(slider, said) => {
                let Slid {
                    caption,
                    saved,
                    scale,
                    default,
                    tip,
                } = said;
                let slot = &mut self.sliders[slider as usize];
                *slot = Some(Slide {
                    caption,
                    value: told(slot.take().map(|slide| slide.value), saved),
                    scale,
                    default,
                    tip,
                });
            }
            Answer::Vertical { caption, saved } => {
                let value = told(self.vertical.take().map(|own| own.value), saved);
                self.vertical = Some(Vertical { caption, value });
            }
            Answer::Language(said) => {
                let Languages {
                    caption,
                    names,
                    saved,
                    running,
                } = said;
                let mut value = told(self.language.take().map(|old| old.value), saved);
                if !names.iter().any(|(name, _)| name == value.shown()) {
                    value.cancel();
                }
                self.language = Some(Language {
                    caption,
                    names,
                    value,
                    running,
                });
            }
            Answer::Microphone(said) => return self.microphones(said),
        }
        None
    }

    fn switched(&mut self, switch: Switch, said: Switched) {
        let slot = &mut self.switches[switch as usize];
        *slot = Some(Toggle {
            caption: said.caption,
            value: told(slot.take().map(|toggle| toggle.value), said.saved),
            running: said.running,
        });
        if self.on(Switch::LockVertical)
            && let Some(own) = &mut self.vertical
        {
            own.cancel();
        }
    }

    /// The saved device is told as the default one while it is unplugged.
    /// So a pick stays while its own device is there, whatever is saved.
    /// Without its device the game goes back to the saved one.
    fn microphones(&mut self, said: Microphones) -> Option<Call> {
        let picked = self.microphone.take().and_then(|old| {
            let value = old.value;
            value.changed().then(|| value.shown().clone())
        });
        let mut value = Draft::new(said.saved);
        let gone = picked.and_then(|device| {
            let there = said.devices.iter().any(|(listed, _)| *listed == device);
            if there {
                value.pick(device);
            }
            (!there).then_some(Call::UseMicrophone(None))
        });
        self.microphone = Some(Microphone {
            caption: said.caption,
            devices: said.devices,
            value,
        });
        gone
    }

    /// The player's pick, but for the lock.
    pub fn pick(&mut self, value: Value) -> Reply<Option<Call>> {
        fn put<T: Closed>(menu: &mut Option<Menu<T>>, choice: T) -> Reply<()> {
            menu.as_mut().ok_or(Fault::Target)?.value.pick(choice);
            Ok(())
        }
        match value {
            Value::Switch(switch, on) => {
                let toggle = self.switches[switch as usize].as_mut();
                toggle.ok_or(Fault::Target)?.value.pick(on);
            }
            Value::HitMarkers(choice) => put(&mut self.hit_markers, choice)?,
            Value::Occlusion(choice) => put(&mut self.occlusion, choice)?,
            Value::FrameLimit(choice) => put(&mut self.frame_limit, choice)?,
            Value::RenderScale(choice) => put(&mut self.render_scale, choice)?,
            Value::Overlay(choice) => put(&mut self.overlay, choice)?,
            Value::ToneMapping(choice) => put(&mut self.tone_mapping, choice)?,
            Value::Hdr(choice) => put(&mut self.hdr, choice)?,
            Value::Slider(slider, steps) => {
                let slide = self.sliders[slider as usize].as_mut();
                let slide = slide.ok_or(Fault::Target)?;
                slide.value.pick(slide.scale.hold(steps));
            }
            Value::Vertical(steps) => {
                if self.on(Switch::LockVertical) {
                    return Err(Fault::Rejected);
                }
                let own = self.vertical.as_mut().ok_or(Fault::Target)?;
                own.value.pick(steps);
            }
            Value::Language(name) => {
                let language = self.language.as_mut().ok_or(Fault::Target)?;
                if !language.names.iter().any(|(listed, _)| *listed == name) {
                    return Err(Fault::Argument);
                }
                language.value.pick(name);
            }
            Value::Microphone(device) => {
                let microphone = self.microphone.as_mut().ok_or(Fault::Target)?;
                if !microphone.devices.iter().any(|(one, _)| *one == device) {
                    return Err(Fault::Argument);
                }
                microphone.value.pick(device);
                let pick = microphone.changed();
                let device = pick.then(|| microphone.value.shown().clone());
                return Ok(Some(Call::UseMicrophone(device)));
            }
        }
        Ok(None)
    }

    /// Locks the vertical sensitivity to the other one, or frees it. Freed,
    /// it goes on from `shown`, the value the slider stood at, unless it was
    /// only locked since the last Apply: then its own saved one is back.
    pub fn lock(&mut self, on: bool, shown: Option<Steps>) -> Reply<()> {
        let lock = self.switches[Switch::LockVertical as usize].as_mut();
        let lock = &mut lock.ok_or(Fault::Target)?.value;
        if *lock.shown() == on {
            return Ok(());
        }
        lock.pick(on);
        if let Some(own) = &mut self.vertical {
            own.value.cancel();
            if let Some(steps) = shown.filter(|_| !on && *lock.saved()) {
                own.value.pick(steps);
            }
        }
        Ok(())
    }

    fn line(&self, name: Name) -> Option<&dyn Waiting> {
        fn known<T: Waiting>(slot: &Option<T>) -> Option<&dyn Waiting> {
            slot.as_ref().map(|line| line as &dyn Waiting)
        }
        match name {
            Name::Switch(switch) => known(&self.switches[switch as usize]),
            Name::Slider(slider) => known(&self.sliders[slider as usize]),
            Name::List(List::HitMarkers) => known(&self.hit_markers),
            Name::List(List::Occlusion) => known(&self.occlusion),
            Name::List(List::FrameLimit) => known(&self.frame_limit),
            Name::List(List::RenderScale) => known(&self.render_scale),
            Name::List(List::Overlay) => known(&self.overlay),
            Name::List(List::ToneMapping) => known(&self.tone_mapping),
            Name::List(List::Hdr) => known(&self.hdr),
            Name::Vertical => known(&self.vertical),
            Name::Language => known(&self.language),
            Name::Microphone => known(&self.microphone),
        }
    }

    fn line_mut(&mut self, name: Name) -> Option<&mut dyn Waiting> {
        fn known<T: Waiting>(slot: &mut Option<T>) -> Option<&mut dyn Waiting> {
            slot.as_mut().map(|line| line as &mut dyn Waiting)
        }
        match name {
            Name::Switch(switch) => known(&mut self.switches[switch as usize]),
            Name::Slider(slider) => known(&mut self.sliders[slider as usize]),
            Name::List(List::HitMarkers) => known(&mut self.hit_markers),
            Name::List(List::Occlusion) => known(&mut self.occlusion),
            Name::List(List::FrameLimit) => known(&mut self.frame_limit),
            Name::List(List::RenderScale) => known(&mut self.render_scale),
            Name::List(List::Overlay) => known(&mut self.overlay),
            Name::List(List::ToneMapping) => known(&mut self.tone_mapping),
            Name::List(List::Hdr) => known(&mut self.hdr),
            Name::Vertical => known(&mut self.vertical),
            Name::Language => known(&mut self.language),
            Name::Microphone => known(&mut self.microphone),
        }
    }

    pub fn changed(&self, names: &[Name]) -> bool {
        names
            .iter()
            .any(|&name| self.line(name).is_some_and(Waiting::changed))
    }

    pub fn restart(&self, names: &[Name]) -> bool {
        names
            .iter()
            .any(|&name| self.line(name).is_some_and(Waiting::restart))
    }

    /// The saved values are shown again. The device in use is the only
    /// change the game knows of, and it is told whenever there is a list to
    /// have picked one from.
    pub fn cancel(&mut self, names: &[Name]) {
        for &name in names {
            if let Some(line) = self.line_mut(name) {
                line.cancel();
            }
        }
    }

    /// The changes, each saved here first: an answer to one of them comes
    /// before the next is written.
    pub fn apply(&mut self, names: &[Name]) -> Vec<Call> {
        let value = |&name: &Name| self.take(name).map(Call::Save);
        names.iter().filter_map(value).collect()
    }

    fn take(&mut self, name: Name) -> Option<Value> {
        fn chosen<T: Closed>(menu: &mut Option<Menu<T>>, value: fn(T) -> Value) -> Option<Value> {
            menu.as_mut()?.value.apply().map(value)
        }
        match name {
            Name::Switch(switch) => {
                let on = self.switches[switch as usize].as_mut()?.value.apply()?;
                Some(Value::Switch(switch, on))
            }
            Name::Slider(slider) => {
                let steps = self.sliders[slider as usize].as_mut()?.value.apply()?;
                Some(Value::Slider(slider, steps))
            }
            Name::List(List::HitMarkers) => chosen(&mut self.hit_markers, Value::HitMarkers),
            Name::List(List::Occlusion) => chosen(&mut self.occlusion, Value::Occlusion),
            Name::List(List::FrameLimit) => chosen(&mut self.frame_limit, Value::FrameLimit),
            Name::List(List::RenderScale) => chosen(&mut self.render_scale, Value::RenderScale),
            Name::List(List::Overlay) => chosen(&mut self.overlay, Value::Overlay),
            Name::List(List::ToneMapping) => chosen(&mut self.tone_mapping, Value::ToneMapping),
            Name::List(List::Hdr) => chosen(&mut self.hdr, Value::Hdr),
            Name::Vertical => self.vertical.as_mut()?.value.apply().map(Value::Vertical),
            Name::Language => self.language.as_mut()?.value.apply().map(Value::Language),
            Name::Microphone => {
                let device = self.microphone.as_mut()?.value.apply()?;
                Some(Value::Microphone(device))
            }
        }
    }
}

impl Vertical {
    pub fn shown(&self) -> Steps {
        *self.value.shown()
    }
}
