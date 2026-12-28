//! Patch 900: a ball-shaped zone in the world and one demo of an odd rendering idea in it, to try such ideas as
//! anomalies on one's own machine (docs/notes/anomaly-demos.md, with how a demo is added). For the demo branches
//! alone, never released. No simulation state: the match server knows nothing of it.
//!
//! The console picks what it does (`srp_demo dark`, `srp_demo next`, `srp_demo off`) and places the zone (`srp_demo here
//! 8`). While a demo is on, each frame tells every pixel program where the zone is, before the G-buffer is drawn
//! ([`on_stages`]); a demo draws into the frame while it is made ([`on_stage_done`]), or over the finished picture
//! before the screen displays ([`on_picture`]). One demo is on at a time: what another has on the card goes when it is
//! picked. With none on, all are passed over at their gate and nothing of the demos exists on the card.

#![forbid(unsafe_code)]

mod bent;
mod crumble;
mod dark;
mod field;
mod fog;
mod fog_draw;
pub(crate) mod late;
mod lattice;
mod orbit;
mod patina;

use core::ffi::CStr;
use core::f32::math::sqrt;

use self::bent::{Bend, Bent};
use self::crumble::Crumble;
use self::dark::Dark;
use self::field::{Door, Field};
use self::fog_draw::Fog;
use self::lattice::Lattice;
use self::patina::Patina;
use crate::capture::number;
use crate::glass_layer::Rect;
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Fault, Line};
use crate::vostok::demo_zone::{Card, Moment, OF_THE_FRAME, OWN, Onto, Painting, Part, Program, ROWS, Rows, Seen, Stage};
use crate::vostok::demo_zone_gate_State as STATE;
use crate::vostok::log::{self, Piece};
use crate::vostok::resources::{QueryResults, QueryTag};
use crate::vostok::world::loaded_map;
use crate::vostok::{
    Context, DemoZoneOnCullExit, DemoZoneOnPostBonesExit, Flow, GateState, Lock, NoExit, OrigCcDelegateExecute, PLACES, Thread, ThreadBound,
    demo_lamp, demo_zone_methods_vtable_handle, glass_layer,
};

/// What a zone does. A demo on top adds itself here: the compiler names what it has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Demo {
    /// The picture is renewed grain by grain (#5080).
    Crumble,
    /// A lamp in the zone's middle that takes light away (#5077).
    Dark,
    /// Space in it is bent (#5081).
    Bent(Bend),
    /// People are seen where they were (#5076).
    Late(Marks),
    /// Glowing fog that flows down the stairs of one place, whose floor was laid out beforehand (#5079).
    Fog,
    /// A field that spreads through a map's rooms from one source, worked out beforehand (#5078).
    Field(Door),
    /// Three negative lights on one figure eight.
    Orbit,
    /// Powder migrates to the nodes of a standing wave in the room.
    Chladni,
    /// Travelling excitation and recovery on the connected skin of the room.
    Wick,
    /// The room develops stress fringes around its supports.
    Strain,
    /// A branching discharge stains the surface that conducts it.
    Etch,
    /// Plants and people leave an optical contact print in the neighbouring materials.
    Pollen,
    /// Condensation flows uphill. The angular scattering is a Mie solution.
    Dew,
    /// Coherent diffraction by microscopic grooves along the real grain.
    Grain,
    /// Motion follows the material's own tangents and stops where the depth breaks.
    Rill,
    /// Shows where the zone is.
    Show,
}

/// Whether the late light's demo marks where the people really are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marks {
    None,
    Ghost,
}

/// Where a demo is.
enum Where {
    /// In the zone; and how to look at it.
    Zone(&'static str),
    /// At one place of one map (its projects' folder), and what to call that.
    Home(&'static str, &'static str),
}

impl Demo {
    /// As `srp_demo` lists them.
    const ALL: [Demo; 18] = [
        Demo::Crumble,
        Demo::Dark,
        Demo::Bent(Bend::Towards),
        Demo::Bent(Bend::Deep),
        Demo::Late(Marks::None),
        Demo::Fog,
        Demo::Field(Door::Open),
        Demo::Orbit,
        Demo::Chladni,
        Demo::Wick,
        Demo::Strain,
        Demo::Etch,
        Demo::Pollen,
        Demo::Dew,
        Demo::Grain,
        Demo::Rill,
        Demo::Show,
        Demo::Bent(Bend::Away),
    ];
    /// `srp_demo next` goes through so many of them: the bend the other way round is not worth a stop.
    const TOUR: usize = Self::ALL.len() - 1;

    const fn name(self) -> &'static str {
        match self {
            Demo::Crumble => "crumble",
            Demo::Dark => "dark",
            Demo::Bent(Bend::Towards) => "bent",
            Demo::Bent(Bend::Away) => "bent-away",
            Demo::Bent(Bend::Deep) => "deep",
            Demo::Late(_) => "late",
            Demo::Fog => "fog",
            Demo::Field(_) => "field",
            Demo::Orbit => "orbit",
            Demo::Chladni => "chladni",
            Demo::Wick => "wick",
            Demo::Strain => "strain",
            Demo::Etch => "etch",
            Demo::Pollen => "pollen",
            Demo::Dew => "dew",
            Demo::Grain => "grain",
            Demo::Rill => "rill",
            Demo::Show => "show",
        }
    }

    /// The word of its own it is on with.
    const fn own_word(self) -> &'static str {
        match self {
            Demo::Late(Marks::Ghost) => " ghost",
            Demo::Field(Door::Open) => " open",
            Demo::Field(Door::Shut) => " shut",
            _ => "",
        }
    }

    /// The demo as one of its own words changes it; none for a word it does not have.
    fn with(self, word: &[u8]) -> Option<Demo> {
        match self {
            Demo::Late(_) if word.eq_ignore_ascii_case(b"ghost") => Some(Demo::Late(Marks::Ghost)),
            Demo::Field(_) => Door::named(word).map(Demo::Field),
            _ => None,
        }
    }

    /// Its line of the list, after its name.
    const fn about(self) -> &'static str {
        match self {
            Demo::Crumble => ": your view crumbles when you turn, and settles when you hold still",
            Demo::Dark => ": a dark spot that eats the light around it",
            Demo::Bent(Bend::Towards) => ": space bends towards the middle",
            Demo::Bent(Bend::Away) => ": bent the other way round (next leaves it out)",
            Demo::Bent(Bend::Deep) => ": what is in front of you gets two or three times as long",
            Demo::Late(_) => " [ghost]: people are seen where they were a moment ago; ghost marks where they are",
            Demo::Fog => ": glowing fog that pours down a stair (Vector Laboratory only)",
            Demo::Field(_) => " [open|shut]: a field that spreads through rooms and doors (Vector Laboratory only)",
            Demo::Orbit => ": three moving lights eat different colours and leave a pale wake",
            Demo::Chladni => ": dust collects where the room stops vibrating",
            Demo::Wick => ": wet luminous fronts split and die against the room's edges",
            Demo::Strain => ": pressure brings out coloured fringes in glass and wood",
            Demo::Etch => ": branching charge runs along the walls and scorches them",
            Demo::Pollen => ": a photographic stain passes from one surface to another",
            Demo::Dew => ": dew climbs the walls and scatters light by drop size",
            Demo::Grain => ": microscopic cuts split the light along the grain",
            Demo::Rill => ": ink streams along the lines in each surface",
            Demo::Show => ": where the zone is, with a line each metre",
        }
    }

    const fn place(self) -> Where {
        match self {
            Demo::Crumble => Where::Zone("turn round in it"),
            Demo::Dark => Where::Zone("step back and look at it"),
            Demo::Bent(Bend::Towards | Bend::Away) => Where::Zone("look at it, and walk round it"),
            Demo::Bent(Bend::Deep) => Where::Zone("best down a corridor: look, then walk in"),
            Demo::Late(_) => Where::Zone("watch people run in it"),
            Demo::Fog => Where::Home("level_07/", "the stair from the boiler hall down to the cellar"),
            Demo::Field(_) => Where::Home("level_07/", "the room with the two pressure chambers"),
            Demo::Orbit => Where::Zone("watch the floor by a low wall"),
            Demo::Chladni => Where::Zone("watch the floor, then try chladni 2"),
            Demo::Wick => Where::Zone("look down a broken wall to the floor"),
            Demo::Strain => Where::Zone("try window frames, bark and broken glass"),
            Demo::Etch => Where::Zone("watch how a path forks around obstacles"),
            Demo::Pollen => Where::Zone("put the centre between greenery and a wall"),
            Demo::Dew => Where::Zone("look across the grass and move a little to the side"),
            Demo::Grain => Where::Zone("look at bark, boards or a scratched metal frame"),
            Demo::Rill => Where::Zone("follow a knot in the timber or a fold in a coat"),
            Demo::Show => Where::Zone("walk through it"),
        }
    }

    const fn on_materials(self) -> bool {
        matches!(self, Demo::Orbit | Demo::Chladni | Demo::Wick | Demo::Strain | Demo::Etch | Demo::Pollen | Demo::Dew | Demo::Grain | Demo::Rill)
    }

    /// One fixed, unlit lamp supplies the six depth maps to these demos.
    const fn uses_lamp(self) -> bool {
        matches!(self, Demo::Dark) || self.on_materials()
    }

    /// Whether it draws on the map in the game.
    fn at_home(self, thread: &Thread) -> bool {
        match self.place() {
            Where::Zone(_) => true,
            Where::Home(folder, _) => loaded_map(thread).is_some_and(|map| map.name().starts_with(folder)),
        }
    }

    /// The one after it, after the last the first.
    fn next(self) -> Demo {
        let at = Demo::ALL.into_iter().position(|demo| demo.name() == self.name()).expect("a demo is listed");
        Demo::ALL[if at + 1 < Demo::TOUR { at + 1 } else { 0 }]
    }

    /// How far in front of one a zone put "here" has its middle, in radii: bent space is looked at from outside its middle,
    /// where nothing of it is seen. `deep` begins at one's feet.
    const fn ahead(self) -> f32 {
        match self {
            Demo::Bent(Bend::Towards | Bend::Away) => 0.6,
            demo if demo.on_materials() => 0.75,
            Demo::Bent(Bend::Deep) => 1.0,
            _ => 0.0,
        }
    }
}

const VERTEX: &[u8] = include_bytes!("demo_zone/full.vs.dxbc");

/// The radius, metres, when none is typed, and the ones taken.
const RADIUS: f32 = 8.0;
const RADII: core::ops::RangeInclusive<f32> = 0.5..=200.0;
/// The strengths taken; 1 when none is typed.
const STRENGTHS: core::ops::RangeInclusive<f32> = 0.05..=10.0;
/// The part of the radius over which the zone comes in from its edge (zone.h DEMO_FADE).
const FADE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    /// Where one stands at the next frame.
    Here,
    /// Where one stood when that was asked for.
    Stood(Stand),
    At([f32; 3]),
}

/// The eye's place, and the level way it looks, or straight up or down ([`level`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    eye: [f32; 3],
    look: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zone {
    place: Place,
    radius: f32,
}

impl Zone {
    const HERE: Zone = Zone { place: Place::Here, radius: RADIUS };

    /// Put "here", it stays there from the frame seen from `stand` on.
    fn settled(self, stand: Stand) -> Zone {
        match self.place {
            Place::Here => Zone { place: Place::Stood(stand), ..self },
            Place::Stood(_) | Place::At(_) => self,
        }
    }

    /// Its middle for a demo, once it is settled.
    fn middle(self, demo: Demo) -> Option<[f32; 3]> {
        match self.place {
            Place::Here => None,
            Place::Stood(Stand { eye, look }) => Some(core::array::from_fn(|k| eye[k] + look[k] * demo.ahead() * self.radius)),
            Place::At(centre) => Some(centre),
        }
    }
}

/// The zone of a demo that is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ground {
    /// Put by a command: the next demo is there too.
    Put(Zone),
    /// None was put: the demo took the place where one stood when it was picked, and the next takes its own.
    Taken(Zone),
}

impl Ground {
    fn zone(self) -> Zone {
        let (Ground::Put(zone) | Ground::Taken(zone)) = self;
        zone
    }

    fn settled(self, stand: Stand) -> Ground {
        match self {
            Ground::Put(zone) => Ground::Put(zone.settled(stand)),
            Ground::Taken(zone) => Ground::Taken(zone.settled(stand)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Doing {
    demo: Demo,
    strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    Off,
    /// A zone, and nothing picked for it yet.
    Placed(Zone),
    On(Doing, Ground),
    /// Taken away: the next frame lets go of what is on the card.
    Leaving,
}

/// A demo in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    demo: Demo,
    strength: f32,
    centre: [f32; 3],
    radius: f32,
}

impl GateState for State {
    const INACTIVE: Self = State::Off;
}

/// A console line, read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Request {
    /// The name alone: what is there, and what is on?
    Tell,
    Off,
    Next,
    Do(Doing),
    Put(Zone),
}

impl State {
    fn asked(self, request: Request) -> State {
        match request {
            Request::Tell => self,
            Request::Off if self == State::Off => State::Off,
            Request::Off => State::Leaving,
            Request::Next => {
                let demo = if let State::On(Doing { demo, .. }, _) = self { demo.next() } else { Demo::ALL[0] };
                self.doing(Doing { demo, strength: 1.0 })
            }
            Request::Do(doing) => self.doing(doing),
            Request::Put(zone) => match self {
                State::On(doing, _) => State::On(doing, Ground::Put(zone)),
                _ => State::Placed(zone),
            },
        }
    }

    fn doing(self, doing: Doing) -> State {
        let ground = match self {
            State::Placed(zone) | State::On(_, Ground::Put(zone)) => Ground::Put(zone),
            // Another strength, or a word of its own. The same line once more is for where one stands now.
            State::On(before, taken) if before != doing && before.demo.name() == doing.demo.name() => taken,
            State::On(..) | State::Off | State::Leaving => Ground::Taken(Zone::HERE),
        };
        State::On(doing, ground)
    }

    /// A frame is seen from `stand`: a zone put "here" is there from now on.
    fn seen_from(self, stand: Stand) -> State {
        match self {
            State::Off | State::Leaving => self,
            State::Placed(zone) => State::Placed(zone.settled(stand)),
            State::On(doing, ground) => State::On(doing, ground.settled(stand)),
        }
    }

    /// What is drawn, once the zone has its place.
    fn shown(self) -> Option<Shown> {
        let State::On(Doing { demo, strength }, ground) = self else { return None };
        let zone = ground.zone();
        Some(Shown { demo, strength, centre: zone.middle(demo)?, radius: zone.radius })
    }

    fn describe(self, line: &mut Line) {
        match self {
            State::Off | State::Leaving => line.push("demo: off"),
            State::Placed(zone) => {
                line.push("demo: none picked yet (srp_demo next)");
                describe_zone(zone, Demo::Show, line);
            }
            State::On(Doing { demo, strength }, ground) => {
                line.push("demo: ");
                line.push(demo.name());
                line.push(demo.own_word());
                line.push(", strength ");
                line.fixed(strength, 2);
                match demo.place() {
                    Where::Zone(how) => {
                        describe_zone(ground.zone(), demo, line);
                        line.push("; ");
                        line.push(how);
                    }
                    Where::Home(_, place) => {
                        line.push("; only in Vector Laboratory, ");
                        line.push(place);
                    }
                }
            }
        }
    }
}

fn describe_zone(zone: Zone, demo: Demo, line: &mut Line) {
    line.push("; zone: ");
    line.fixed(zone.radius, 1);
    match zone.middle(demo) {
        Some(middle) => {
            line.push(" m around");
            line.point(middle, 2);
        }
        None if demo.ahead() > 0.0 => {
            line.push(" m, its middle ");
            line.fixed(demo.ahead() * zone.radius, 1);
            line.push(" m in front of you");
        }
        None => line.push(" m around where you are"),
    }
}

const DEMO: &CStr = c"srp_demo";
const ZONE: &CStr = c"srp_demo_zone";
/// The console looks a name up byte for byte: typed with the capitals on they are commands of their own.
const NAMES: [&CStr; 4] = [DEMO, ZONE, c"SRP_DEMO", c"SRP_DEMO_ZONE"];
static COMMANDS: [Command; 4] = [const { Command::new() }; 4];

/// The arguments of `srp_demo` and of `srp_demo_zone`, which take the same: nothing, `off`, `next`, a zone (`here` or
/// `at x y z`, maybe with a radius), or a demo's name, maybe with a strength and a word of its own.
fn request(text: &[u8]) -> Option<Request> {
    let mut words = text.split(u8::is_ascii_whitespace).filter(|word| !word.is_empty());
    let Some(first) = words.next() else { return Some(Request::Tell) };
    let is = |name: &str| first.eq_ignore_ascii_case(name.as_bytes());
    let request = if is("off") {
        Request::Off
    } else if is("next") {
        Request::Next
    } else if is("here") || is("at") {
        let mut coordinate = || words.next().and_then(number);
        let place = if is("here") { Place::Here } else { Place::At([coordinate()?, coordinate()?, coordinate()?]) };
        let radius = words.next().map_or(Some(RADIUS), number).filter(|radius| RADII.contains(radius))?;
        Request::Put(Zone { place, radius })
    } else {
        let named = Demo::ALL.into_iter().find(|demo| is(demo.name()))?;
        let (mut strength, mut own) = (None, None);
        for word in words.by_ref() {
            match number(word).filter(|typed| STRENGTHS.contains(typed)) {
                Some(typed) if strength.is_none() => strength = Some(typed),
                None if own.is_none() => own = Some(named.with(word)?),
                _ => return None,
            }
        }
        Request::Do(Doing { demo: own.unwrap_or(named), strength: strength.unwrap_or(1.0) })
    };
    words.next().is_none().then_some(request)
}

/// on_configs_loaded's start: the commands registered (once).
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    for (command, name) in COMMANDS.iter().zip(NAMES) {
        command.register(ctx.thread(), name, demo_zone_methods_vtable_handle());
    }
    Flow::Continue
}

fn say(thread: &Thread, write: impl FnOnce(&mut Line)) {
    let mut line = Line::new();
    write(&mut line);
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

fn list(thread: &Thread) {
    for demo in Demo::ALL {
        say(thread, |line| {
            line.push("srp_demo ");
            line.push(demo.name());
            line.push(demo.about());
        });
    }
    say(thread, |line| line.push("srp_demo next: the one after this. srp_demo off. A number after a name is its strength, 0.05 to 10"));
    say(thread, |line| line.push("srp_demo here 8: the zone is here for the next ones too, 8 m each way (0.5 to 200). srp_demo at x y z 8: there"));
}

/// The console executes `srp_demo` or `srp_demo_zone`: the line says what is on from now on.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, arguments: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let request = request(arguments.text().map_or(&[][..], CStr::to_bytes));
    if matches!(request, None | Some(Request::Tell)) {
        list(thread);
    }
    match request {
        Some(request) => {
            let state = STATE.transition(thread, |state| (state.asked(request), state.asked(request)));
            say(thread, |line| state.describe(line));
        }
        None => say(thread, |line| line.push("demo: not one of these, nothing is changed")),
    }
}

/// What a demo has of its own on the card (programs: shaders/demo.sh's bytecode of sm_4_0/demo/).
enum Art {
    Crumble(Crumble),
    Dark(Dark),
    Bent(Bent),
    Late {
        marks: Program,
        /// Where people really are (zone.h `demo_person`).
        people: [[f32; 4]; PLACES],
    },
    Fog(Fog),
    Field(Field),
    Lattice(Lattice),
    Patina(Patina),
    Show(Program),
}

/// zone.h's rows of the demo's own, from `demo_own` on.
type Own = [[f32; 4]; OWN];

fn own(first: &[[f32; 4]]) -> Own {
    let mut rows = [[0.0; 4]; OWN];
    rows[..first.len()].copy_from_slice(first);
    rows
}

impl Art {
    fn make(thread: &Thread, demo: Demo) -> Option<Art> {
        Some(match demo {
            Demo::Crumble => Art::Crumble(Crumble::make(thread)?),
            Demo::Dark => Art::Dark(Dark::make(thread)?),
            Demo::Bent(bend) => Art::Bent(Bent::make(thread, bend)?),
            Demo::Late(_) => Art::Late { marks: Program::make(thread, include_bytes!("demo_zone/late.ps.dxbc"))?, people: [[0.0; 4]; PLACES] },
            Demo::Fog => Art::Fog(Fog::make(thread)?),
            Demo::Field(_) => Art::Field(Field::make(thread)?),
            Demo::Orbit => Art::Lattice(Lattice::orbit(thread)?),
            Demo::Chladni => Art::Lattice(Lattice::chladni(thread)?),
            Demo::Wick | Demo::Strain | Demo::Etch | Demo::Pollen | Demo::Dew | Demo::Grain | Demo::Rill => Art::Patina(Patina::make(thread, demo)?),
            Demo::Show => Art::Show(Program::make(thread, include_bytes!("demo_zone/show.ps.dxbc"))?),
        })
    }

    /// Whether it is this demo's, whatever word of its own that is on with.
    fn is_of(&self, demo: Demo) -> bool {
        match (self, demo) {
            (Art::Lattice(grid), demo) => grid.is_of(demo),
            (Art::Patina(skin), demo) => skin.is_of(demo),
            (Art::Bent(bent), Demo::Bent(bend)) => bent.bend() == bend,
            (Art::Crumble(_), Demo::Crumble)
            | (Art::Dark(_), Demo::Dark)
            | (Art::Late { .. }, Demo::Late(_))
            | (Art::Fog(_), Demo::Fog)
            | (Art::Field(_), Demo::Field(_))
            | (Art::Show(_), Demo::Show) => true,
            _ => false,
        }
    }

    fn own(&mut self, shown: &Shown, seen: &Seen) -> Own {
        match self {
            Art::Lattice(grid) => grid.own(shown, seen),
            Art::Patina(skin) => skin.own(shown, seen.time),
            Art::Crumble(_) | Art::Dark(_) | Art::Show(_) => own(&[]),
            Art::Bent(bent) => own(&[bent.own(shown, seen)]),
            Art::Fog(fog) => own(&[fog.own()]),
            Art::Field(field) => {
                let [source, door_low, door_high, volumes] = field.rows();
                own(&[[0.0; 4], source, door_low, door_high, volumes])
            }
            Art::Late { people, .. } => {
                let mut rows = own(&[]);
                rows[1..].copy_from_slice(people);
                rows
            }
        }
    }
}

/// Maps without surface charts still need labels on these frames.
pub(crate) fn needs_materials(thread: &Thread) -> bool {
    matches!(STATE.read(thread), State::On(Doing { demo, .. }, _) if demo.on_materials())
}

fn illuminate(ctx: &Context<'_>, stage: &Stage<'_>, painting: &Painting<'_>, program: &Program, read: &[crate::vostok::demo_zone::View<'_>]) {
    if crate::glass_layer::lighting(ctx.thread()) {
        // Glass has its own depth, parameters and colour. Never read an opaque record behind it.
        painting.on_surfaces(program, Onto::Picture, read, stage, ctx, [None, None]);
    } else {
        crate::baked_ao::materials(ctx, |labels| painting.on_surfaces(program, Onto::Picture, read, stage, ctx, labels));
    }
}

/// The renderer's clock at a demo's first frame and at the last one.
struct Clock {
    began: f32,
    last: f32,
    frame: u32,
}

impl Clock {
    /// zone.h's rows.
    fn rows(&self, shown: &Shown, seen: &Seen, own: &Own) -> Rows {
        let Shown { strength, centre, radius, .. } = *shown;
        let [x, y, z] = centre;
        let [corner, across, down] = rays(&seen.view, &seen.projection);
        let [clip_x, clip_y, clip_w] = clip(&seen.view, &seen.projection);
        let [ex, ey, ez] = seen.eye;
        let (hands, sky) = (depth_of(&seen.projection, seen.hands), 0.98 * depth_of(&seen.projection, 1.0));
        let of_the_frame: [[f32; 4]; OF_THE_FRAME] = [
            [x, y, z, radius],
            [strength, shown.amount(seen.eye), seen.time - self.began, seen.time - self.last],
            [ex, ey, ez, 1.001 * hands],
            [corner[0], corner[1], corner[2], sky],
            [across[0], across[1], across[2], self.frame as f32],
            [down[0], down[1], down[2], 0.0],
            clip_x,
            clip_y,
            clip_w,
        ];
        let mut rows = [[0.0; 4]; ROWS];
        rows[..OF_THE_FRAME].copy_from_slice(&of_the_frame);
        rows[OF_THE_FRAME..].copy_from_slice(own);
        rows
    }
}

/// What the chosen demo has on the card, and its clock.
struct Showing {
    card: Card,
    art: Art,
    clock: Clock,
    /// Where this demo asked for the depth cube at the close of its last frame.
    lamp: Option<([f32; 3], f32)>,
}

impl Showing {
    fn make(thread: &Thread, demo: Demo, now: f32) -> Option<Showing> {
        Some(Showing {
            card: Card::make(thread, VERTEX)?,
            art: Art::make(thread, demo)?,
            clock: Clock { began: now, last: now, frame: 0 },
            lamp: None,
        })
    }

    /// Every pixel program reads the zone as this part of the frame sees it.
    fn tell(&mut self, ctx: &Context<'_>, shown: &Shown, seen: &Seen) {
        let own = self.art.own(shown, seen);
        let mut rows = self.clock.rows(shown, seen, &own);
        rows[5][3] = u8::from(crate::glass_layer::lighting(ctx.thread())) as f32;
        self.card.tell(ctx, &rows);
    }

    /// The end of the frame: the demo over the finished picture, unless it is in the frame already.
    fn finish(&mut self, ctx: &Context<'_>, shown: &Shown, seen: &Seen) -> Option<()> {
        let step = seen.time - self.clock.last;
        if let (Art::Field(field), Demo::Field(door)) = (&mut self.art, shown.demo) {
            field.follow(ctx, door, step)?;
        }
        if let Art::Late { people, .. } = &mut self.art {
            *people = late::marks(ctx.thread());
        }
        self.tell(ctx, shown, seen);
        self.lamp = shown.lamp();
        let Showing { card, art, clock, .. } = self;
        match art {
            Art::Dark(_) | Art::Fog(_) | Art::Lattice(_) | Art::Patina(_) => {}
            Art::Late { .. } if shown.demo == Demo::Late(Marks::None) => {}
            Art::Late { marks: program, .. } | Art::Show(program) => {
                let painting = Painting::begin(ctx, card)?;
                painting.draw(program, Onto::Picture, &[]);
                painting.show();
            }
            Art::Crumble(crumble) => {
                let painting = Painting::begin(ctx, card)?;
                let grains = crumble.step(ctx.thread(), &painting, shown.amount(seen.eye), step)?;
                painting.tell(ctx, &clock.rows(shown, seen, &own(&[grains])));
                crumble.paint(&painting);
                painting.show();
            }
            Art::Bent(bent) => {
                let painting = Painting::begin(ctx, card)?;
                bent.paint(ctx.thread(), &painting)?;
                painting.show();
            }
            Art::Field(field) => field.paint(ctx, card)?,
        }
        clock.last = seen.time;
        clock.frame += 1;
        Some(())
    }
}

/// The render thread's, while a demo is on.
static SHOWING: Lock<Option<ThreadBound<Showing>>> = Lock::new(None);

/// The frame being drawn, from its G-buffer to its finished picture, and what is shown in it all that time.
#[derive(Clone, Copy)]
struct Frame {
    seen: Seen,
    shown: Option<Shown>,
}

static FRAME: Lock<Option<Frame>> = Lock::new(None);

static REFUSED: Fault = Fault::new(c"demo: the render device refused a part of it; nothing is shown");

/// Runs `f` on what the shown demo has on the card, another's let go before; the demos go off when the device refuses a
/// part of it.
fn showing(thread: &Thread, demo: Demo, now: f32, f: impl FnOnce(&mut Showing) -> Option<()>) {
    let done = SHOWING.with(thread, |slot| {
        let kept = slot.take().and_then(|kept| kept.into_inner(thread).ok()).filter(|kept| kept.art.is_of(demo));
        let mut kept = kept.or_else(|| Showing::make(thread, demo, now))?;
        f(&mut kept)?;
        *slot = Some(ThreadBound::new(thread, kept));
        Some(())
    });
    if done.is_none() {
        REFUSED.tell(thread);
        STATE.transition(thread, |_| (State::Leaving, ()));
    }
}

/// `gbuffer.targets_set`, once a frame that has a scene, on the render thread: from here on its programs read the zone.
pub fn on_stages(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mut seen) = Seen::at_stages(ctx) else { return Flow::Continue };
    late::seen_from(thread, seen.eye);
    let stand = Stand { eye: seen.eye, look: level(seen.look()) };
    let shown = STATE.transition(thread, |state| (state.seen_from(stand), state.seen_from(stand).shown()));
    let shown = shown.filter(|shown| shown.demo.at_home(thread));
    if let Some(shown) = shown {
        let cadence = shown.demo.on_materials().then(|| crate::capture::burst_step(thread)).flatten();
        showing(thread, shown.demo, seen.time, |showing| {
            // Only our local copy of the render time follows a capture burst.
            // Saving a PNG must not advance or reset the field in the next frame.
            if let Some(step) = cadence {
                seen.time = showing.clock.last + step;
            }
            showing.tell(ctx, &shown, &seen);
            Some(())
        });
    }
    // A frame that has a scene is where the stationary lamp can be removed.
    FRAME.with(thread, |frame| *frame = Some(Frame { seen, shown }));
    Flow::Continue
}

/// `glass_layer.stage_done`, after each of a frame's stages, on the render thread: the light and fog passes.
pub fn on_stage_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(Frame { shown: Some(shown), .. }) = FRAME.with(ctx.thread(), |frame| *frame) else { return Flow::Continue };
    let slot = glass_layer::slot_done(ctx);
    match shown.demo {
        demo if demo.uses_lamp() => {
            if let Some(moment) = dark::moment(slot) {
                light_scene(ctx, moment);
            }
        }
        Demo::Fog => {
            if let Some(part) = fog_draw::part(slot) {
                within(ctx, |Showing { card, art, clock, .. }, stage, seen| {
                    let Art::Fog(fog) = art else { return Some(()) };
                    if part == Part::Light {
                        fog.flow(ctx, seen.time - clock.last, seen.eye, clock.frame == 0);
                    }
                    fog.draw(ctx, card, stage, part)
                });
            }
        }
        _ => {}
    }
    Flow::Continue
}

/// The glass layer's run over the frame's see-through glass has summed the light on it (patch 447's
/// `glass_layer.stage_done`). Change the light on the glass in the same way as on the opaque surfaces.
pub fn on_glass_lit(ctx: &Context<'_>, part: Rect) {
    light_scene(ctx, Moment::Glass(part));
}

/// For a polariser, light from the room behind the pane must pass
/// through the same filter. It arrives only at the layer composite.
pub fn on_glass_laid<'a>(ctx: &Context<'_>, part: Rect, panes: impl FnOnce() -> crate::vostok::demo_zone::View<'a>) {
    if !matches!(STATE.read(ctx.thread()), State::On(Doing { demo: Demo::Strain, .. }, _)) {
        return;
    }
    within(ctx, |showing, stage, _| match &mut showing.art {
        Art::Patina(skin) => skin.transmit(ctx, &mut showing.card, stage, Moment::Glass(part), panes()),
        _ => Some(()),
    });
}

fn light_scene(ctx: &Context<'_>, moment: Moment) {
    within(ctx, |Showing { card, art, .. }, stage, seen| match art {
        Art::Dark(dark) => dark.draw(ctx, card, stage, moment),
        Art::Lattice(grid) => grid.draw(ctx, card, stage, moment, seen.time),
        Art::Patina(skin) => skin.draw(ctx, card, stage, moment, seen.time),
        _ => Some(()),
    });
}

/// `draw` on what the frame's demo has on the card, a stage of the frame done: the zone told as that stage sees it.
fn within(ctx: &Context<'_>, draw: impl FnOnce(&mut Showing, &Stage<'_>, &Seen) -> Option<()>) {
    let thread = ctx.thread();
    let Some(Frame { seen, shown: Some(shown) }) = FRAME.with(thread, |frame| *frame) else { return };
    let Some(stage) = Stage::done(ctx) else { return };
    let seen = seen.at_stage(&stage);
    showing(thread, shown.demo, seen.time, |showing| {
        // The engine adds or moves the lamp between frames. Never use maps of the old position.
        if showing.lamp != shown.lamp() {
            return Some(());
        }
        showing.tell(ctx, &shown, &seen);
        draw(showing, &stage, &seen)
    });
}

/// `render.flash_ui`, once a frame, one without a scene too, on the render thread: the demo's draws over the finished
/// picture, or the end of what it had.
pub fn on_picture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let leaving = STATE.read(thread) == State::Leaving;
    if leaving {
        drop(SHOWING.with(thread, Option::take));
        late::forget(thread);
        field::forget(thread);
        // Asked for again meanwhile: it stays.
        STATE.transition(thread, |state| (if state == State::Leaving { State::Off } else { state }, ()));
    }
    let Some(Frame { seen, shown }) = FRAME.with(thread, Option::take) else { return Flow::Continue };
    let Some(seen) = seen.at_end(ctx) else { return Flow::Continue };
    let shown = shown.filter(|_| !leaving);
    late::frame_shown(thread);
    if demo_lamp::keep(ctx, shown.and_then(Shown::lamp)) {
        log::line(&[Piece::Text("demo: the shadow lamp put in the scene")]);
    }
    if let Some(shown) = shown {
        showing(thread, shown.demo, seen.time, |showing| showing.finish(ctx, &shown, &seen));
    }
    Flow::Continue
}

/// `game.tick`, on the game's thread: the room field's file.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    field::on_tick(ctx.thread());
    Flow::Continue
}

pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    field::on_loaded(&results, tag);
}

/// `game_world.after_move`, once a frame on the game's thread: where the players are, for the fog.
pub fn on_moved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    fog_draw::on_moved(ctx);
    Flow::Continue
}

/// player::mt_draw's three sites, for each person of the match: the late light's.
pub fn on_cull(ctx: &mut Context<'_>) -> Flow<DemoZoneOnCullExit> {
    late::on_cull(ctx)
}

pub fn on_bones(ctx: &mut Context<'_>) -> Flow<NoExit> {
    late::on_bones(ctx)
}

pub fn on_post_bones(ctx: &mut Context<'_>) -> Flow<DemoZoneOnPostBonesExit> {
    late::on_post_bones(ctx)
}

impl Shown {
    fn lamp(self) -> Option<([f32; 3], f32)> {
        self.demo.uses_lamp().then_some((self.centre, self.radius))
    }

    /// zone.h's `demo_amount`: how much of the zone there is at a place.
    fn amount(&self, at: [f32; 3]) -> f32 {
        let away = sqrt((0..3).map(|k| (at[k] - self.centre[k]) * (at[k] - self.centre[k])).sum());
        let inside = ((self.radius - away) / (self.radius * FADE)).clamp(0.0, 1.0);
        self.strength * inside * inside * (3.0 - 2.0 * inside)
    }
}

/// From this slope of a look on (its sine) it is one up or down a shaft.
const STEEP: f32 = 0.8;

/// The level way of a look, straight up or down for a steep one.
fn level([x, y, z]: [f32; 3]) -> [f32; 3] {
    if y.abs() > STEEP {
        return [0.0, if y > 0.0 { 1.0 } else { -1.0 }, 0.0];
    }
    let length = sqrt(x * x + z * z);
    [x / length, 0.0, z / length]
}

/// The view depth, metres, of a value of the depth buffer.
fn depth_of(projection: &[f32; 16], value: f32) -> f32 {
    -projection[14] / (projection[10] - value)
}

/// The way the eye looks through the picture's top left corner, as long as a view depth of 1 m, and what is added to it
/// from there to the right edge and to the bottom.
fn rays(view: &[f32; 16], projection: &[f32; 16]) -> [[f32; 3]; 3] {
    let axis = |column: usize| [view[column], view[4 + column], view[8 + column]];
    let (right, up, forward) = (axis(0), axis(1), axis(2));
    let (left, top) = ((-1.0 - projection[8]) / projection[0], (1.0 - projection[9]) / projection[5]);
    [
        core::array::from_fn(|k| forward[k] + left * right[k] + top * up[k]),
        right.map(|r| r * 2.0 / projection[0]),
        up.map(|u| u * -2.0 / projection[5]),
    ]
}

/// What a place of the world (x, y, z, 1) is multiplied with for its clip x, y and w.
fn clip(view: &[f32; 16], projection: &[f32; 16]) -> [[f32; 4]; 3] {
    [0, 1, 3].map(|column| core::array::from_fn(|row| (0..4).map(|k| view[row * 4 + k] * projection[k * 4 + column]).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOING: Doing = Doing { demo: Demo::Show, strength: 1.0 };

    fn doing(demo: Demo, strength: f32) -> Option<Request> {
        Some(Request::Do(Doing { demo, strength }))
    }

    #[test]
    fn a_line_in_any_case_is_one_request() {
        assert_eq!(request(b""), Some(Request::Tell));
        assert_eq!(request(b" OFF "), Some(Request::Off));
        assert_eq!(request(b"Next"), Some(Request::Next));
        assert_eq!(request(b"Show"), Some(Request::Do(DOING)));
        assert_eq!(request(b"show 0.5"), doing(Demo::Show, 0.5));
        assert_eq!(request(b"CRUMBLE 3"), doing(Demo::Crumble, 3.0));
        assert_eq!(request(b"DARK 2"), doing(Demo::Dark, 2.0));
        assert_eq!(request(b"BENT-away"), doing(Demo::Bent(Bend::Away), 1.0));
        assert_eq!(request(b"fog 2"), doing(Demo::Fog, 2.0));
        assert_eq!(request(b"here"), Some(Request::Put(Zone::HERE)));
        assert_eq!(request(b"HERE 12"), Some(Request::Put(Zone { place: Place::Here, radius: 12.0 })));
        assert_eq!(request(b"at 1 -2.5 3 4"), Some(Request::Put(Zone { place: Place::At([1.0, -2.5, 3.0]), radius: 4.0 })));
        // A strength and a word of its own, in either order.
        for line in [&b"LATE 1.5 GHOST"[..], b"late ghost 1.5"] {
            assert_eq!(request(line), doing(Demo::Late(Marks::Ghost), 1.5), "{line:?}");
        }
        for line in [&b"field closed 0.5"[..], b"FIELD 0.5 SHUT"] {
            assert_eq!(request(line), doing(Demo::Field(Door::Shut), 0.5), "{line:?}");
        }
        assert_eq!(request(b"field"), doing(Demo::Field(Door::Open), 1.0));
        for line in [
            &b"nothing"[..], b"8", b"show 0", b"show 1 2", b"show x", b"off now", b"next 2", b"show ghost", b"late 2 2", b"field open shut",
            b"here 0", b"here 1 2", b"at 1 2", b"here ghost",
        ] {
            assert_eq!(request(line), None, "{line:?}");
        }
    }

    /// Somebody who looks along x.
    fn from(x: f32) -> Stand {
        Stand { eye: [x, 2.0, 3.0], look: [1.0, 0.0, 0.0] }
    }

    fn centre(state: State) -> [f32; 3] {
        state.shown().unwrap().centre
    }

    #[test]
    fn every_demo_is_picked_by_its_name_and_next_goes_through_them() {
        for demo in Demo::ALL {
            assert_eq!(request(demo.name().as_bytes()), doing(demo, 1.0));
        }
        let mut state = State::Off;
        for demo in &Demo::ALL[..Demo::TOUR] {
            state = state.asked(Request::Next);
            assert_eq!(state, State::On(Doing { demo: *demo, strength: 1.0 }, Ground::Taken(Zone::HERE)));
        }
        let first = State::Off.asked(Request::Next);
        assert_eq!(state.asked(Request::Next), first);
        let after = |demo, strength| State::Off.asked(doing(demo, strength).unwrap()).asked(Request::Next);
        assert_eq!(after(Demo::Late(Marks::Ghost), 2.0), after(Demo::Late(Marks::None), 1.0));
        assert_eq!(after(Demo::Bent(Bend::Away), 1.0), first, "left out, and goes on from the first");
    }

    #[test]
    fn a_zone_stays_where_it_was_put() {
        let put = State::Off.asked(Request::Put(Zone::HERE));
        assert_eq!(put.seen_from(from(1.0)).shown(), None, "nothing is picked for it");
        let there = put.seen_from(from(1.0)).asked(Request::Do(DOING)).seen_from(from(4.0));
        assert_eq!(there.shown(), Some(Shown { demo: Demo::Show, strength: 1.0, centre: [1.0, 2.0, 3.0], radius: RADIUS }));
        // For another demo too, until it is put elsewhere.
        assert_eq!(centre(there.asked(doing(Demo::Dark, 2.0).unwrap()).seen_from(from(5.0))), [1.0, 2.0, 3.0]);
        assert_eq!(centre(there.asked(Request::Put(Zone::HERE)).seen_from(from(5.0))), [5.0, 2.0, 3.0]);
        assert_eq!(centre(there.asked(request(b"at 1 1 1").unwrap())), [1.0; 3]);
        assert_eq!([there.asked(Request::Off), State::Off.asked(Request::Off)], [State::Leaving, State::Off]);
        assert_eq!(State::Leaving.asked(Request::Do(DOING)), State::Off.asked(Request::Do(DOING)));
    }

    #[test]
    fn where_none_was_put_each_demo_is_where_it_was_picked() {
        let on = State::Off.asked(Request::Do(DOING)).seen_from(from(1.0));
        assert_eq!(centre(on.seen_from(from(4.0))), [1.0, 2.0, 3.0]);
        assert_eq!(centre(on.asked(doing(Demo::Show, 2.0).unwrap()).seen_from(from(4.0))), [1.0, 2.0, 3.0], "another strength");
        assert_eq!(centre(on.asked(Request::Do(DOING)).seen_from(from(4.0))), [4.0, 2.0, 3.0], "the same line again");
        assert_eq!(centre(on.asked(doing(Demo::Dark, 1.0).unwrap()).seen_from(from(4.0))), [4.0, 2.0, 3.0]);
    }

    #[test]
    fn what_is_seen_from_outside_is_put_in_front_of_one() {
        let middle = |demo| centre(State::Off.asked(request(b"here 5").unwrap()).seen_from(from(1.0)).asked(doing(demo, 1.0).unwrap()));
        assert_eq!(middle(Demo::Dark), [1.0, 2.0, 3.0]);
        assert_eq!(middle(Demo::Bent(Bend::Towards)), [4.0, 2.0, 3.0]);
        assert_eq!(middle(Demo::Bent(Bend::Deep)), [6.0, 2.0, 3.0]);
    }

    #[test]
    fn the_material_demos_share_a_zone_and_a_probe() {
        let mut state = State::Off.asked(request(b"here 8").unwrap()).seen_from(from(1.0));
        for demo in Demo::ALL.into_iter().filter(|d| d.on_materials()) {
            state = state.asked(doing(demo, 1.5).unwrap()).seen_from(from(12.0));
            let shown = state.shown().unwrap();
            assert_eq!(shown.centre, [7.0, 2.0, 3.0]);
            let lamp = Some((shown.centre, 8.0));
            assert_eq!(shown.lamp(), lamp);
            let moved = state.asked(request(b"at 2 3 4 6").unwrap()).shown().unwrap();
            assert_eq!(moved.centre, [2.0, 3.0, 4.0]);
            assert_eq!(moved.lamp(), lamp.map(|_| (moved.centre, 6.0)));
        }
    }

    #[test]
    fn a_corridor_is_level_and_a_shaft_upright() {
        assert_eq!(level([0.6, 0.0, 0.8]), [0.6, 0.0, 0.8]);
        let [x, y, z] = level([0.3, -0.5, 0.812]);
        assert!(y == 0.0 && (x * x + z * z - 1.0).abs() < 1e-6 && (z / x - 0.812 / 0.3).abs() < 1e-4);
        assert_eq!([level([0.1, 0.99, 0.1]), level([0.1, -0.99, 0.1])], [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]]);
    }

    #[test]
    fn the_answer_says_what_is_on() {
        let says = |state: State| {
            let mut line = Line::new();
            state.describe(&mut line);
            line.text().to_string()
        };
        assert_eq!(says(State::Off), "demo: off");
        let placed = State::Off.asked(Request::Put(Zone::HERE));
        assert_eq!(says(placed), "demo: none picked yet (srp_demo next); zone: 8.0 m around where you are");
        let on = placed.asked(Request::Do(DOING)).seen_from(from(1.5));
        assert_eq!(says(on), "demo: show, strength 1.00; zone: 8.0 m around 1.50 2.00 3.00; walk through it");
        assert_eq!(
            says(State::Off.asked(request(b"bent").unwrap())),
            "demo: bent, strength 1.00; zone: 8.0 m, its middle 4.8 m in front of you; look at it, and walk round it"
        );
        assert_eq!(
            says(placed.asked(doing(Demo::Field(Door::Shut), 2.0).unwrap())),
            "demo: field shut, strength 2.00; only in Vector Laboratory, the room with the two pressure chambers"
        );
    }

    #[test]
    fn the_zone_comes_in_from_its_edge() {
        let shown = Shown { demo: Demo::Show, strength: 2.0, centre: [10.0, 0.0, 0.0], radius: 8.0 };
        let at = |x: f32| shown.amount([10.0 + x, 0.0, 0.0]);
        assert_eq!([at(0.0), at(6.0), at(8.0), at(9.0)], [2.0, 2.0, 0.0, 0.0]);
        assert!((at(7.0) - 1.0).abs() < 1e-6);
    }

    /// A view from (3, 1, -2) turned a quarter to +x, jittered.
    fn view() -> ([f32; 16], [f32; 16], [f32; 3]) {
        let eye = [3.0, 1.0, -2.0];
        let view = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, eye[2], -eye[1], -eye[0], 1.0];
        let (near, far) = (0.1, 1500.0);
        let depth = far / (far - near);
        let projection = [0.75, 0.0, 0.0, 0.0, 0.0, 1.3, 0.0, 0.0, 0.002, -0.001, depth, 1.0, 0.0, 0.0, -near * depth, 0.0];
        (view, projection, eye)
    }

    #[test]
    fn a_pixel_finds_its_place_in_the_world_and_back() {
        let (view, projection, eye) = view();
        let world = [9.0, 2.5, -4.0, 1.0f32];
        let dot = |row: &[f32; 4]| (0..4).map(|k| row[k] * world[k]).sum::<f32>();
        let [x, y, w] = clip(&view, &projection).map(|row| dot(&row));
        let uv = [x / w * 0.5 + 0.5, y / w * -0.5 + 0.5];
        let [corner, across, down] = rays(&view, &projection);
        for k in 0..3 {
            let there = eye[k] + w * (corner[k] + uv[0] * across[k] + uv[1] * down[k]);
            assert!((there - world[k]).abs() < 1e-4, "{k}: {there}");
        }
        assert!((w - 6.0).abs() < 1e-5);
    }

    #[test]
    fn the_first_person_ends_before_the_world() {
        let (_, projection, _) = view();
        assert!((depth_of(&projection, 0.0) - 0.1).abs() < 1e-5);
        assert!((depth_of(&projection, 0.12) - 0.1 / 0.88).abs() < 1e-4);
    }
}
