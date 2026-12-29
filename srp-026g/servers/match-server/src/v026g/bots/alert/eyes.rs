//! How a man who neither searches nor fights sees ([`Eyes`]), and how long he takes to be sure of somebody. Whoever searches or fights
//! sees as every bot does.

use std::time::Duration;

use mapdata::Vec3;
use mission::shared::{Heeds, Profile};
use mission::words::{Alert, Bracket, OpensFire, ArtefactWhen};

use super::super::tuning::{EyesTuning, Metres, Positive, SkillBracket};
use super::Where;

/// The skill of a man whom a mission's author gave one of his own: the bracket he fights in, and whether the match's dial moves him
/// inside it. A man of it starts at its start, and the dial moves him by as much as it has moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ManSkill {
    pub(crate) bracket: SkillBracket,
    pub(crate) dialled: bool,
}

/// What an author may say of a kind of man: how he senses, whether his group stands on guard, and how he holds his post.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Kind {
    /// How far he sees straight ahead; none: as far as any man.
    pub(crate) ahead_m: Option<Metres>,
    /// A factor on every time he needs to be sure.
    pub(crate) notice: Positive,
    /// His group is on guard from the beginning.
    pub(crate) starts_wary: bool,
    /// How far he goes from his post for anything that calls him away; none: as far as it takes.
    pub(crate) leaves_post: Option<Metres>,
    /// He comes when his group is raised. Else he holds his post and faces the place.
    pub(crate) runs_to_alarm: bool,
    /// He goes with the players and holds his fire until they fight. It says nothing of a man who goes by an alarm.
    pub(crate) fires_with_players: bool,
    /// How well he fights; none: as the bots of his side.
    pub(crate) skill: Option<ManSkill>,
    /// How long a turn takes him while he is calm, seconds; none: as any man.
    pub(crate) calm_turn_s: Option<Positive>,
    /// Whether he presses the spot key: a man of a mission only if he is the players' friend and his kind says so.
    pub(crate) spots: bool,
    /// At a foe behind cover he throws a grenade before he fires.
    pub(crate) grenade_first: bool,
    /// What he notices while he stands, and whether he ducks; of a friend of the players.
    pub(crate) heeds: Heeds,
    /// When he fires the artefact that he carries; none for a man who has none.
    pub(crate) artefact: Option<ArtefactWhen>,
    /// He looks through night vision (his group's).
    pub(crate) night_vision: bool,
    /// Factor on his aim error and wander while shooting (1.0: unchanged).
    pub(crate) aim_spread: Positive,
    /// Factor on his life's aim skill (1.0: unchanged).
    pub(crate) aim_skill_scale: Positive,
    /// Brief first-shot panic bloom (`1.45x` aim spread for 1.2 s after taking a hit): mission enemies only.
    pub(crate) panic_bloom: bool,
}

impl Kind {
    /// One of whom nothing is said.
    pub(crate) const ANY_MAN: Self = Self {
        ahead_m: None,
        notice: Positive::of(1.0),
        starts_wary: false,
        leaves_post: None,
        runs_to_alarm: true,
        fires_with_players: false,
        skill: None,
        calm_turn_s: None,
        spots: true,
        grenade_first: false,
        heeds: Heeds { near: None, noises: false, ducks: false, last: false },
        artefact: None,
        night_vision: false,
        aim_spread: Positive::of(1.0),
        aim_skill_scale: Positive::of(1.0),
        panic_bloom: false,
    };

    /// As a mission's author says it. None: as for any man. The error: the number that no man can go by.
    pub(crate) fn of(profile: &Profile) -> Result<Self, String> {
        let metres = |said: Option<mission::Metres>, what| {
            said.map(|metres| Metres::try_from(metres.0 as f32)).transpose().map_err(|why| format!("{what}: {why}"))
        };
        let notice = profile.notice.map(|factor| Positive::try_from(factor as f32)).transpose();
        Ok(Self {
            ahead_m: metres(profile.sight, "how far he sees")?,
            notice: notice.map_err(|why| format!("notice: {why}"))?.unwrap_or(Self::ANY_MAN.notice),
            starts_wary: profile.starts_wary,
            leaves_post: metres(profile.fight.leave_post, "how far he leaves his post")?,
            runs_to_alarm: profile.fight.run_to_alarm,
            fires_with_players: profile.fight.fire == Some(OpensFire::WithHumans),
            heeds: profile.heeds,
            ..Self::ANY_MAN
        })
    }

    /// He fights in `bracket`; `dialled`: the mission's dial moves him inside it.
    pub(crate) fn fighting_in(mut self, bracket: Bracket, dialled: bool) -> Self {
        let bracket = match bracket {
            Bracket::Low => SkillBracket::Low,
            Bracket::Mid => SkillBracket::Mid,
            Bracket::High => SkillBracket::High,
        };
        self.skill = Some(ManSkill { bracket, dialled });
        self
    }

    /// `spots`: whether he presses the spot key; `grenade_first`: whether he throws before he fires.
    pub(crate) fn fighting_as(mut self, spots: bool, grenade_first: bool) -> Self {
        (self.spots, self.grenade_first) = (spots, grenade_first);
        self
    }

    /// He carries an artefact and fires it `when` this says.
    pub(crate) fn wielding(mut self, when: Option<ArtefactWhen>) -> Self {
        self.artefact = when;
        self
    }

    /// Factors on his aim spread and aim skill while shooting.
    pub(crate) fn shooting_as(mut self, spread: Positive, aim_scale: Positive) -> Self {
        self.aim_spread = spread;
        self.aim_skill_scale = aim_scale;
        self.panic_bloom = true;
        self
    }

    /// A turn takes him `seconds` while he is calm; an error as for [`Self::of`].
    pub(crate) fn turning_in(mut self, seconds: Option<f64>) -> Result<Self, String> {
        let turn = seconds.map(|seconds| Positive::try_from(seconds as f32)).transpose();
        self.calm_turn_s = turn.map_err(|why| format!("a calm turn: {why}"))?;
        Ok(self)
    }

    /// Whether he goes to a place, or the way that a thing came from, when his post is at `post`.
    pub(crate) fn goes_as_far_as(&self, to: Where, post: Vec3) -> bool {
        self.leaves_post.is_none_or(|limit| match to {
            Where::At(place) => place.distance_xz(post) <= limit.get(),
            Where::Towards(_) => limit.get() > 0.0,
        })
    }

    /// Whether he ever goes away from his post.
    pub(crate) fn may_leave(&self) -> bool {
        self.leaves_post.is_none_or(|limit| limit.get() > 0.0)
    }

    /// Whether he is as far from his post, at `stands`, as he goes.
    pub(crate) fn is_at_his_limit(&self, stands: Vec3, post: Vec3) -> bool {
        self.leaves_post.is_some_and(|limit| stands.distance_xz(post) >= limit.get())
    }
}

impl Default for Kind {
    fn default() -> Self {
        Self::ANY_MAN
    }
}

/// How somebody is to be seen: his stance, and what he does in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Figure {
    pub(crate) stance: Stance,
    pub(crate) act: Act,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stance {
    Upright,
    Crouched,
}

/// Of what he does the thing that shows most, the first of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Fires,
    Sprints,
    /// Upright or crouched.
    Walks,
    KeepsStill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Eyes {
    pub(crate) ahead_m: Metres,
    /// The same at the edge of his view. Between the two his sight falls evenly.
    pub(crate) edge_m: Metres,
    /// What his level, his kind and the mission's difficulty make of every time he needs to be sure.
    slowness: f32,
}

impl Eyes {
    /// Those of a man of `kind` at `level`, on a difficulty that has this factor for every such time (`notice`). None if he searches or
    /// fights.
    pub(crate) fn of(level: Alert, kind: &Kind, notice: Positive, tuning: &EyesTuning) -> Option<Self> {
        let (edge_m, unease) = match level {
            Alert::Calm => (tuning.edge_calm_m, 1.0),
            Alert::Suspicious | Alert::Looking => (tuning.edge_uneasy_m, tuning.uneasy.get()),
            Alert::Wary => (tuning.edge_uneasy_m, tuning.wary.get()),
            Alert::Searching | Alert::Fighting => return None,
        };
        let ahead_m = kind.ahead_m.unwrap_or(tuning.ahead_m);
        Some(Self { ahead_m, edge_m, slowness: unease * kind.notice.get() * notice.get() })
    }

    /// How long he takes to be sure of a man who is `far` off: 0 close to him, 1 as far as he sees in that direction.
    pub(crate) fn sure_after(&self, far: f32, figure: Figure, tuning: &EyesTuning) -> Duration {
        let stance = match figure.stance {
            Stance::Upright => 1.0,
            Stance::Crouched => tuning.crouched.get(),
        };
        let act = match figure.act {
            Act::Fires => tuning.fires.get(),
            Act::Sprints => tuning.sprints.get(),
            Act::Walks => 1.0,
            Act::KeepsStill => tuning.keeps_still.get(),
        };
        let in_the_open = tuning.sure_near_s.get() + tuning.sure_far_s.get() * far.clamp(0.0, 1.0);
        // Cap combined slowness at 3.0x so stance * stillness * profile * difficulty never compounds into 8-16 s stares
        // (leave extreme overflow factors such as f32::MAX uncapped so `sure_after` stays Duration::MAX).
        let slow = if self.slowness <= 10.0 { (stance * act * self.slowness).min(3.0) } else { stance * act * self.slowness };
        Duration::try_from_secs_f32(in_the_open * slow).unwrap_or(Duration::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: Positive = Positive::of(1.0);

    const fn figure(stance: Stance, act: Act) -> Figure {
        Figure { stance, act }
    }

    /// The time to be sure of `figure` in tenths of a second, as the design's table has it.
    fn tenths(eyes: &Eyes, far: f32, figure: Figure) -> f32 {
        (eyes.sure_after(far, figure, &EyesTuning::default()).as_secs_f32() * 10.0).round()
    }

    fn eyes(level: Alert, kind: &Kind, notice: Positive) -> Eyes {
        Eyes::of(level, kind, notice, &EyesTuning::default()).unwrap()
    }

    #[test]
    fn a_calm_man_is_sure_as_the_design_has_it() {
        let calm = eyes(Alert::Calm, &Kind::ANY_MAN, NORMAL);
        // How far off he is, and how far the man sees in that direction (with SURE_FAR_S = 2.2, slow cap = 3.0).
        for (away_m, sees_m, walking, creeping, crouching) in [
            (5.0, 70.0, 4.0, 6.0, 9.0),
            (10.0, 70.0, 6.0, 8.0, 13.0),
            (20.0, 70.0, 9.0, 13.0, 20.0),
            (40.0, 70.0, 15.0, 23.0, 34.0),
            (60.0, 70.0, 21.0, 32.0, 48.0),
            (10.0, 40.0, 8.0, 12.0, 18.0),
            (20.0, 40.0, 14.0, 20.0, 30.0),
            (10.0, 20.0, 14.0, 20.0, 30.0),
        ] {
            let far = away_m / sees_m;
            let told = [figure(Stance::Upright, Act::Walks), figure(Stance::Crouched, Act::Walks), figure(Stance::Crouched, Act::KeepsStill)]
                .map(|figure| tenths(&calm, far, figure));
            assert_eq!(told, [walking, creeping, crouching], "{away_m} m of {sees_m}");
        }
    }

    #[test]
    fn what_shows_more_and_a_man_who_is_uneasy_take_less_time() {
        let upright = |act| figure(Stance::Upright, act);
        let calm = eyes(Alert::Calm, &Kind::ANY_MAN, NORMAL);
        assert_eq!([Act::Fires, Act::Sprints, Act::Walks, Act::KeepsStill].map(|act| tenths(&calm, 1.0, upright(act))), [7.0, 12.0, 25.0, 37.0]);
        let careless = Kind { notice: Positive::of(2.0), ..Kind::ANY_MAN };
        for (level, kind, notice, time) in [
            (Alert::Suspicious, Kind::ANY_MAN, 1.0, 15.0),
            (Alert::Looking, Kind::ANY_MAN, 1.0, 15.0),
            (Alert::Wary, Kind::ANY_MAN, 1.0, 12.0),
            (Alert::Calm, careless, 1.0, 49.0),
            (Alert::Calm, Kind::ANY_MAN, 0.75, 18.0),
        ] {
            let eyes = eyes(level, &kind, Positive::of(notice));
            assert_eq!(tenths(&eyes, 1.0, upright(Act::Walks)), time, "{level:?}, {kind:?}, {notice}");
        }
    }

    #[test]
    fn a_factor_beyond_all_times_makes_a_man_who_is_never_sure() {
        let blind = Kind { notice: Positive::of(1e30), ..Kind::ANY_MAN };
        let walks = figure(Stance::Upright, Act::Walks);
        assert_eq!(eyes(Alert::Calm, &blind, NORMAL).sure_after(1.0, walks, &EyesTuning::default()), Duration::MAX);
    }

    #[test]
    fn unease_and_a_lookouts_eyes_reach_farther_each_in_its_own_direction() {
        let lookout = Kind { ahead_m: Some(Metres::of(90.0)), ..Kind::ANY_MAN };
        let reach = |level, kind| Eyes::of(level, &kind, NORMAL, &EyesTuning::default()).map(|eyes| (eyes.ahead_m.get(), eyes.edge_m.get()));
        assert_eq!(reach(Alert::Calm, Kind::ANY_MAN), Some((70.0, 15.0)));
        assert_eq!(reach(Alert::Calm, lookout), Some((90.0, 15.0)));
        for level in [Alert::Wary, Alert::Suspicious, Alert::Looking] {
            assert_eq!(reach(level, Kind::ANY_MAN), Some((70.0, 25.0)), "{level:?}");
        }
        assert_eq!([Alert::Searching, Alert::Fighting].map(|level| reach(level, lookout)), [None; 2]);
    }
}
