//! What a man of a mission's group makes of a mate who dies: he hears his cry, sees him fall, or finds him where he lies. A man whom
//! nobody saw or heard die is at his post for his group until then ([`Group::known`]).

use mapdata::Vec3;

use super::super::super::alert::{Event, Eyes, GroupEvent, Known, Noise, Shot, Sign, SignKind, Time, Where};
use super::super::super::sense::Senses;
use super::super::super::view::{Place, PlaceView};
use super::super::Due;
use super::Watch;

/// A man of a group who died, and where he lies: for as long as the match lasts, whatever becomes of his body in the games.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fallen {
    man: Place,
    at: Vec3,
}

/// In metres over the place where a man died: the middle of him as he falls, and as he lies.
const FALLS_AT: f32 = 1.0;
const LIES_AT: f32 = 0.3;

impl Watch {
    /// One of its men died there.
    pub(crate) fn falls(&mut self, man: Place, at: Vec3, died: u32, to: Shot) {
        self.group.step(Time::of_clock(died), GroupEvent::Fell { man, to }, &self.numbers);
        self.fallen.push(Fallen { man, at });
    }
}

/// What a man of the group who sees by `eyes` learns of his mates' deaths in this think. `has_heard`: of how many of them he had news.
pub(super) fn events(due: &Due, eyes: Option<&Eyes>, watch: &Watch, has_heard: &mut usize) -> Vec<Event> {
    let news_from = std::mem::replace(has_heard, watch.fallen.len());
    let sees = Sees { due, senses: Senses::by(eyes, due.tuning) };
    let of_one = |(nth, fallen): (usize, &Fallen)| {
        let is_news = nth >= news_from;
        if fallen.man == due.me.place {
            return None;
        }
        if watch.group.known(fallen.man) == Some(Known::Dead) {
            return is_news.then_some(Event::Dead(fallen.man));
        }
        let kind = if is_news && due.me.feet.distance_xz(fallen.at) <= due.tuning.alert.hears.cry_m.get() {
            SignKind::Heard(Noise::Cry(fallen.man))
        } else if is_news && sees.him_fall(fallen) {
            SignKind::MateFell(fallen.man)
        } else if sees.him_lie(fallen) {
            SignKind::Body(fallen.man)
        } else {
            return None;
        };
        Some(Event::Sign(Sign { kind, at: Where::At(fallen.at), time: Time::of_clock(due.now) }))
    };
    watch.fallen.iter().enumerate().filter_map(of_one).collect()
}

/// What a man can see of a mate at his death and after it.
struct Sees<'a> {
    due: &'a Due<'a>,
    senses: Senses,
}

impl Sees<'_> {
    /// As far as he sees any man.
    fn him_fall(&self, fallen: &Fallen) -> bool {
        let Some(him) = self.due.view.place(fallen.man) else {
            return false;
        };
        self.senses.reach(self.due.me, &PlaceView { feet: fallen.at, ..him.clone() }) && self.in_clear_line(fallen.at, FALLS_AT)
    }

    /// A man who lies there does not move: he is seen only near by, and in grass nearer still.
    fn him_lie(&self, fallen: &Fallen) -> bool {
        let Due { me, tactics, tuning, .. } = *self.due;
        let bodies = &tuning.alert.bodies;
        let away = me.feet.distance_xz(fallen.at);
        away <= bodies.seen_m.get()
            && self.him_fall(fallen)
            && self.in_clear_line(fallen.at, LIES_AT)
            && (away <= bodies.seen_in_grass_m.get() || tactics.leaves.hidden(me.eye(), fallen.at, true) < bodies.grass_hides.get())
    }

    fn in_clear_line(&self, at: Vec3, up: f32) -> bool {
        let Due { view, me, tactics, tuning, .. } = *self.due;
        let (eye, him) = (me.eye(), at + Vec3::new(0.0, up, 0.0));
        !view.smoke.veil(view.clock, &tuning.smoke).hides(eye, him) && tactics.world.sight.visible(eye, him)
    }
}
