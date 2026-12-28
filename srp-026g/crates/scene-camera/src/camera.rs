//! The camera of one game from frame to frame: the black's ease, the man it follows, and when it cuts.
//!
//! The rule says what the players see; a game gets there by its own frames. A black comes over the picture that
//! was, and the camera changes its place for the next shot only once that black is whole. A game that comes in
//! while a scene runs is at once where the others are.

use mission_rule::tables::Tables;
use mission_rule::{FADE_MS, Mix, Place, ShotRow, View};
use ragdoll::math::Vec3;

use crate::follow::{Followed, follow};
use crate::optics::{Light, Optics, breathe, light, optics};
use crate::picture::Framed;
use crate::pose::{Man, Moment, Pose, at};

/// How long the sounds take from one mix to another, at the most.
const MIX_MS: f32 = 800.0;
/// A camera by a man that a wall is behind comes so near to the wall, and never nearer to his head than this.
const OFF_A_WALL_M: f32 = 0.2;
const OFF_HIS_HEAD_M: f32 = 0.6;
/// How long it takes back out when the wall is behind it no more.
const BACK_OUT_MS: f32 = 600.0;
/// So soon a black is whole with which the players are taken out of their own pictures: they have no controls from its
/// first moment on. Every other black takes [`FADE_MS`].
pub const QUICK_FADE_MS: u32 = 250;

/// What this game's picture is while a scene runs, or fades out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    at_ms: u32,
    black: f32,
    shown: Option<Shown>,
    cut: bool,
    eyes: bool,
    /// The black that there is began the hold, and comes in [`QUICK_FADE_MS`].
    quick: bool,
    /// The players are held; false while what was of the last hold fades out.
    held: bool,
    /// Where the camera of the table's next shot would stand now: what is near it is asked for before the cut.
    ahead: Option<Vec3>,
    /// How loud the music and the world are, each 0 to 1.
    mix: [f32; 2],
}

/// A shot's picture, and the men it is taken by as the camera follows them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    shot: ShotRow,
    followed: Option<Followed>,
    looked_at: Option<Followed>,
    pose: Pose,
    optics: Option<Optics>,
    light: Option<Light>,
    mix: Mix,
    /// The share of the way from the man to the camera's own place that a wall leaves it.
    clear: f32,
    /// Whether the camera keeps by a man.
    by_a_man: bool,
}

impl Camera {
    /// The camera at the world's time `now`, after `before` at the last frame. `held`: what the rule has the players
    /// see and since when. `man`: who is at a place. None once there is nothing of a scene to draw.
    pub fn step(
        before: Option<Camera>,
        held: Option<(View, u32)>,
        tables: &Tables,
        now: u32,
        man: impl Fn(Place) -> Option<Man>,
    ) -> Option<Camera> {
        let (view, since) = held.unwrap_or((View::OWN, now));
        let gone = now.saturating_sub(since);
        let passed = before.map_or(0, |camera| now.saturating_sub(camera.at_ms));
        let begins = held.is_some() && before.is_none_or(|camera| !camera.held);
        let quick = view.black && (begins || before.is_some_and(|camera| camera.quick));
        let fade_ms = if quick { QUICK_FADE_MS } else { FADE_MS };
        let fade = |ms: u32| ms as f32 / fade_ms as f32;
        // a black runs from when it was ordered, however long the last frame took; once they are free again nothing
        // says since when
        let fading = fade(if held.is_some() { passed.min(gone) } else { passed });
        let black = match before {
            Some(camera) if view.black => camera.black + fading,
            Some(camera) => camera.black - fading,
            // a game that comes in is as far as the others
            None if view.black => fade(gone),
            None => 0.0,
        };
        let black = black.clamp(0.0, 1.0);
        let last = before.and_then(|camera| camera.shown);
        let showing = view.shot.filter(|_| !view.black || black >= 1.0);
        let shown = match showing {
            Some(showing) => {
                // a shot that waits behind the black is at its beginning
                let gone = if view.black { 0 } else { gone };
                let when = Moment { gone_ms: gone, lasts_ms: showing.lasts.ms() };
                let same = last.filter(|last| last.shot == showing.shot);
                // a man whom the shot before had too is followed on over the cut
                let track = |place: Option<Place>, old: Option<Followed>| {
                    follow(old, place.and_then(&man), passed)
                };
                let followed = track(showing.men.followed, same.and_then(|last| last.followed));
                let looked_at = track(showing.men.looked_at, same.and_then(|last| last.looked_at));
                let [one, other] = [followed, looked_at].map(|one| one.map(|one| one.man));
                tables.shot(showing.shot).and_then(|shot| {
                    let pose = at(&shot, tables, when, one, other)?;
                    Some(Shown {
                        shot: showing.shot,
                        followed,
                        looked_at,
                        optics: optics(&shot, tables, when, &pose, one, other),
                        light: light(&shot, tables, when, one, other),
                        mix: shot.film.mix,
                        clear: same.map_or(1.0, |last| last.clear),
                        by_a_man: shot.follows_a_man() && matches!(shot.eye, mission_rule::Eye::By(_)),
                        pose: breathe(&shot, pose, now, one, other),
                    })
                })
            }
            // The black comes over what was, and behind the whole black the camera goes home: the change from the body seen
            // from outside to the player's own eyes is not seen, whatever follows (a shot through the eyes, or the end).
            None if view.black && black < 1.0 => last,
            None => None,
        };
        let cut = shown.is_some_and(|shown| last.is_none_or(|last| last.shot != shown.shot));
        // the rows of a scene stand in order; a man of the next shot is taken for who is there in this one
        let ahead = showing.zip(shown).and_then(|(showing, shown)| {
            let next = tables.shot(ShotRow::new(showing.shot.get() + 1)?)?;
            let [one, other] = [shown.followed, shown.looked_at].map(|one| one.map(|one| one.man));
            at(&next, tables, Moment { gone_ms: 0, lasts_ms: showing.lasts.ms() }, one, other).map(|pose| pose.eye)
        });
        let wanted = loudness(shown.map_or(Mix::AS_IT_IS, |shown| shown.mix));
        let mut mix = before.map_or(loudness(Mix::AS_IT_IS), |camera| camera.mix);
        let change = passed as f32 / MIX_MS;
        for (part, wanted) in mix.iter_mut().zip(wanted) {
            *part += (wanted - *part).clamp(-change, change);
        }
        // the sounds are given back softly, so the camera is kept until they are
        let faded = black > 0.0 || mix != loudness(Mix::AS_IT_IS);
        (held.is_some() || faded).then_some(Camera { at_ms: now, black, shown, cut, eyes: view.eyes, quick, held: held.is_some(), ahead, mix })
    }

    /// How sharp the picture is; none where all of it is.
    pub fn optics(&self) -> Option<Optics> {
        self.shown.and_then(|shown| shown.optics)
    }

    /// The lamp of the shot that is shown.
    pub fn light(&self) -> Option<Light> {
        self.shown.and_then(|shown| shown.light)
    }

    /// The camera and what is seen through it, for the picture's own pass.
    pub fn framed(&self) -> Option<Framed> {
        self.shown.map(|shown| Framed {
            shot: shown.shot,
            eye: shown.pose.eye,
            forward: shown.pose.forward,
            optics: shown.optics,
            light: shown.light,
        })
    }

    /// Where the next shot's camera would stand.
    pub fn ahead(&self) -> Option<Vec3> {
        self.ahead
    }

    /// How loud the music and the world are now, each 0 to 1 of what the player has set.
    pub fn mix(&self) -> [f32; 2] {
        self.mix
    }

    /// Keeps a camera that goes with a man out of the walls. `ray`: how far along the straight way from the first
    /// place to the second something solid stands, as a share of it. It goes in at once and comes back out softly.
    pub fn keep_clear(&mut self, before: Option<Camera>, ray: impl FnOnce(Vec3, Vec3) -> Option<f32>) {
        let passed = before.map_or(0, |camera| self.at_ms.saturating_sub(camera.at_ms));
        let cut = self.cut;
        let Some(shown) = self.shown.as_mut() else { return };
        let man = shown.followed.filter(|_| shown.by_a_man);
        let Some(head) = man.map(|one| one.man.eyes_at()) else { return };
        let way = shown.pose.eye - head;
        let length = way.length();
        if length <= OFF_HIS_HEAD_M {
            return;
        }
        let free = ray(head, shown.pose.eye).map_or(1.0, |share| {
            ((share * length - OFF_A_WALL_M).max(OFF_HIS_HEAD_M) / length).min(1.0)
        });
        let out = 1.0 - ragdoll::math::exp_neg(passed as f32 / BACK_OUT_MS);
        shown.clear = if cut || free < shown.clear { free } else { shown.clear + (free - shown.clear) * out };
        shown.pose.eye = head + way * shown.clear;
    }

    /// How black the picture is, 0 to 1.
    /// The row of the shot that is shown; none while the camera is not a shot's.
    pub fn shot(&self) -> Option<ShotRow> {
        self.pose().and(self.shown.map(|shown| shown.shot))
    }

    pub fn black(&self) -> f32 {
        self.black
    }

    /// Where the camera is; none while each player has his own picture.
    pub fn pose(&self) -> Option<Pose> {
        self.shown.map(|shown| shown.pose)
    }

    /// Whether the scene is seen through each player's own eyes now: no camera, and the scene's picture still.
    pub fn through_eyes(&self) -> bool {
        self.eyes
    }

    /// Whether the players are held by a scene (even during `Camera::Own` before a shot/black starts).
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Whether the camera has gone to another shot at this frame: what carries over from the picture before is to
    /// be forgotten.
    pub fn cut(&self) -> bool {
        self.cut
    }
}

fn loudness(mix: Mix) -> [f32; 2] {
    [mix.music, mix.world].map(|part| f32::from(part) / f32::from(Mix::MOST))
}

#[cfg(test)]
mod tests;
