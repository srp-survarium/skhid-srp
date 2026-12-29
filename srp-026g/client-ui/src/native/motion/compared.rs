//! The pieces beside the movies themselves. A small screen moves the same
//! art with them, the converted panels move their own, and every frame
//! both must stand at the same place with the same alpha. Neither is
//! touched by the player, so the clock and the game's calls are the whole
//! script.
use super::*;
use crate::native::layout::{Align, Anchor, Fit, Room};
use crate::ui::{Clip, Item, Label, Open, Scene, Screen, Section, Then};
use crate::{Callbacks, Movie, Stage, Value, Viewport};
use std::time::Duration;
use ui_model::{Fault, Reply};

#[path = "../../../tests/support/mod.rs"]
#[allow(dead_code, reason = "the movies only, no pictures of them")]
mod support;

struct Silent;

impl Callbacks for Silent {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

/// Steps of the game's clock that fall before, on and after the frames of
/// a movie, with round sums where a tween's value lies on an edge.
const STEPS: [u64; 12] = [17, 33, 8, 42, 20, 5, 75, 100, 16, 34, 25, 25];

struct Pair {
    panels: Stage,
    trial: Stage,
    clock: u64,
}

impl Pair {
    fn open(movie: Movie, bytes: &[u8], window: (u32, u32), trial: Open) -> Self {
        let window = Viewport::new(window.0, window.1).unwrap();
        Self {
            panels: Stage::open(movie, bytes, window, Silent).unwrap(),
            trial: Stage::open_trial(movie, bytes, window, trial).unwrap(),
            clock: 0,
        }
    }

    /// Runs both on for a while, looking at them after every step.
    fn run(&mut self, millis: u64, mut look: impl FnMut(&mut Stage, &Stage, u64)) {
        let end = self.clock + millis;
        for step in STEPS.into_iter().cycle() {
            if self.clock >= end {
                break;
            }
            self.clock += step;
            for stage in [&mut self.panels, &mut self.trial] {
                stage.advance(Duration::from_millis(step)).unwrap();
            }
            look(&mut self.panels, &self.trial, self.clock);
        }
    }

    fn tell(&mut self, call: &str, args: &[f64]) {
        let args = args.iter().map(|&n| Value::Number(n)).collect();
        self.trial.invoke(&format!("root.{call}"), args).unwrap();
    }
}

fn number(stage: &mut Stage, path: &str) -> f64 {
    match stage.get(&format!("root.{path}")) {
        Ok(Value::Number(n)) => n,
        other => panic!("{path}: {other:?}"),
    }
}

fn numbers<const N: usize>(args: &[Value]) -> Reply<[f64; N]> {
    let list: Vec<f64> = args
        .iter()
        .filter_map(|value| match value {
            Value::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    list.try_into().map_err(|_| Fault::Argument)
}

/// Sign-in's form comes in.
struct Form {
    panel: Item,
    fade: Option<Tween<f64>>,
}

impl Form {
    fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
        let panel = scene.group(scene.root(), "panel")?;
        scene.fade(panel, 0.)?;
        let span = Span::seconds(scene.tween_start(), 0.8).after(0.5);
        Ok(Box::new(Self {
            panel,
            fade: Some(Tween::new(span, Ease::OutSquare, 0., 1.)),
        }))
    }
}

impl Screen for Form {
    fn call(&mut self, _: &Scene<'_>, _: &str, _: &[Value]) -> Reply<Value> {
        Err(Fault::UnknownMethod)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match step(&mut self.fade, scene.moment()) {
            Some(alpha) => scene.fade(self.panel, alpha),
            None => Ok(()),
        }
    }

    fn tick(&mut self, _: &Scene<'_>) -> Reply<()> {
        Ok(())
    }
}

#[test]
fn the_sign_in_form_fades_in_alike() {
    let movies = support::live_movies(&[Movie::LoginMenu]);
    let bytes = &movies[&Movie::LoginMenu];
    let mut pair = Pair::open(Movie::LoginMenu, bytes, (1280, 720), Form::open);
    let mut seen = Vec::new();
    pair.run(1600, |panels, trial, clock| {
        let old = number(panels, "panelContainer.alpha");
        assert_eq!(trial.node("panel").unwrap().alpha, old, "at {clock} ms");
        seen.push(old);
    });
    seen.dedup();
    assert!(seen.len() > 15, "{seen:?}");
    assert_eq!((seen[0], seen.last()), (0., Some(&1.)));
}

/// "Connection lost": comes in over nine frames, waits for its time and
/// goes over eight.
enum Warned {
    Hidden,
    Shown { until: Deadline },
    Leaving,
}

struct Warning {
    clip: Clip,
    leave: Section,
    state: Warned,
}

impl Warning {
    const COME: Section = Section::new(0, 8);
    const PLACE: Anchor = Anchor::new(Align::Centre(0.), Align::Start(145.));

    fn new(scene: &Scene<'_>) -> Reply<Self> {
        let symbol = scene.symbol("SrvWarningMessage")?;
        let clip = scene.spawn(scene.root(), symbol, "warning")?;
        scene.stop(clip)?;
        scene.show(clip, false)?;
        Ok(Self {
            clip,
            leave: scene.section(clip, "hide").ok_or(Fault::Artwork)?,
            state: Warned::Hidden,
        })
    }

    fn told(&mut self, scene: &Scene<'_>, millis: f64) -> Reply<()> {
        if matches!(self.state, Warned::Hidden) {
            scene.show(self.clip, true)?;
            scene.play(self.clip, Self::COME, Then::Stay)?;
        }
        self.state = Warned::Shown {
            until: Deadline::after(scene.now(), Duration::from_millis(millis as u64)),
        };
        Ok(())
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        match self.state {
            Warned::Shown { until } if until.passed(scene.now()) => {
                self.state = Warned::Leaving;
                scene.play(self.clip, self.leave, Then::Stay)
            }
            Warned::Leaving if !scene.playing(self.clip)? => {
                self.state = Warned::Hidden;
                scene.show(self.clip, false)
            }
            _ => Ok(()),
        }
    }
}

/// Two tweens of one node, the second from what the node has when the
/// first is over: a measured width is not the one asked for.
enum Turns<const N: usize> {
    First(Tween<[f64; N]>, f64, [f64; N]),
    Last(Tween<[f64; N]>),
}

impl<const N: usize> Turns<N> {
    fn frame(
        slot: &mut Option<Self>,
        now: Moment,
        read: impl Fn() -> Reply<[f64; N]>,
        write: impl Fn([f64; N]) -> Reply<()>,
    ) -> Reply<()> {
        if let Some(Self::First(tween, duration, to)) = slot {
            match tween.at(now) {
                Step::Waiting => {}
                Step::Running(value) => write(value)?,
                Step::Finished(value) => {
                    write(value)?;
                    *slot = Some(Self::Last(tween.then(*duration, read()?, *to)));
                }
            }
        }
        if let Some(Self::Last(tween)) = slot {
            match tween.at(now) {
                Step::Waiting => {}
                Step::Running(value) => write(value)?,
                Step::Finished(value) => {
                    write(value)?;
                    *slot = None;
                }
            }
        }
        Ok(())
    }
}

/// A kind of ammunition: a narrow tab with its icon, or a wide one with
/// its name when it is chosen.
struct Tab {
    back: Clip,
    icon: Clip,
    text: Label,
    size: Option<Turns<2>>,
    icons: Option<[Tween<[f64; 3]>; 2]>,
    name: Option<Vec<Tween<[f64; 2]>>>,
}

impl Tab {
    fn new(scene: &Scene<'_>) -> Reply<Self> {
        let clip = scene.spawn(scene.root(), scene.symbol("ResAmmo")?, "tab")?;
        let text = scene.label(clip, "textField").ok_or(Fault::Artwork)?;
        scene.fade(text, 0.)?;
        let icon = scene.clip(clip, "ammoTypeIcon").ok_or(Fault::Artwork)?;
        scene.stop(icon)?;
        Ok(Self {
            back: scene.clip(clip, "background").ok_or(Fault::Artwork)?,
            icon,
            text,
            size: None,
            icons: None,
            name: None,
        })
    }

    fn icon(&self, scene: &Scene<'_>) -> Reply<[f64; 3]> {
        let (x, y) = scene.position(self.icon)?;
        Ok([scene.scales(self.icon)?.0, x, y])
    }

    fn turn(&mut self, scene: &Scene<'_>, wide: Option<f64>) -> Reply<()> {
        let start = scene.tween_start();
        let ease = Ease::OutSquare;
        let (first, second) = if wide.is_some() {
            (0.2, 0.3)
        } else {
            (0.3, 0.2)
        };
        let span = Span::seconds(start, first);
        let back = scene.size(self.back).into();
        let size = wide.map_or([15., 23.], |width| [width, 28.]);
        self.size = Some(Turns::First(
            Tween::new(span, ease, back, [15., 28.]),
            second,
            size,
        ));
        let middle = [1., 5., 4.];
        let icon = Tween::new(span, ease, self.icon(scene)?, middle);
        let end = wide.map_or([0.8, 5., 3.], |width| [1., width - 18., 4.]);
        self.icons = Some([icon, icon.then(second, middle, end)]);
        let from = [scene.alpha(self.text)?, scene.position(self.text)?.0];
        let name = Tween::new(span, ease, from, [0., 5.]);
        let mut names = vec![name];
        names.extend(wide.map(|_| name.then(second, [0., 5.], [1., 10.])));
        self.name = Some(names);
        Ok(())
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let now = scene.moment();
        let back = self.back;
        Turns::frame(
            &mut self.size,
            now,
            || Ok(scene.size(back).into()),
            |[width, height]| {
                scene.widen(back, width)?;
                scene.heighten(back, height)
            },
        )?;
        if let Some(turns) = &self.icons {
            let step = in_turn(turns, now);
            if let Step::Running([scale, x, y]) | Step::Finished([scale, x, y]) = step {
                scene.scale(self.icon, scale)?;
                scene.place(self.icon, x, y)?;
            }
            if matches!(step, Step::Finished(_)) {
                self.icons = None;
            }
        }
        if let Some(turns) = &self.name {
            let step = in_turn(turns, now);
            if let Step::Running([alpha, x]) | Step::Finished([alpha, x]) = step {
                scene.fade(self.text, alpha)?;
                scene.place_x(self.text, x)?;
            }
            if matches!(step, Step::Finished(_)) {
                self.name = None;
            }
        }
        Ok(())
    }
}

/// A line of the chat: comes in, stays seven seconds and goes up and out.
struct Line {
    row: Item,
    text: Item,
    y: f64,
    come: Option<Tween<f64>>,
    leave: Option<Tween<[f64; 2]>>,
    /// When it may go, looked at every half a second.
    stay: Option<(Moment, Interval)>,
}

impl Line {
    fn new(scene: &Scene<'_>, y: f64) -> Reply<Self> {
        let row = scene.group(scene.root(), "line")?;
        scene.place(row, 0., y)?;
        let text = scene.group(row, "text")?;
        scene.fade(text, 0.)?;
        let span = Span::millis(scene.last_frame(), 500.);
        Ok(Self {
            row,
            text,
            y,
            come: Some(Tween::new(span, Ease::OutStrong, 0., 1.)),
            leave: None,
            stay: Some((
                scene.moment(),
                Interval::every(scene.now(), Duration::from_millis(500)),
            )),
        })
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if let Some(alpha) = step(&mut self.come, scene.moment()) {
            scene.fade(self.text, alpha)?;
        }
        if let Some([y, alpha]) = step(&mut self.leave, scene.moment()) {
            scene.place_y(self.row, y)?;
            scene.fade(self.row, alpha)?;
        }
        Ok(())
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        if let Some((since, look)) = &mut self.stay
            && look.fired(scene.now()) > 0
            && scene.moment().since(*since) >= 7000
        {
            self.stay = None;
            let span = Span::millis(scene.last_frame(), 500.);
            let from = [self.y, scene.alpha(self.row)?];
            let to = [self.y - 10., 0.];
            self.leave = Some(Tween::new(span, Ease::OutStrong, from, to));
        }
        Ok(())
    }
}

struct Parts {
    warning: Warning,
    tab: Tab,
    line: Option<Line>,
}

impl Parts {
    fn open(scene: &Scene<'_>) -> Reply<Box<dyn Screen>> {
        let mut parts = Self {
            warning: Warning::new(scene)?,
            tab: Tab::new(scene)?,
            line: None,
        };
        parts.resize(scene)?;
        Ok(Box::new(parts))
    }
}

impl Screen for Parts {
    fn call(&mut self, scene: &Scene<'_>, path: &str, args: &[Value]) -> Reply<Value> {
        match path {
            "warn" => {
                let [millis] = numbers(args)?;
                self.warning.told(scene, millis)?;
            }
            "wide" => {
                let [width] = numbers(args)?;
                self.tab.turn(scene, Some(width))?;
            }
            "narrow" => self.tab.turn(scene, None)?,
            "line" => {
                let [y] = numbers(args)?;
                self.line = Some(Line::new(scene, y)?);
            }
            _ => return Err(Fault::UnknownMethod),
        }
        Ok(Value::Undefined)
    }

    fn resize(&mut self, scene: &Scene<'_>) -> Reply<()> {
        let room = Room::of(scene, Fit::Screen);
        scene.scale(scene.root(), room.scale)?;
        Warning::PLACE.apply(scene, self.warning.clip, room.size)
    }

    fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.tab.frame(scene)?;
        self.line.as_mut().map_or(Ok(()), |line| line.frame(scene))
    }

    fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.warning.tick(scene)?;
        self.line.as_mut().map_or(Ok(()), |line| line.tick(scene))
    }
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect(),
    )
}

fn weapon(stage: &mut Stage, chosen: u32) {
    let kinds = [("Standard", 90u32, 0u32), ("Armour piercing", 30, 2)];
    let kinds = kinds.map(|(name, count, icon)| {
        object(&[
            ("name", name.into()),
            ("count", count.into()),
            ("icon", icon.into()),
        ])
    });
    let args = vec![
        kinds.to_vec().into(),
        chosen.into(),
        1u32.into(),
        true.into(),
        30u32.into(),
        true.into(),
        10u32.into(),
    ];
    stage
        .invoke("root.update_current_player_weapon_stats", args)
        .unwrap();
    // The panels draw the change when they are next painted.
    stage.layout().unwrap();
}

#[test]
fn the_huds_tabs_open_and_close_alike() {
    let movies = support::live_movies(&[Movie::Hud]);
    let bytes = &movies[&Movie::Hud];
    let mut pair = Pair::open(Movie::Hud, bytes, (1920, 1080), Parts::open);
    let mut seen = Vec::new();
    let mut look = |panels: &mut Stage, trial: &Stage, clock: u64| {
        const TAB: &str = "playerInfo.ammoInd._ammolist.0";
        let mut old = |name: &str| number(panels, &format!("{TAB}.{name}"));
        let new = |name: &str| trial.node(&format!("tab.{name}")).unwrap();
        let (back, icon, text) = (new("background"), new("ammoTypeIcon"), new("textField"));
        for (name, new) in [
            ("background.width", back.width),
            ("background.height", back.height),
            ("ammoTypeIcon.scaleX", icon.scale),
            ("ammoTypeIcon.x", icon.x),
            ("ammoTypeIcon.y", icon.y),
            ("textField.alpha", text.alpha),
            ("textField.x", text.x),
        ] {
            assert_eq!(new, old(name), "{name} at {clock} ms");
        }
        seen.push(back.width);
    };
    pair.run(200, |_, _, _| ());
    weapon(&mut pair.panels, 0);
    let wide = number_of(
        &mut pair.panels,
        "playerInfo.ammoInd._ammolist.0.getFinalWidth",
    );
    assert!(wide > 40.);
    // Opens in full, closes, and turns round in the middle of each half.
    for (chosen, millis) in [
        (0, 700),
        (1, 800),
        (0, 90),
        (1, 130),
        (0, 330),
        (1, 420),
        (0, 600),
    ] {
        weapon(&mut pair.panels, chosen);
        match chosen {
            0 => pair.tell("wide", &[wide]),
            _ => pair.tell("narrow", &[]),
        }
        pair.run(millis, &mut look);
    }
    seen.dedup();
    assert!(seen.len() > 25, "{} widths", seen.len());
}

fn number_of(stage: &mut Stage, method: &str) -> f64 {
    match stage.invoke(&format!("root.{method}"), vec![]) {
        Ok(Value::Number(n)) => n,
        other => panic!("{method}: {other:?}"),
    }
}

#[test]
fn a_chat_line_comes_and_goes_alike() {
    let movies = support::live_movies(&[Movie::Hud]);
    let bytes = &movies[&Movie::Hud];
    let mut pair = Pair::open(Movie::Hud, bytes, (1920, 1080), Parts::open);
    let tab = object(&[
        ("id", 1u32.into()),
        ("name", "All".into()),
        ("channels", vec![1u32.into()].into()),
        ("channel_to_send", 1u32.into()),
        ("closable", false.into()),
        ("save_history", false.into()),
        ("tabs_group_id", 0u32.into()),
    ]);
    let panels = &mut pair.panels;
    panels.invoke("root.show_chat", vec![true.into()]).unwrap();
    panels.invoke("root.add_tab", vec![tab]).unwrap();
    panels.layout().unwrap();
    pair.run(250, |_, _, _| ());
    let line = object(&[
        ("type", 1u32.into()),
        ("tab_id", 1u32.into()),
        ("text", "Ready".into()),
        ("name", "Example".into()),
        ("color", "White".into()),
    ]);
    let panels = &mut pair.panels;
    panels.invoke("root.add_chat_message", vec![line]).unwrap();
    const ROW: &str = "chat.messageContainer._messages.0";
    let y = number(panels, &format!("{ROW}.y"));
    pair.tell("line", &[y]);
    let (mut seen, mut late) = (Vec::new(), 0);
    pair.run(8300, |panels, trial, clock| {
        let (row, text) = (
            trial.node("line").unwrap(),
            trial.node("line.text").unwrap(),
        );
        let mut old = |name: &str| number(panels, &format!("{ROW}.{name}"));
        let old = (old("textContainer.alpha"), old("y"), old("alpha"));
        let new = (text.alpha, row.y, row.alpha);
        // CLIK moves the newest tween first and ends its round at one that
        // is over. The lines' slide is newer than this row and as long, so
        // the row loses that frame and ends a little later, out of sight.
        if old != new && new == (1., y - 10., 0.) {
            assert_eq!(old, (1., y - 9.95, 0.), "at {clock} ms");
            late += 1;
        } else {
            assert_eq!(new, old, "at {clock} ms");
        }
        seen.push(old);
    });
    assert!((1..=4).contains(&late), "{late} steps late");
    seen.dedup();
    assert!(seen.len() > 15, "{seen:?}");
    assert_eq!(seen.last(), Some(&(1., y - 10., 0.)));
}

#[test]
fn the_connection_warning_plays_and_stands_alike() {
    let movies = support::live_movies(&[Movie::Hud]);
    let bytes = &movies[&Movie::Hud];
    let mut pair = Pair::open(Movie::Hud, bytes, (1920, 1080), Parts::open);
    let place = |pair: &mut Pair| {
        let old = ["x", "y", "width"]
            .map(|key| number(&mut pair.panels, &format!("connectionInfo.{key}")));
        let new = pair.trial.node("warning").unwrap();
        assert_eq!([new.x, new.y, new.width], old);
        assert_eq!(
            pair.trial.node("").unwrap().scale,
            number(&mut pair.panels, "scaleX")
        );
        old
    };
    pair.run(100, |_, _, _| ());
    let mut places = vec![place(&mut pair)];
    for window in [(1280, 720), (3440, 1440), (1280, 1024), (1366, 768)] {
        let window = Viewport::new(window.0, window.1).unwrap();
        pair.panels.resize(window).unwrap();
        pair.panels.layout().unwrap();
        pair.trial.resize(window).unwrap();
        places.push(place(&mut pair));
    }
    places.dedup();
    assert!(places.len() > 2, "{places:?}");

    let mut frames = Vec::new();
    let mut look = |panels: &mut Stage, trial: &Stage, clock: u64| {
        let new = trial.node("warning").unwrap();
        let shown = panels.get("root.connectionInfo.visible").unwrap();
        assert_eq!(Value::Bool(new.visible), shown, "at {clock} ms");
        let frame = number(panels, "connectionInfo.currentFrame") as usize - 1;
        assert_eq!(new.frame, Some(frame), "at {clock} ms");
        frames.push(frame);
    };
    // Told once; told again while it stands; and again after it went.
    for (millis, then) in [(1000., 700), (1000., 900), (300., 1900), (500., 1500)] {
        let args = vec!["Connection lost".into(), Value::Number(millis)];
        pair.panels
            .invoke("root.set_warning_message", args)
            .unwrap();
        pair.tell("warn", &[millis]);
        pair.run(then, &mut look);
    }
    frames.dedup();
    assert!(frames.windows(2).any(|pair| pair == [16, 1]), "{frames:?}");
}

/// Every movie's own scale against `Fit`, opened small and resized.
#[test]
fn each_movie_scales_as_its_rule_says() {
    let rules = [
        (Movie::Hud, "scaleX", Fit::Screen),
        (Movie::MainMenu, "scaleX", Fit::Enlarged),
        (Movie::ReplayPlayer, "scaleX", Fit::Enlarged),
        (Movie::Cursor, "mouse_mc.scaleX", Fit::Enlarged),
        (Movie::LoginMenu, "scaleX", Fit::Height),
    ];
    let movies = support::live_movies(&rules.map(|(movie, ..)| movie));
    for (movie, path, fit) in rules {
        let window = Viewport::new(1280, 720).unwrap();
        let mut stage = Stage::open(movie, &movies[&movie], window, Silent).unwrap();
        for (width, height) in [
            (1280, 720),
            (1920, 1080),
            (3440, 1440),
            (1280, 1024),
            (1366, 768),
            (3840, 2160),
        ] {
            stage.resize(Viewport::new(width, height).unwrap()).unwrap();
            stage.advance(Duration::from_millis(40)).unwrap();
            let size = (f64::from(width), f64::from(height)).into();
            let old = number(&mut stage, path);
            assert_eq!(old, fit.scale(size), "{movie:?} at {width}x{height}");
        }
    }
}
