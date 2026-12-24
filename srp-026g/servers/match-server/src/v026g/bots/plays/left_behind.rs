//! A friend who waits because a player told him to, while the players go on without him ([`LeftBehind`]). He does not come after them: he
//! says now and then that he is still there, and they may call him.

use mission::words::Bark;

use super::Ctx;
use super::follow::{distance, who_stand};

/// All who stand are further from him than this, metres: twice as far as they may fall behind a guide who is told nothing of it.
const FAR_M: f32 = 50.0;
/// They have been so for this long when he says it first, ms.
const FIRST_MS: u32 = 20_000;
/// From one time to the next, ms.
const AGAIN_MS: u32 = 60_000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LeftBehind {
    /// When he says it next. None: somebody is near.
    says_at: Option<u32>,
}

impl LeftBehind {
    /// What he says now, while he waits.
    pub(super) fn says(&mut self, cx: &Ctx) -> Option<Bark> {
        let mut away = who_stand(cx).map(|player| distance(player.feet, cx.me.feet)).peekable();
        if away.peek().is_none() || away.any(|metres| metres <= FAR_M) {
            self.says_at = None;
            return None;
        }
        let at = *self.says_at.get_or_insert(cx.now + FIRST_MS);
        (cx.now >= at).then(|| {
            self.says_at = Some(cx.now + AGAIN_MS);
            Bark::StillHere
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Vec3;
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::objective::Mode;

    /// He is asked once a second. The player comes back for a moment after two minutes.
    #[test]
    fn he_says_that_he_is_still_there_after_a_while_and_then_each_minute_until_somebody_is_near() {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(0, 0, Vec3::ZERO);
        s.human(1, 0, Vec3::ZERO);
        let mut left = LeftBehind::default();
        let mut said = Vec::new();
        for second in 0..200 {
            let metres = if second == 130 { 40.0 } else { 60.0 };
            s.view.places[1].feet = Vec3::new(metres, 0.0, 0.0);
            said.extend(left.says(&s.cx(0)).map(|_| second));
            s.view.clock += 1000;
        }
        assert_eq!(said, [20, 80, 151]);
    }

    #[test]
    fn he_tells_nobody_who_does_not_stand() {
        let mut s = Scenario::field(Mode::Mission);
        s.bot(0, 0, Vec3::ZERO);
        s.human(1, 0, Vec3::new(60.0, 0.0, 0.0)).alive = false;
        let mut left = LeftBehind::default();
        for _ in 0..60 {
            assert_eq!(left.says(&s.cx(0)), None);
            s.view.clock += 1000;
        }
    }
}
