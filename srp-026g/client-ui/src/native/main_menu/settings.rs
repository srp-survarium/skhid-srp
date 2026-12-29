//! The Settings window without its picture: which page is open, what each
//! setting shows, what waits for Apply, and what the game is told.
//!
//! The first call the game makes gives the captions, and the settings are
//! made then (`Settings::new`). From there on everything that happens is an
//! `Event`, and `step` is the one place where the state changes.
#![forbid(unsafe_code)]
use super::{
    call::{Call, Question, Took},
    keys::{self, Keys, Wait},
    message::{KeysTold, Told},
    ours::{self, List as Ours, Name, Occlusion, RenderScale, Switch},
    scale::{Closed, Place, Steps, closed},
    stock::{Antialiasing, Check, Lighting, List, PostProcess, Preset, Slider, Tab, Value},
    texts::{HudTexts, WeaponTexts},
};
use ui_model::{Fault, Reply};

mod draft;
mod options;
mod rows;
use options::{Options, WEAPON_VIEW, on_page};
use rows::Rows;

closed! {
    /// What fills the window: a page, or what a page opens over itself.
    Page { Gameplay, WeaponView, Controls, Bindings, Graphics, Vulkan, Effects, Sound }

    /// One list for two settings: the game's static crosshair, and our
    /// hidden one, which leaves the first as it is.
    Crosshair { Dynamic, Static, Hidden }
}

impl Page {
    pub fn tab(self) -> Tab {
        match self {
            Self::Gameplay | Self::WeaponView => Tab::Gameplay,
            Self::Controls | Self::Bindings => Tab::Controls,
            Self::Graphics | Self::Vulkan | Self::Effects => Tab::Graphics,
            Self::Sound => Tab::Sound,
        }
    }

    fn of(tab: Tab) -> Self {
        match tab {
            Tab::Gameplay => Self::Gameplay,
            Tab::Controls => Self::Controls,
            Tab::Graphics => Self::Graphics,
            Tab::Sound => Self::Sound,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Window {
    /// It opens again at the page it was closed on.
    Hidden(Tab),
    Open(Page),
    /// "Apply the changes?", over the page that has them.
    Asking {
        page: Tab,
        then: Then,
    },
}

/// Where the player was going when the question came up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Then {
    Show(Tab),
    Close,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Verdict {
    Yes,
    No,
    /// Esc: the question is taken back, and the player is still on the page
    /// with the changes.
    Stay,
}

/// Everything that can happen to the settings.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Event {
    Told(Told),
    KeysTold(KeysTold),
    Took(Took),
    /// The movie's next frame.
    Frame,
    Tab(Tab),
    /// A page's button for what it opens over itself.
    Enter(Page),
    /// What the player does in the Bindings window.
    Keys(keys::Event),
    /// Esc, or the close button of what a page opened: one step back.
    Back,
    /// The window's own close button.
    Close,
    /// Of the page, or of the Weapon view window over it.
    Apply,
    /// The button beside Apply. It reads "Exit" while nothing waits.
    Cancel,
    /// Default settings of the page or window that shows it.
    Defaults,
    Answer(Verdict),
    /// A check box, by what the box shows now.
    Tick(Check, bool),
    Choose(List, Place),
    Slide(Slider, Steps),
    Crosshair(Crosshair),
    Pick(ours::Value),
    /// A double click on a slider's value that cannot be typed.
    Reset(Slider),
    ResetOurs(ours::Slider),
    /// The list is about to open: a device may have come or gone.
    OpenMicrophones,
    TestMicrophone,
}

/// Settings that do nothing while another row stands elsewhere.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Dependent {
    /// Drawn with a pass of the best lighting (patch 440).
    SmoothReflections,
    /// Skipped at the lowest post process, unless the picture is
    /// antialiased over time.
    MotionBlur,
    /// The scales below the window's size need TAA.
    RenderScale,
}

pub(super) struct Settings {
    window: Window,
    rows: Rows,
    options: Options,
    keys: Keys,
    hud_texts: Option<HudTexts>,
    weapon_texts: Option<WeaponTexts>,
    /// The test's button as it reads now. Without the voice library the
    /// game never says, and there is no button.
    microphone_test: Option<String>,
}

const SMOOTH_REFLECTIONS: (List, &[Lighting]) = (List::Lighting, &[Lighting::High]);
const BLUR: (List, &[PostProcess]) = (
    List::PostProcess,
    &[PostProcess::Low, PostProcess::Medium, PostProcess::High],
);
const BLUR_OVER_TIME: (List, &[Antialiasing]) = (
    List::Antialiasing,
    &[Antialiasing::SmaaT2x, Antialiasing::Taa],
);
const SMALL_SCALE: (List, &[Antialiasing]) = (List::Antialiasing, &[Antialiasing::Taa]);

impl Settings {
    /// The game has loaded the movie: the first page is there from now on,
    /// though nothing shows it yet.
    pub fn new() -> (Self, Vec<Call>) {
        let settings = Self {
            window: Window::Hidden(Tab::Gameplay),
            rows: Rows::new(),
            options: Options::new(),
            keys: Keys::new(),
            hud_texts: None,
            weapon_texts: None,
            microphone_test: None,
        };
        let calls = settings.show(Tab::Gameplay);
        (settings, calls)
    }

    pub fn window(&self) -> Window {
        self.window
    }

    /// The tab the bar has selected. Under the question it is already the
    /// one the player chose.
    pub fn tab(&self) -> Tab {
        match self.window {
            Window::Hidden(tab)
            | Window::Asking {
                then: Then::Show(tab),
                ..
            } => tab,
            Window::Asking { page, .. } => page,
            Window::Open(page) => page.tab(),
        }
    }

    pub fn rows(&self) -> &Rows {
        &self.rows
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    pub fn hud_texts(&self) -> Option<&HudTexts> {
        self.hud_texts.as_ref()
    }

    pub fn weapon_texts(&self) -> Option<&WeaponTexts> {
        self.weapon_texts.as_ref()
    }

    pub fn microphone_test(&self) -> Option<&str> {
        self.microphone_test.as_deref()
    }

    /// Whether something waits for Apply.
    pub fn changed(&self) -> bool {
        self.rows.changed()
            || self.keys.changed()
            || Tab::ALL
                .iter()
                .any(|&tab| self.options.changed(on_page(tab)))
    }

    /// The same of the Weapon view window's own Apply.
    pub fn weapon_changed(&self) -> bool {
        self.options.changed(WEAPON_VIEW)
    }

    /// Whether "Applies after restart." stands beside Apply.
    pub fn restart(&self) -> bool {
        Tab::ALL
            .iter()
            .any(|&tab| self.options.restart(on_page(tab)))
    }

    /// `None` until both of its settings are known.
    pub fn crosshair(&self) -> Option<Crosshair> {
        let hidden = self.options.switch(Switch::HideCrosshair)?;
        let still = self.rows.check(Check::StaticCrosshair)?;
        Some(match (hidden.value.shown(), still.shown()) {
            (true, _) => Crosshair::Hidden,
            (false, true) => Crosshair::Static,
            (false, false) => Crosshair::Dynamic,
        })
    }

    /// What the vertical sensitivity's slider shows, its own value or the
    /// one it is locked to.
    pub fn vertical(&self) -> Option<Steps> {
        let own = self.options.vertical.as_ref()?;
        if self.options.on(Switch::LockVertical) {
            self.rows.slider(Slider::Sensitivity).map(rows::vertical_of)
        } else {
            Some(own.shown())
        }
    }

    /// Whether a control of ours can be used. The value it shows stays.
    pub fn usable(&self, name: Name) -> bool {
        use ours::Slider::{
            Acceleration, AccelerationLimit, AccelerationStart, WeaponAimed, WeaponHip, WeaponScope,
        };
        match name {
            Name::Vertical => !self.options.on(Switch::LockVertical),
            Name::Switch(Switch::Borderless) => self
                .rows
                .check(Check::Fullscreen)
                .is_some_and(rows::Known::shown),
            Name::Switch(Switch::SmoothReflections) => self.met(Dependent::SmoothReflections),
            Name::Switch(Switch::TearFree | Switch::DedicatedGpu) | Name::List(Ours::Overlay) => {
                self.options.on(Switch::Vulkan)
            }
            Name::Slider(WeaponHip | WeaponAimed | WeaponScope) => {
                !self.options.on(Switch::WeaponAtWorldFov)
            }
            Name::Slider(AccelerationStart | AccelerationLimit) => self
                .options
                .slider(Acceleration)
                .is_some_and(|rate| *rate.value.shown() > Steps(0)),
            _ => true,
        }
    }

    fn stands<T: Closed>(&self, (row, choices): (List, &[T])) -> bool {
        // A row the game has not described yet stands in nobody's way.
        self.rows
            .list(row)
            .is_none_or(|list| choices.iter().any(|&choice| list.shown().is(choice)))
    }

    /// Whether a setting has what it needs from another row, as both are
    /// shown.
    pub fn met(&self, dependent: Dependent) -> bool {
        match dependent {
            Dependent::SmoothReflections => self.stands(SMOOTH_REFLECTIONS),
            Dependent::MotionBlur => self.stands(BLUR) || self.stands(BLUR_OVER_TIME),
            Dependent::RenderScale => {
                let small = |scale: &options::Menu<RenderScale>| {
                    let small = [RenderScale::Percent85, RenderScale::Percent67];
                    small.contains(scale.value.shown())
                };
                !self.options.render_scale.as_ref().is_some_and(small) || self.stands(SMALL_SCALE)
            }
        }
    }

    /// The line of a tip that says what is missing.
    pub fn need(&self, dependent: Dependent) -> Option<String> {
        if self.met(dependent) {
            return None;
        }
        let texts = self.hud_texts.as_ref()?;
        let line = |row, places: Vec<Place>| {
            let list = self.rows.list(row)?;
            let choices = &list.about.kind.0;
            let names: Vec<&str> = places
                .iter()
                .filter_map(|place| choices.get(place.0 as usize).map(String::as_str))
                .collect();
            Some(texts.needs(&list.about.caption, &names))
        };
        fn places<T: Closed>(choices: &[T]) -> Vec<Place> {
            choices.iter().map(|&choice| Place::of(choice)).collect()
        }
        match dependent {
            Dependent::SmoothReflections => {
                line(SMOOTH_REFLECTIONS.0, places(SMOOTH_REFLECTIONS.1))
            }
            Dependent::MotionBlur => line(BLUR.0, places(BLUR.1)),
            Dependent::RenderScale => line(SMALL_SCALE.0, places(SMALL_SCALE.1)),
        }
    }

    /// One thing happened. The calls are for the game, in this order. An
    /// event that names a setting the game has not told of is refused, and
    /// one that has no meaning where the window is changes nothing.
    pub fn step(&mut self, event: Event) -> Reply<Vec<Call>> {
        Ok(match event {
            Event::Told(told) => self.told(told)?,
            Event::KeysTold(told) => {
                self.keys.told(told)?;
                vec![]
            }
            Event::Frame => {
                let open = self.window == Window::Open(Page::Bindings);
                let asks = open && self.keys.frame();
                let table = asks.then_some(Call::Ask(Question::Keys));
                table.into_iter().collect()
            }
            Event::Took(took) => {
                self.rows.took(took)?;
                vec![]
            }
            Event::Tab(tab) => self.choose_tab(tab),
            Event::Enter(page) => self.enter(page),
            Event::Keys(event) => match self.window {
                Window::Open(Page::Bindings) => self.keys.step(event),
                Window::Open(_) | Window::Hidden(_) | Window::Asking { .. } => vec![],
            },
            Event::Back => self.back(),
            Event::Close => self.close(),
            Event::Apply => self.apply(),
            Event::Cancel => self.cancel(),
            Event::Defaults => self.defaults()?,
            Event::Answer(verdict) => self.answer(verdict),
            Event::Tick(row, shown) => self.pick(Value::Check(row, row.flip(shown)))?,
            Event::Choose(row, place) => self.pick(Value::List(row, place))?,
            Event::Slide(row, steps) => self.pick(Value::Slider(row, steps))?,
            Event::Crosshair(crosshair) => self.pick_crosshair(crosshair)?,
            Event::Pick(value) => self.pick_ours(value)?,
            Event::Reset(row) => {
                let saved = self.rows.slider(row).ok_or(Fault::Target)?.saved();
                self.pick(Value::Slider(row, saved))?
            }
            Event::ResetOurs(slider) => {
                let default = self.options.slider(slider).ok_or(Fault::Target)?.default;
                self.pick_ours(ours::Value::Slider(slider, default))?
            }
            Event::OpenMicrophones => vec![Call::Ask(Question::Setting(Name::Microphone))],
            Event::TestMicrophone => {
                let voice = self.rows.slider(Slider::VoiceVolume).ok_or(Fault::Target)?;
                let volume = voice.about.kind.units(voice.shown());
                vec![Call::TestMicrophone((volume + 0.5) as u32)]
            }
        })
    }

    fn told(&mut self, told: Told) -> Reply<Vec<Call>> {
        Ok(match told {
            Told::Show(true) => {
                if let Window::Hidden(tab) = self.window {
                    self.window = Window::Open(Page::of(tab));
                }
                vec![]
            }
            Told::Show(false) => self.close(),
            Told::Rows(tab, rows) => {
                self.rows.describe(rows);
                if tab == self.tab() {
                    self.ask(tab)
                } else {
                    vec![]
                }
            }
            Told::Saved(values) => {
                let mut calls = vec![];
                for value in values {
                    let undone = self.rows.saved(value)?;
                    calls.extend(undone.and_then(|value| self.set(value)));
                }
                calls
            }
            Told::Moved(value) => self.pick(value)?,
            Told::Resolutions(choices) => {
                self.rows.resolutions(choices)?;
                vec![]
            }
            Told::Answer(answer) => self.options.answer(answer).into_iter().collect(),
            Told::HudTexts(texts) => {
                self.hud_texts = Some(*texts);
                vec![]
            }
            Told::WeaponTexts(texts) => {
                self.weapon_texts = Some(texts);
                vec![]
            }
            Told::MicrophoneTest(reads) => {
                self.microphone_test = Some(reads);
                vec![]
            }
        })
    }

    /// The page's questions. The game answers each with what is saved, and
    /// says nothing new of what it has told before.
    fn ask(&self, tab: Tab) -> Vec<Call> {
        let described = self.rows.described(tab);
        Question::of_page(tab)
            .iter()
            .filter(|question| described || !question.follows_the_rows())
            .map(|&question| Call::Ask(question))
            .collect()
    }

    /// A page comes up: the game hears which, and then its questions.
    fn show(&self, tab: Tab) -> Vec<Call> {
        let mut calls = vec![Call::Page(tab)];
        calls.extend(self.ask(tab));
        calls
    }

    fn enter(&mut self, page: Page) -> Vec<Call> {
        if self.window != Window::Open(Page::of(page.tab())) {
            return vec![];
        }
        self.window = Window::Open(page);
        // The keys may have changed since the window was last open.
        let table = (page == Page::Bindings).then_some(Call::Ask(Question::Keys));
        table.into_iter().collect()
    }

    fn back(&mut self) -> Vec<Call> {
        match (self.window, self.keys.wait()) {
            (Window::Hidden(_), _) => vec![],
            (Window::Asking { .. }, _) => self.answer(Verdict::Stay),
            // A box over the window goes first. The one that asks for a key
            // is the game's to close: Esc is a key to it.
            (Window::Open(Page::Bindings), Wait::Key(_) | Wait::Move(_) | Wait::Conflict(_)) => {
                self.keys.step(keys::Event::Dismiss)
            }
            (Window::Open(page), _) if page == Page::of(page.tab()) => self.close(),
            (Window::Open(page), _) => {
                self.window = Window::Open(Page::of(page.tab()));
                self.keys.close().into_iter().collect()
            }
        }
    }

    fn choose_tab(&mut self, tab: Tab) -> Vec<Call> {
        let Window::Open(page) = self.window else {
            return vec![];
        };
        if tab == page.tab() {
            return vec![];
        }
        if self.changed() {
            let page = page.tab();
            let then = Then::Show(tab);
            self.window = Window::Asking { page, then };
            // The page under the question is bound again, as it always was.
            let mut calls = vec![Call::Page(tab)];
            calls.extend(self.ask(page));
            return calls;
        }
        self.window = Window::Open(Page::of(tab));
        self.show(tab)
    }

    fn close(&mut self) -> Vec<Call> {
        let page = match self.window {
            Window::Hidden(_) => return vec![],
            Window::Open(page) => page.tab(),
            Window::Asking { page, .. } => page,
        };
        self.window = if self.changed() {
            let then = Then::Close;
            Window::Asking { page, then }
        } else {
            Window::Hidden(page)
        };
        // Neither a wait for a key nor a microphone test goes on unseen.
        let test = self.microphone_test.as_ref();
        let test = test.map(|_| Call::StopMicrophoneTest);
        self.keys.close().into_iter().chain(test).collect()
    }

    fn apply(&mut self) -> Vec<Call> {
        match self.window {
            Window::Open(Page::WeaponView) => self.options.apply(WEAPON_VIEW),
            Window::Open(page) if self.changed() => {
                let mut calls = self.options.apply(on_page(page.tab()));
                calls.push(self.accept(page.tab()));
                calls
            }
            Window::Open(_) | Window::Hidden(_) | Window::Asking { .. } => vec![],
        }
    }

    fn cancel(&mut self) -> Vec<Call> {
        let Window::Open(page) = self.window else {
            return vec![];
        };
        let mut calls = if self.changed() { vec![] } else { self.close() };
        calls.extend(self.put_back(page.tab()));
        calls.push(Call::Cancel(page.tab()));
        calls
    }

    /// The game saves the page's own rows, which show what it will answer,
    /// and with any page the keys.
    fn accept(&mut self, tab: Tab) -> Call {
        self.rows.accept(tab);
        self.keys.accept();
        Call::Accept(tab)
    }

    /// Everything on the page as it is saved. The game is still to be told
    /// of its own rows.
    fn put_back(&mut self, tab: Tab) -> Option<Call> {
        self.rows.cancel(tab);
        self.options.cancel(on_page(tab));
        self.keys.cancel();
        // The device in use may be one that was only picked.
        let list = self.options.microphone.as_ref();
        list.map(|_| Call::UseMicrophone(None))
    }

    /// "Apply the changes?" Yes saves the game's own rows, and neither
    /// answer saves a setting of ours. That is what the old menu did, and
    /// it waits for the owner's word.
    fn answer(&mut self, verdict: Verdict) -> Vec<Call> {
        let Window::Asking { page, then } = self.window else {
            return vec![];
        };
        if verdict == Verdict::Stay {
            self.window = Window::Open(Page::of(page));
            return vec![];
        }
        let mut calls = vec![];
        if verdict == Verdict::Yes {
            calls.push(self.accept(page));
        }
        calls.extend(self.put_back(page));
        let shown = match then {
            Then::Show(tab) => {
                self.window = Window::Open(Page::of(tab));
                tab
            }
            Then::Close => {
                self.window = Window::Hidden(page);
                page
            }
        };
        calls.extend(self.ask(shown));
        if verdict == Verdict::No {
            calls.push(Call::Cancel(page));
        }
        calls
    }

    fn defaults(&mut self) -> Reply<Vec<Call>> {
        use ours::Slider::{
            Acceleration, AccelerationLimit, AccelerationStart, AimSensitivity, HoldTime,
            ScopeSensitivity, SightDistance, WeaponAimed, WeaponHip, WeaponScope,
        };
        let (sliders, calls): (&[ours::Slider], _) = match self.window {
            // The game answers with each row's last choice.
            Window::Open(Page::Graphics) => (&[], vec![Call::DefaultVideo]),
            // The two sensitivities stay as they are.
            Window::Open(Page::Controls) => (
                &[
                    HoldTime,
                    AimSensitivity,
                    ScopeSensitivity,
                    Acceleration,
                    AccelerationStart,
                    AccelerationLimit,
                ],
                vec![Call::DefaultControls],
            ),
            Window::Open(Page::WeaponView) => {
                let world = ours::Value::Switch(Switch::WeaponAtWorldFov, false);
                self.options.pick(world)?;
                (
                    &[WeaponHip, WeaponAimed, WeaponScope, SightDistance],
                    vec![],
                )
            }
            _ => (&[], vec![]),
        };
        for &slider in sliders {
            if let Some(slide) = self.options.slider(slider) {
                let default = ours::Value::Slider(slider, slide.default);
                self.options.pick(default)?;
            }
        }
        Ok(calls)
    }

    /// A row of the game takes another value, by the player or by the game
    /// itself, which then waits to be told.
    fn pick(&mut self, value: Value) -> Reply<Vec<Call>> {
        let Some(value) = self.rows.pick(value)? else {
            return Ok(vec![]);
        };
        if let Value::List(List::Preset, preset) = value
            && culls_accurately(preset)
            && let Some(culling) = &mut self.options.occlusion
        {
            culling.value.pick(Occlusion::Accurate);
        }
        Ok(self.set(value).into_iter().collect())
    }

    fn set(&self, value: Value) -> Option<Call> {
        self.rows.set(value).map(Call::Set)
    }

    fn pick_crosshair(&mut self, crosshair: Crosshair) -> Reply<Vec<Call>> {
        let hidden = crosshair == Crosshair::Hidden;
        self.options
            .pick(ours::Value::Switch(Switch::HideCrosshair, hidden))?;
        if hidden {
            return Ok(vec![]);
        }
        let still = crosshair == Crosshair::Static;
        self.pick(Value::Check(Check::StaticCrosshair, still))
    }

    fn pick_ours(&mut self, value: ours::Value) -> Reply<Vec<Call>> {
        if let ours::Value::Switch(Switch::LockVertical, on) = value {
            self.options.lock(on, self.vertical())?;
            return Ok(vec![]);
        }
        let value = match value {
            ours::Value::Vertical(steps) => {
                // Its range is the other sensitivity's.
                let mouse = self.rows.slider(Slider::Sensitivity).ok_or(Fault::Target)?;
                ours::Value::Vertical(mouse.about.kind.hold(steps))
            }
            value => value,
        };
        let small = matches!(
            value,
            ours::Value::RenderScale(RenderScale::Percent85 | RenderScale::Percent67)
        );
        let fast = value == ours::Value::Occlusion(Occlusion::Fast);
        let mut calls: Vec<Call> = self.options.pick(value)?.into_iter().collect();
        if small {
            let taa = Value::List(List::Antialiasing, Place::of(Antialiasing::Taa));
            calls.extend(self.pick(taa)?);
        }
        if fast
            && let Some(preset) = self.rows.list(List::Preset)
            && culls_accurately(preset.shown())
        {
            let custom = Value::List(List::Preset, Place::of(Preset::Custom));
            calls.extend(self.pick(custom)?);
        }
        Ok(calls)
    }
}

/// The two best presets stand for the accurate occlusion culling as well, a
/// row of ours that the game's table of presets does not have.
fn culls_accurately(preset: Place) -> bool {
    preset.is(Preset::High) || preset.is(Preset::Ultra)
}

#[cfg(test)]
mod tests;
